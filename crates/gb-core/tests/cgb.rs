#![cfg(feature = "cgb")]

#[allow(dead_code)]
mod common;

use gb_core::audio::NullAudio;
use gb_core::video::{Pixel, SCREEN_WIDTH, VideoSink};
use gb_core::{Buttons, GameBoy, Model, PALETTE_RAM_BYTES};

const SCREEN_LINES: usize = 144;
const ROM_SIZE: usize = 32 * 1024;
const ENTRY_POINT: usize = 0x0100;
const PROGRAM_START: usize = 0x0150;
const JP_NN: u8 = 0xC3;
const CGB_FLAG_ADDR: usize = 0x0143;
const CGB_ONLY: u8 = 0xC0;
const FRAME_T_CYCLES: u32 = 70_224;
const FRAME_LENGTH_SLACK: u32 = 32;
const PASS_BC: u16 = 0x0305;
const PASS_DE: u16 = 0x080D;
const PASS_HL: u16 = 0x1522;
const LD_B_B: u8 = 0x40;
const MAX_AGE_T_CYCLES: u64 = 10 * common::T_CYCLES_PER_SECOND;
const WARMUP_FRAMES: usize = 3;
const DIV_MEASURED_FRAMES: usize = 3;
const SWITCH_FRAMES: usize = 2;
const HEADER_TUNING_ADDR: usize = 0x014C;
const HEADER_CHECKSUM_ADDR: usize = 0x014D;
const KEY1_ADDR: u16 = 0xFF4D;
const DIV_ADDR: u16 = 0xFF04;

const RESULT_BASE: u16 = 0xFF80;
const KEY1_RESULT: u16 = 0xFF90;

struct NullVideo;

impl VideoSink for NullVideo {
    fn line(&mut self, _y: u8, _pixels: &[Pixel; SCREEN_WIDTH]) {}
}

#[derive(Default)]
struct Program(Vec<u8>);

impl Program {
    fn raw(mut self, bytes: &[u8]) -> Program {
        self.0.extend_from_slice(bytes);
        self
    }

    fn ld_a(self, value: u8) -> Program {
        self.raw(&[0x3E, value])
    }

    fn store_io(self, register: u8) -> Program {
        self.raw(&[0xE0, register])
    }

    fn load_io(self, register: u8) -> Program {
        self.raw(&[0xF0, register])
    }

    fn store(self, address: u16) -> Program {
        let [lo, hi] = address.to_le_bytes();
        self.raw(&[0xEA, lo, hi])
    }

    fn load(self, address: u16) -> Program {
        let [lo, hi] = address.to_le_bytes();
        self.raw(&[0xFA, lo, hi])
    }

    fn rom(self) -> Vec<u8> {
        let mut rom = vec![0u8; ROM_SIZE];
        rom[CGB_FLAG_ADDR] = CGB_ONLY;
        common::write_header_checksum(&mut rom);
        let program = self.raw(&[0x18, 0xFE]).0;
        let [lo, hi] = (PROGRAM_START as u16).to_le_bytes();
        rom[ENTRY_POINT..ENTRY_POINT + 3].copy_from_slice(&[JP_NN, lo, hi]);
        rom[PROGRAM_START..PROGRAM_START + program.len()].copy_from_slice(&program);
        rom
    }
}

fn run_for(gb: &mut GameBoy<Vec<u8>, Vec<u8>>, t_cycles: u32) {
    let mut elapsed = 0;
    while elapsed < t_cycles {
        elapsed += gb.step();
    }
}

fn result(gb: &GameBoy<Vec<u8>, Vec<u8>>, index: u16) -> u8 {
    gb.peek(RESULT_BASE + index)
}

