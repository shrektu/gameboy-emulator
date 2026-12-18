mod common;

use gb_core::PALETTE_RAM_BYTES;
use gb_core::audio::{AudioSink, NullAudio};
use gb_core::video::{Pixel, SCREEN_WIDTH, VideoSink};

const FRAMES_TO_RUN: usize = 120;
const PEEK_FRAMES: usize = 10;
const STOP_EVERY_INSTRUCTIONS: usize = 1000;
const ROM_LEN: usize = 32 * 1024;
const ENTRY_POINT: usize = 0x0100;
const WRAM_ADDR: u16 = 0xC000;
const VRAM_ADDR: u16 = 0x8000;
const HRAM_ADDR: u16 = 0xFF80;
const WRAM_VAL: u8 = 0x42;
const VRAM_VAL: u8 = 0x5A;
const HRAM_VAL: u8 = 0x99;
const EXPECTED_STOP_PC: u16 = 0x010A;
const STAT_ADDR: u16 = 0xFF41;
const STAT_MODE_MASK: u8 = 0b11;
const STAT_MODE_PIXEL_TRANSFER: u8 = 3;
const MAX_BLOCKED_SEARCH_STEPS: usize = 100_000;
const LD_A_IMM: u8 = 0x3E;
const LD_ADDR_A: u8 = 0xEA;
const LDH_ADDR_A: u8 = 0xE0;
const HALT: u8 = 0x76;
const VRAM_BANK_LEN: u16 = 0x2000;
const OPEN_BUS: u8 = 0xFF;

struct AudioCapture {
    samples: Vec<[i16; 2]>,
}

impl AudioCapture {
    fn new() -> Self {
        Self {
            samples: Vec::new(),
        }
    }
}

impl AudioSink for AudioCapture {
    fn samples(&mut self, frames: &[[i16; 2]]) {
        self.samples.extend_from_slice(frames);
    }
}

struct NoopVideo;

impl VideoSink for NoopVideo {
    fn line(&mut self, _y: u8, _pixels: &[Pixel; SCREEN_WIDTH]) {}
}

fn tiny_rom() -> Vec<u8> {
    let mut rom = vec![0; ROM_LEN];
    let [wram_low, wram_high] = WRAM_ADDR.to_le_bytes();
    let [vram_low, vram_high] = VRAM_ADDR.to_le_bytes();
    let [hram_low, _] = HRAM_ADDR.to_le_bytes();
    let program = [
        LD_A_IMM, WRAM_VAL, LD_ADDR_A, wram_low, wram_high, LD_A_IMM, VRAM_VAL, LD_ADDR_A,
        vram_low, vram_high, LD_A_IMM, HRAM_VAL, LDH_ADDR_A, hram_low, HALT,
    ];
    rom[ENTRY_POINT..ENTRY_POINT + program.len()].copy_from_slice(&program);
    common::write_header_checksum(&mut rom);
    rom
}

#[test]
fn stopping_does_not_change_emulation() {
    let rom = common::load_rom("dmg-acid2/dmg-acid2.gb");
    let reference = common::load_reference_png("dmg-acid2/dmg-acid2-dmg.png");

    let mut gb_a = common::game_boy(rom.clone());
    let mut sink_a = common::FrameSink::new();
    let mut audio_a = AudioCapture::new();
    let mut gb_b = common::game_boy(rom);
    let mut sink_b = common::FrameSink::new();
    let mut audio_b = AudioCapture::new();

    for _ in 0..FRAMES_TO_RUN {
        gb_a.run_frame(&mut sink_a, &mut audio_a);
    }

    for _ in 0..FRAMES_TO_RUN {
        loop {
            let mut count = 0;
            let outcome = gb_b.run_until(&mut sink_b, &mut audio_b, |_| {
                count += 1;
                count >= STOP_EVERY_INSTRUCTIONS
            });
            if outcome.frame_finished {
                break;
            }
        }
    }

    assert_eq!(sink_a.pixels, sink_b.pixels);
    assert_eq!(audio_a.samples, audio_b.samples);
    assert_eq!(gb_a.cpu_state(), gb_b.cpu_state());
    assert_eq!(sink_b.pixels, reference);
}

#[test]
fn peek_has_no_side_effects_and_sees_through_blocking() {
    let rom = common::load_rom("dmg-acid2/dmg-acid2.gb");

    let mut gb_a = common::game_boy(rom.clone());
    let mut sink_a = common::FrameSink::new();
    let mut audio_a = AudioCapture::new();

    let mut gb_b = common::game_boy(rom);
    let mut sink_b = common::FrameSink::new();
    let mut audio_b = AudioCapture::new();

    for _ in 0..PEEK_FRAMES {
        gb_a.run_frame(&mut sink_a, &mut audio_a);
        gb_b.run_frame(&mut sink_b, &mut audio_b);
        for addr in 0..=u16::MAX {
            let _ = gb_b.peek(addr);
        }
    }

    assert_eq!(sink_a.pixels, sink_b.pixels);
    assert_eq!(audio_a.samples, audio_b.samples);
    assert_eq!(gb_a.cpu_state(), gb_b.cpu_state());

    let mut gb_tiny = common::game_boy(tiny_rom());
    gb_tiny.run_frame(&mut NoopVideo, &mut NullAudio);
    assert_eq!(gb_tiny.peek(WRAM_ADDR), WRAM_VAL);
    assert_eq!(gb_tiny.peek(HRAM_ADDR), HRAM_VAL);

    let mut steps = 0;
    while gb_tiny.peek(STAT_ADDR) & STAT_MODE_MASK != STAT_MODE_PIXEL_TRANSFER {
        assert!(
            steps < MAX_BLOCKED_SEARCH_STEPS,
            "PPU never reached pixel transfer"
        );
        steps += 1;
        gb_tiny.run_until(&mut NoopVideo, &mut NullAudio, |_| true);
    }
    assert_eq!(gb_tiny.peek(VRAM_ADDR), VRAM_VAL);
}

#[test]
fn run_until_stops_at_expected_pc() {
    let mut gb = common::game_boy(tiny_rom());
    let outcome = gb.run_until(&mut NoopVideo, &mut NullAudio, |cpu| {
        cpu.pc == EXPECTED_STOP_PC
    });
    assert!(outcome.stopped);
    assert_eq!(gb.cpu_state().pc, EXPECTED_STOP_PC);
}

#[test]
fn video_debug_api_on_dmg_reads_bank_zero_and_empty_palette_ram() {
    let mut gb = common::game_boy(tiny_rom());
    gb.run_frame(&mut NoopVideo, &mut NullAudio);

    assert_eq!(gb.vram_byte(0, 0), VRAM_VAL);
    assert_eq!(gb.vram_byte(1, 0), VRAM_VAL);
    assert_eq!(gb.vram_byte(0, VRAM_BANK_LEN), OPEN_BUS);
    assert_eq!(gb.background_palette_ram(), [0; PALETTE_RAM_BYTES]);
    assert_eq!(gb.object_palette_ram(), [0; PALETTE_RAM_BYTES]);
}