#[test]
fn banked_memory_keeps_separate_contents_and_register_masks() {
    let program = Program::default()
        .ld_a(0x00)
        .store_io(0x40)
        .ld_a(1)
        .store_io(0x70)
        .ld_a(0x11)
        .store(0xD000)
        .ld_a(2)
        .store_io(0x70)
        .ld_a(0x22)
        .store(0xD000)
        .ld_a(3)
        .store_io(0x70)
        .ld_a(0x33)
        .store(0xD000)
        .ld_a(2)
        .store_io(0x70)
        .load(0xD000)
        .store_io(0x80)
        .ld_a(3)
        .store_io(0x70)
        .load(0xD000)
        .store_io(0x81)
        .load(0xF000)
        .store_io(0x82)
        .load_io(0x70)
        .store_io(0x83)
        .ld_a(0)
        .store_io(0x70)
        .load(0xD000)
        .store_io(0x84)
        .load_io(0x70)
        .store_io(0x85)
        .ld_a(1)
        .store_io(0x4F)
        .ld_a(0x55)
        .store(0x8000)
        .ld_a(0)
        .store_io(0x4F)
        .ld_a(0x66)
        .store(0x8000)
        .load(0x8000)
        .store_io(0x86)
        .ld_a(1)
        .store_io(0x4F)
        .load(0x8000)
        .store_io(0x87)
        .load_io(0x4F)
        .store_io(0x88)
        .ld_a(0xFF)
        .store_io(0x75)
        .load_io(0x75)
        .store_io(0x89)
        .load_io(0x4C)
        .store_io(0x8A)
        .load_io(0x55)
        .store_io(0x8B);
    let mut gb = common::game_boy_with_model(program.rom(), Model::Cgb);

    run_for(&mut gb, FRAME_T_CYCLES);

    assert_eq!(result(&gb, 0), 0x22, "bank 2 after bank 3 write");
    assert_eq!(result(&gb, 1), 0x33, "bank 3");
    assert_eq!(result(&gb, 2), 0x33, "echo RAM follows the selected bank");
    assert_eq!(result(&gb, 3), 0xFB, "SVBK read mask");
    assert_eq!(result(&gb, 4), 0x11, "bank 0 selects bank 1");
    assert_eq!(result(&gb, 5), 0xF8, "SVBK keeps the written value");
    assert_eq!(result(&gb, 6), 0x66, "VRAM bank 0");
    assert_eq!(result(&gb, 7), 0x55, "VRAM bank 1");
    assert_eq!(result(&gb, 8), 0xFF, "VBK read mask");
    assert_eq!(result(&gb, 9), 0xFF, "FF75 keeps only bits 4-6");
    assert_eq!(result(&gb, 10), 0xFF, "FF4C reads FF");
    assert_eq!(result(&gb, 11), 0xFF, "HDMA stays open bus");
    assert_eq!(gb.peek(0x8000), 0x55, "peek follows the VBK selection");
}

fn speed_program(switches: usize) -> Program {
    let mut program = Program::default();
    for _ in 0..switches {
        program = program.ld_a(1).store_io(0x4D).raw(&[0x10, 0x00]);
    }
    program
        .load_io(0x4D)
        .store_io(0x90)
        .raw(&[0x13, 0x18, 0xFD])
}

struct FrameStats {
    work: u32,
    key1: u8,
    div: u8,
}

fn frame_stats(switches: usize) -> FrameStats {
    let mut gb = common::game_boy_with_model(speed_program(switches).rom(), Model::Cgb);
    let (mut video, mut audio) = (NullVideo, NullAudio);
    for _ in 0..WARMUP_FRAMES {
        gb.run_frame(&mut video, &mut audio);
    }
    let counter_before = gb.cpu_state().de;
    let div_before = gb.peek(DIV_ADDR);
    for _ in 0..DIV_MEASURED_FRAMES {
        let cycles = gb.run_frame(&mut video, &mut audio);
        assert!(cycles.abs_diff(FRAME_T_CYCLES) <= FRAME_LENGTH_SLACK);
    }
    FrameStats {
        work: u32::from(gb.cpu_state().de.wrapping_sub(counter_before)),
        key1: gb.peek(KEY1_RESULT),
        div: gb.peek(DIV_ADDR).wrapping_sub(div_before),
    }
}

#[test]
fn speed_switch_doubles_cpu_and_div_but_not_the_frame() {
    let normal = frame_stats(0);
    let double = frame_stats(1);
    let back = frame_stats(2);

    assert_eq!(normal.key1, 0x7E);
    assert_eq!(double.key1, 0xFE);
    assert_eq!(back.key1, 0x7E);
    assert!(double.work.abs_diff(normal.work * 2) <= normal.work / 20);
    assert!(back.work.abs_diff(normal.work) <= normal.work / 20);
    assert!(double.div.abs_diff(normal.div.wrapping_mul(2)) <= 1);
    assert!(back.div.abs_diff(normal.div) <= 1);
}

struct LineCounter {
    seen: [bool; SCREEN_LINES],
}

impl VideoSink for LineCounter {
    fn line(&mut self, y: u8, _pixels: &[Pixel; SCREEN_WIDTH]) {
        self.seen[usize::from(y)] = true;
    }
}

#[test]
fn speed_switch_during_drawing_keeps_every_line_and_stops_once() {
    let program = Program::default().raw(&[
        0xF0, 0x44, 0xFE, 0x32, 0x20, 0xFA, 0x3E, 0x01, 0xE0, 0x4D, 0x10, 0x00, 0x00,
    ]);
    let after_stop = u16::try_from(PROGRAM_START + 12).expect("address fits");
    let mut gb = common::game_boy_with_model(program.rom(), Model::Cgb);
    let mut video = LineCounter {
        seen: [false; SCREEN_LINES],
    };
    let mut stop_calls = 0;

    for _ in 0..SWITCH_FRAMES {
        let outcome = gb.run_until(&mut video, &mut NullAudio, |state| {
            stop_calls += usize::from(state.pc == after_stop);
            false
        });
        assert!(outcome.frame_finished);
    }

    assert!(video.seen.iter().all(|&seen| seen));
    assert_eq!(stop_calls, 1);
}

#[test]
fn held_selected_button_blocks_the_speed_switch() {
    let program = Program::default()
        .ld_a(0x20)
        .store_io(0x00)
        .ld_a(1)
        .store_io(0x4D)
        .raw(&[0x10, 0x00]);
    let mut gb = common::game_boy_with_model(program.rom(), Model::Cgb);
    gb.set_buttons(Buttons::RIGHT);

    run_for(&mut gb, FRAME_T_CYCLES);

    assert_eq!(gb.peek(KEY1_ADDR), 0x7F);
}

fn run_until_ld_b_b(gb: &mut GameBoy<Vec<u8>, Vec<u8>>) -> bool {
    let mut elapsed: u64 = 0;
    while elapsed < MAX_AGE_T_CYCLES {
        elapsed += u64::from(gb.step());
        if gb.peek(gb.cpu_state().pc) == LD_B_B {
            return true;
        }
    }
    false
}

fn age_rom_passes(relative: &str) -> bool {
    let mut gb = common::game_boy_with_model(common::load_rom(relative), Model::Cgb);
    let finished = run_until_ld_b_b(&mut gb);
    let state = gb.cpu_state();
    finished && state.bc == PASS_BC && state.de == PASS_DE && state.hl == PASS_HL
}

fn zero_checksum_rom() -> Vec<u8> {
    let mut rom = speed_program(0).rom();
    (0..=u8::MAX)
        .find_map(|byte| {
            rom[HEADER_TUNING_ADDR] = byte;
            common::write_header_checksum(&mut rom);
            (rom[HEADER_CHECKSUM_ADDR] == 0).then(|| rom.clone())
        })
        .expect("a header byte that zeroes the checksum")
}

#[test]
fn cgb_boots_with_its_post_boot_registers() {
    let gb = common::game_boy_with_model(zero_checksum_rom(), Model::Cgb);
    let state = gb.cpu_state();

    assert_eq!((state.af, state.bc), (0x1180, 0x0000));
    assert_eq!((state.de, state.hl), (0xFF56, 0x000D));
}

#[test]
fn blargg_cpu_instrs_passes_on_cgb() {
    common::assert_blargg_passes("blargg/cpu_instrs/cpu_instrs.gb", Model::Cgb);
}

#[test]
fn blargg_instr_timing_passes_on_cgb() {
    common::assert_blargg_passes("blargg/instr_timing/instr_timing.gb", Model::Cgb);
}

#[test]
fn blargg_mem_timing_passes_on_cgb() {
    common::assert_blargg_passes("blargg/mem_timing/mem_timing.gb", Model::Cgb);
}

#[test]
fn age_speed_switch_roms_pass() {
    for rom in [
        "spsw-div-cgbBCE",
        "spsw-tima-cgbBC",
        "spsw-stop-prefetch-cgbBCE",
        "spsw-ch2-lc-delay-cgbBCE",
    ] {
        assert!(
            age_rom_passes(&format!("age-test-roms/speed-switch/{rom}.gb")),
            "{rom}"
        );
    }
}

#[test]
fn mooneye_rapid_toggle_passes_on_cgb() {
    assert!(age_rom_passes(
        "mooneye-test-suite/acceptance/timer/rapid_toggle.gb"
    ));
}

#[test]
fn mooneye_cgb_boot_state_passes() {
    for rom in ["boot_div-cgbABCDE", "boot_regs-cgb"] {
        assert!(
            age_rom_passes(&format!("mooneye-test-suite/misc/{rom}.gb")),
            "{rom}"
        );
    }
}

const ACID_MAX_FRAMES: usize = 600;

fn color_screenshot_diffs(rom: &str, reference: &str) -> usize {
    let mut gb = common::game_boy_with_model(common::load_rom(rom), Model::Cgb);
    let expected = common::load_reference_rgba(reference);
    let mut sink = common::ColorFrameSink::new();
    assert_eq!(expected.len(), sink.pixels.len(), "reference size");
    for _ in 0..ACID_MAX_FRAMES {
        gb.run_frame(&mut sink, &mut NullAudio);
        if sink.pixels == expected {
            return 0;
        }
    }
    sink.pixels
        .iter()
        .zip(&expected)
        .filter(|(a, b)| a != b)
        .count()
}

#[test]
fn cgb_acid2_matches_the_reference_picture() {
    assert_eq!(
        color_screenshot_diffs("cgb-acid2/cgb-acid2.gbc", "cgb-acid2/cgb-acid2.png"),
        0
    );
}

#[test]
fn dmg_acid2_in_compatibility_mode_matches_the_reference_picture() {
    assert_eq!(
        color_screenshot_diffs("dmg-acid2/dmg-acid2.gb", "dmg-acid2/dmg-acid2-cgb.png"),
        0
    );
}

#[test]
fn mooneye_compatibility_mode_roms_pass() {
    for rom in ["misc/boot_hwio-C", "misc/bits/unused_hwio-C"] {
        assert!(
            age_rom_passes(&format!("mooneye-test-suite/{rom}.gb")),
            "{rom}"
        );
    }
}

#[test]
fn same_suite_dma_passes() {
    for rom in [
        "same-suite/dma/gbc_dma_cont.gb",
        "same-suite/dma/gdma_addr_mask.gb",
        "same-suite/dma/hdma_lcd_off.gb",
        "same-suite/dma/hdma_mode0.gb",
    ] {
        assert!(age_rom_passes(rom), "{rom}");
    }
}

#[test]
fn same_suite_palette_index_blocking_passes() {
    assert!(age_rom_passes("same-suite/ppu/blocking_bgpi_increase.gb"));
}

#[test]
fn mealybug_hdma_during_halt_passes() {
    assert!(age_rom_passes(
        "mealybug-tearoom-tests/dma/hdma_during_halt-C.gb"
    ));
}

const HDMA_NOPS: usize = 200;
const HDMA_SEARCH_T_CYCLES: u64 = 2 * FRAME_T_CYCLES as u64;
const HDMA_BLOCK_BYTES: u16 = 16;
const HDMA_SOURCE: u16 = 0x0150;
const VRAM_START: u16 = 0x8000;

fn hdma_program() -> Program {
    Program::default()
        .ld_a(0x01)
        .store_io(0x51)
        .ld_a(0x50)
        .store_io(0x52)
        .ld_a(0x80)
        .store_io(0x53)
        .ld_a(0x00)
        .store_io(0x54)
        .ld_a(0x80)
        .store_io(0x55)
}

fn hdma_block(gb: &GameBoy<Vec<u8>, Vec<u8>>, start: u16) -> Vec<u8> {
    (0..HDMA_BLOCK_BYTES)
        .map(|offset| gb.peek(start + offset))
        .collect()
}

fn hdma_machine() -> GameBoy<Vec<u8>, Vec<u8>> {
    let program = hdma_program().raw(&[0x00; HDMA_NOPS]);
    common::game_boy_with_model(program.rom(), Model::Cgb)
}

fn pc_after_first_copied_byte() -> u16 {
    let mut gb = hdma_machine();
    let mut elapsed: u64 = 0;
    while gb.peek(VRAM_START) == 0 {
        assert!(
            elapsed < HDMA_SEARCH_T_CYCLES,
            "no HDMA copy within the search limit"
        );
        elapsed += u64::from(gb.step());
    }
    gb.cpu_state().pc
}

#[test]
fn run_until_stops_once_after_an_hdma_block_is_copied() {
    let target = pc_after_first_copied_byte();
    let mut hits = 0;
    hdma_machine().run_until(&mut NullVideo, &mut NullAudio, |state| {
        hits += usize::from(state.pc == target);
        false
    });
    assert_eq!(hits, 1);

    let mut gb = hdma_machine();
    let outcome = gb.run_until(&mut NullVideo, &mut NullAudio, |state| state.pc == target);
    assert!(outcome.stopped);
    assert_eq!(hdma_block(&gb, VRAM_START), hdma_block(&gb, HDMA_SOURCE));
}

const STAT_ADDR: u16 = 0xFF41;
const STAT_MODE_MASK: u8 = 0x03;
const HDMA_STATUS_ADDR: u16 = 0xFF55;
const HDMA_FINISHED: u8 = 0xFF;
const SWITCH_NOP_RANGE: std::ops::Range<usize> = 20..45;

fn hdma_switch_machine(nops_before_stop: usize) -> GameBoy<Vec<u8>, Vec<u8>> {
    let program = hdma_program()
        .ld_a(1)
        .store_io(0x4D)
        .raw(&vec![0x00; nops_before_stop])
        .raw(&[0x10, 0x00])
        .raw(&[0x00; HDMA_NOPS]);
    common::game_boy_with_model(program.rom(), Model::Cgb)
}

#[test]
fn hblank_dma_copies_inside_hblank_around_a_speed_switch() {
    for nops in SWITCH_NOP_RANGE {
        let mut gb = hdma_switch_machine(nops);
        let mut elapsed: u64 = 0;
        while gb.peek(VRAM_START) == 0 {
            assert!(
                elapsed < HDMA_SEARCH_T_CYCLES,
                "no HDMA copy within the search limit ({nops} nops)"
            );
            elapsed += u64::from(gb.step());
        }
        assert_eq!(
            gb.peek(STAT_ADDR) & STAT_MODE_MASK,
            0,
            "copy outside HBlank ({nops} nops)"
        );
        while gb.peek(HDMA_STATUS_ADDR) != HDMA_FINISHED {
            assert!(
                elapsed < HDMA_SEARCH_T_CYCLES,
                "block unfinished ({nops} nops)"
            );
            elapsed += u64::from(gb.step());
        }
        assert_eq!(
            hdma_block(&gb, VRAM_START),
            hdma_block(&gb, HDMA_SOURCE),
            "{nops} nops"
        );
    }
}

const PCM12_REG: u8 = 0x76;
const PCM34_REG: u8 = 0x77;
const WAVE_RAM_BYTES: u8 = 16;
const WAVE_RAM_START_REG: u8 = 0x30;

fn pcm_program() -> Program {
    let filled = (0..WAVE_RAM_BYTES).fold(Program::default().ld_a(0xFF), |program, offset| {
        program.store_io(WAVE_RAM_START_REG + offset)
    });
    filled
        .ld_a(0x80)
        .store_io(0x26)
        .store_io(0x1A)
        .ld_a(0x20)
        .store_io(0x1C)
        .ld_a(0xFF)
        .store_io(0x1D)
        .ld_a(0x87)
        .store_io(0x1E)
        .load_io(PCM12_REG)
        .store_io(0x80)
        .load_io(PCM34_REG)
        .store_io(0x81)
}

#[test]
fn pcm_registers_expose_the_channel_outputs_on_cgb_only() {
    let mut cgb = common::game_boy_with_model(pcm_program().rom(), Model::Cgb);
    let mut dmg = common::game_boy_with_model(pcm_program().rom(), Model::Dmg);

    run_for(&mut cgb, FRAME_T_CYCLES);
    run_for(&mut dmg, FRAME_T_CYCLES);

    assert_eq!(result(&cgb, 0), 0x00, "PCM12 with both square channels off");
    assert_eq!(
        result(&cgb, 1),
        0x0F,
        "PCM34 with the wave channel at full level"
    );
    assert_eq!(result(&dmg, 0), 0xFF, "PCM12 is open bus on the DMG");
    assert_eq!(result(&dmg, 1), 0xFF, "PCM34 is open bus on the DMG");
}

const BG_COLOR_BYTES: [u8; 4] = [0x1F, 0x7C, 0xE0, 0x03];
const OBJ_COLOR_BYTES: [u8; 2] = [0xAB, 0x4D];
const OBJ_FIRST_BYTE: u8 = 8;
const AUTO_INCREMENT_FROM_START: u8 = 0x80;

#[test]
fn video_debug_api_reads_both_vram_banks_and_the_palette_ram() {
    let mut program = Program::default()
        .ld_a(0)
        .store_io(0x40)
        .ld_a(0)
        .store_io(0x4F)
        .ld_a(0x66)
        .store(0x8000)
        .ld_a(1)
        .store_io(0x4F)
        .ld_a(0x55)
        .store(0x8000)
        .ld_a(AUTO_INCREMENT_FROM_START)
        .store_io(0x68);
    for byte in BG_COLOR_BYTES {
        program = program.ld_a(byte).store_io(0x69);
    }
    program = program
        .ld_a(AUTO_INCREMENT_FROM_START | OBJ_FIRST_BYTE)
        .store_io(0x6A);
    for byte in OBJ_COLOR_BYTES {
        program = program.ld_a(byte).store_io(0x6B);
    }
    let mut gb = common::game_boy_with_model(program.rom(), Model::Cgb);

    run_for(&mut gb, FRAME_T_CYCLES);

    assert_eq!(gb.peek(0x8000), 0x55, "VBK selects bank 1");
    assert_eq!(gb.vram_byte(0, 0), 0x66);
    assert_eq!(gb.vram_byte(1, 0), 0x55);
    let background = gb.background_palette_ram();
    assert_eq!(background[..BG_COLOR_BYTES.len()], BG_COLOR_BYTES);
    assert_eq!(background[BG_COLOR_BYTES.len()..][..2], [0xFF, 0x7F]);
    let objects = gb.object_palette_ram();
    assert_eq!(objects.len(), PALETTE_RAM_BYTES);
    let first = usize::from(OBJ_FIRST_BYTE);
    assert_eq!(
        objects[first..first + OBJ_COLOR_BYTES.len()],
        OBJ_COLOR_BYTES
    );
    assert_eq!(objects[0], 0);
}
