#![cfg(feature = "save-state")]

mod common;

use gb_core::audio::AudioSink;
use gb_core::video::{Pixel, SCREEN_WIDTH, VideoSink};
use gb_core::{GameBoy, MAX_STATE_BYTES, Model, StateError};

type Machine = GameBoy<Vec<u8>, Vec<u8>>;

const ROM_SIZE: usize = 32 * 1024;
const ENTRY_POINT: usize = 0x0100;
const CODE_START: usize = 0x0150;
const CGB_FLAG_ADDR: usize = 0x0143;
const CARTRIDGE_TYPE_ADDR: usize = 0x0147;
const RAM_SIZE_ADDR: usize = 0x0149;
const CGB_COMPATIBLE: u8 = 0x80;
const TYPE_MBC3_TIMER_RAM_BATTERY: u8 = 0x10;
const RAM_CODE_32_KIB: u8 = 3;
const ENTRY_JUMP: [u8; 4] = [0x00, 0xC3, 0x50, 0x01];
const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;
const CRC_POLYNOMIAL: u32 = 0xEDB8_8320;
const CRC_BYTES: usize = 4;
const VERSION_AT: usize = 4;
const MODE_AT: usize = 6;
const LAYOUT_AT: usize = 7;
const ROM_CRC_AT: usize = 8;
const RAM_LEN_AT: usize = 16;
const HEADER_BYTES: usize = 24;
const FRAMES_AFTER_SAVE: usize = 3;
const FRAMES_BEFORE_SAVE: usize = 20;
const MID_FRAME_STEPS: [usize; 4] = [1, 700, 9_000, 30_000];
const BARE_STEPS: [usize; 3] = [3_000, 40_000, 90_000];
const DIV_LOOP: [u8; 4] = [0xE0, 0x04, 0x18, 0xFC];
const DIV_LOOP_STEPS: usize = 60_000;
const HOSTILE_STRIDE: usize = 131;
const HOSTILE_RUN_FRAMES: usize = 3;
const HOSTILE_RANDOM_CASES: usize = 300;
const HOSTILE_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

const SYNTHETIC_PROGRAM: [u8; 112] = [
    0x3E, 0x80, 0xE0, 0x26, 0x3E, 0x77, 0xE0, 0x24, 0x3E, 0xFF, 0xE0, 0x25, 0x3E, 0xF3, 0xE0, 0x12,
    0x3E, 0x00, 0xE0, 0x13, 0x3E, 0x87, 0xE0, 0x14, 0x3E, 0xF0, 0xE0, 0x21, 0x3E, 0x80, 0xE0, 0x23,
    0x3E, 0x0A, 0xEA, 0x00, 0x00, 0x3E, 0x08, 0xEA, 0x00, 0x40, 0x3E, 0x05, 0xEA, 0x00, 0xA0, 0x3E,
    0x00, 0xEA, 0x00, 0x60, 0x3E, 0x01, 0xEA, 0x00, 0x60, 0x3E, 0x00, 0xEA, 0x00, 0x40, 0x3E, 0x01,
    0xE0, 0x4D, 0x10, 0x00, 0x3E, 0x01, 0xE0, 0x51, 0x3E, 0x50, 0xE0, 0x52, 0x3E, 0x80, 0xE0, 0x53,
    0x3E, 0x00, 0xE0, 0x54, 0x3E, 0xFF, 0xE0, 0x55, 0xFA, 0x10, 0xA0, 0x3C, 0xEA, 0x10, 0xA0, 0xF0,
    0x04, 0xE0, 0x80, 0x18, 0xF3, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

struct VideoHash(u64);

impl VideoSink for VideoHash {
    fn line(&mut self, y: u8, pixels: &[Pixel; SCREEN_WIDTH]) {
        self.0 = fnv(self.0, &[y]);
        for pixel in pixels {
            self.0 = fnv(self.0, &pixel.to_le_bytes());
        }
    }
}

struct AudioHash(u64);

impl AudioSink for AudioHash {
    fn samples(&mut self, frames: &[[i16; 2]]) {
        for frame in frames {
            for sample in frame {
                self.0 = fnv(self.0, &sample.to_le_bytes());
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct FrameHashes {
    video: u64,
    audio: u64,
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
    }
    hash
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ CRC_POLYNOMIAL
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn rom_with_program(program: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; ROM_SIZE];
    rom[ENTRY_POINT..ENTRY_POINT + ENTRY_JUMP.len()].copy_from_slice(&ENTRY_JUMP);
    rom[CODE_START..CODE_START + program.len()].copy_from_slice(program);
    common::write_header_checksum(&mut rom);
    rom
}

fn synthetic_rom() -> Vec<u8> {
    let mut rom = rom_with_program(&SYNTHETIC_PROGRAM);
    rom[CGB_FLAG_ADDR] = CGB_COMPATIBLE;
    rom[CARTRIDGE_TYPE_ADDR] = TYPE_MBC3_TIMER_RAM_BATTERY;
    rom[RAM_SIZE_ADDR] = RAM_CODE_32_KIB;
    common::write_header_checksum(&mut rom);
    rom
}

fn machine(rom: &[u8], model: Model) -> Machine {
    common::game_boy_with_model(rom.to_vec(), model)
}

fn machine_after(frame_count: usize, rom: &[u8], model: Model) -> Machine {
    let mut gb = machine(rom, model);
    frames(&mut gb, frame_count);
    gb
}

fn frame(gb: &mut Machine) -> FrameHashes {
    let mut video = VideoHash(FNV_OFFSET);
    let mut audio = AudioHash(FNV_OFFSET);
    gb.run_frame(&mut video, &mut audio);
    FrameHashes {
        video: video.0,
        audio: audio.0,
    }
}

fn frames(gb: &mut Machine, count: usize) -> Vec<FrameHashes> {
    (0..count).map(|_| frame(gb)).collect()
}

fn run_to_step(gb: &mut Machine, steps: usize) {
    let mut seen = 0;
    let mut video = VideoHash(FNV_OFFSET);
    let mut audio = AudioHash(FNV_OFFSET);
    gb.run_until(&mut video, &mut audio, |_| {
        seen += 1;
        seen >= steps
    });
}

fn run_bare_steps(gb: &mut Machine, steps: usize) {
    for _ in 0..steps {
        gb.step();
    }
}

fn save(gb: &Machine) -> Vec<u8> {
    let mut buffer = vec![0u8; MAX_STATE_BYTES];
    let written = gb.save_state(&mut buffer).expect("save state");
    buffer.truncate(written);
    buffer
}

fn patched(state: &[u8], at: usize, bytes: &[u8]) -> Vec<u8> {
    let mut copy = state.to_vec();
    copy[at..at + bytes.len()].copy_from_slice(bytes);
    reseal(&mut copy);
    copy
}

fn reseal(state: &mut [u8]) {
    let body = state.len() - CRC_BYTES;
    let crc = crc32(&state[..body]);
    state[body..].copy_from_slice(&crc.to_le_bytes());
}

fn assert_continues(origin: &mut Machine, mut fresh: Machine, strict_audio: bool) {
    let state = save(origin);
    let expected = frames(origin, FRAMES_AFTER_SAVE);
    fresh.load_state(&state).expect("load state");
    let actual = frames(&mut fresh, FRAMES_AFTER_SAVE);
    for (index, (want, got)) in expected.iter().zip(&actual).enumerate() {
        assert_eq!(want.video, got.video, "video of frame {index}");
        if strict_audio || index > 0 {
            assert_eq!(want.audio, got.audio, "audio of frame {index}");
        }
    }
    assert_eq!(save(origin), save(&fresh), "state after the continuation");
    assert_eq!(origin.rtc(), fresh.rtc());
    assert_eq!(origin.cartridge_ram(), fresh.cartridge_ram());
}

fn check_save_point(
    rom: &[u8],
    model: Model,
    strict_audio: bool,
    advance: impl FnOnce(&mut Machine),
) {
    let mut origin = machine_after(FRAMES_BEFORE_SAVE, rom, model);
    advance(&mut origin);
    assert_continues(&mut origin, machine(rom, model), strict_audio);
}

fn check_all_save_points(rom: &[u8], model: Model) {
    check_save_point(rom, model, true, |_| {});
    for steps in MID_FRAME_STEPS {
        check_save_point(rom, model, true, |gb| run_to_step(gb, steps));
    }
    for steps in BARE_STEPS {
        check_save_point(rom, model, false, |gb| run_bare_steps(gb, steps));
    }
}

#[test]
fn dmg_game_with_sound_continues_after_a_load() {
    let rom = common::load_rom("blargg/dmg_sound/dmg_sound.gb");
    check_all_save_points(&rom, Model::Dmg);
}

#[test]
fn dmg_graphics_continue_after_a_load() {
    let rom = common::load_rom("dmg-acid2/dmg-acid2.gb");
    check_all_save_points(&rom, Model::Dmg);
}

#[test]
fn mbc3_ram_and_clock_continue_after_a_load() {
    let rom = common::load_rom("rtc3test/rtc3test.gb");
    check_all_save_points(&rom, Model::Dmg);
}

#[test]
fn a_long_run_of_bare_steps_still_saves_a_loadable_state() {
    let rom = rom_with_program(&DIV_LOOP);
    let mut origin = machine(&rom, Model::Dmg);
    run_bare_steps(&mut origin, DIV_LOOP_STEPS);
    assert_continues(&mut origin, machine(&rom, Model::Dmg), false);
}

#[cfg(feature = "cgb")]
#[test]
fn color_game_continues_after_a_load() {
    let rom = common::load_rom("cgb-acid2/cgb-acid2.gbc");
    check_all_save_points(&rom, Model::Cgb);
}

#[cfg(feature = "cgb")]
#[test]
fn compatibility_mode_continues_after_a_load() {
    let rom = common::load_rom("dmg-acid2/dmg-acid2.gb");
    check_all_save_points(&rom, Model::Cgb);
}

#[cfg(feature = "cgb")]
#[test]
fn speed_switch_hdma_sound_and_clock_continue_after_a_load() {
    check_all_save_points(&synthetic_rom(), Model::Cgb);
}

fn assert_rejected_and_unchanged(target: &mut Machine, cases: Vec<(Vec<u8>, StateError)>) {
    let before = save(target);
    for (data, expected) in cases {
        assert_eq!(target.check_state(&data), Err(expected));
        assert_eq!(target.load_state(&data), Err(expected));
        assert_eq!(save(target), before, "machine changed by {expected}");
    }
}

#[test]
fn a_state_of_another_game_is_rejected() {
    let mut rom = synthetic_rom();
    let state = save(&machine_after(FRAMES_BEFORE_SAVE, &rom, Model::Dmg));
    rom[ROM_SIZE - 1] ^= 1;
    let mut target = machine_after(1, &rom, Model::Dmg);

    assert_rejected_and_unchanged(&mut target, vec![(state, StateError::OtherGame)]);
}

#[test]
fn a_state_that_does_not_fit_the_machine_or_the_format_is_rejected() {
    let rom = synthetic_rom();
    let state = save(&machine_after(FRAMES_BEFORE_SAVE, &rom, Model::Dmg));
    let mut target = machine_after(1, &rom, Model::Dmg);
    let truncated = state[..state.len() - 1].to_vec();
    let wrong_ram_size = StateError::WrongRamSize {
        expected: 32 * 1024,
        found: 1,
    };

    let cases = vec![
        (patched(&state, MODE_AT, &[2]), StateError::OtherModel),
        (patched(&state, LAYOUT_AT, &[0x99]), StateError::OtherBuild),
        (patched(&state, ROM_CRC_AT, &[0; 4]), StateError::OtherGame),
        (
            patched(&state, RAM_LEN_AT, &1u32.to_le_bytes()),
            wrong_ram_size,
        ),
        (
            patched(&state, VERSION_AT, &[9, 0]),
            StateError::UnsupportedVersion(9),
        ),
        (b"not a state".to_vec(), StateError::NotASaveState),
        (Vec::new(), StateError::NotASaveState),
        (truncated, StateError::Damaged),
        (state[..HEADER_BYTES].to_vec(), StateError::Damaged),
    ];
    assert_rejected_and_unchanged(&mut target, cases);
}

#[test]
fn a_buffer_that_is_too_small_is_reported_and_left_alone() {
    let origin = machine_after(FRAMES_BEFORE_SAVE, &synthetic_rom(), Model::Dmg);
    let state = save(&origin);
    let mut exact = vec![0u8; state.len()];
    let mut small = vec![0xAAu8; state.len() - 1];

    let error = origin.save_state(&mut small).expect_err("buffer too small");

    assert_eq!(
        error,
        StateError::BufferTooSmall {
            required: state.len(),
            provided: state.len() - 1
        }
    );
    assert!(small.iter().all(|&byte| byte == 0xAA));
    assert_eq!(origin.save_state(&mut exact), Ok(state.len()));
    assert_eq!(origin.check_state(&exact), Ok(()));
    assert_eq!(exact, state);
    assert!(state.len() <= MAX_STATE_BYTES);
}

#[test]
fn damaged_and_hostile_states_never_panic_and_never_change_the_machine_on_error() {
    let rom = synthetic_rom();
    let mut origin = machine_after(FRAMES_BEFORE_SAVE, &rom, Model::Dmg);
    run_to_step(&mut origin, MID_FRAME_STEPS[2]);
    let state = save(&origin);
    let mut rng = HOSTILE_SEED;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut positions: Vec<usize> = (0..state.len() - CRC_BYTES)
        .step_by(HOSTILE_STRIDE)
        .collect();
    positions.extend((0..HEADER_BYTES).chain(state.len() - CRC_BYTES..state.len()));
    positions.extend((0..HOSTILE_RANDOM_CASES).map(|_| next() as usize % state.len()));

    let mut target = machine_after(1, &rom, Model::Dmg);
    let before = save(&target);
    let mut accepted = 0;
    for position in positions {
        let value = (next() & 0xFF) as u8;
        let mut damaged = state.clone();
        damaged[position] ^= value | 1;
        assert!(
            target.load_state(&damaged).is_err(),
            "stale checksum at {position}"
        );
        assert_eq!(save(&target), before);

        reseal(&mut damaged);
        if target.load_state(&damaged).is_ok() {
            accepted += 1;
            frames(&mut target, HOSTILE_RUN_FRAMES);
            target.load_state(&before).expect("restore the baseline");
        } else {
            assert_eq!(save(&target), before, "machine changed at {position}");
        }
    }
    assert!(accepted > 0, "some flips only change plain data");
}

#[cfg(feature = "cgb")]
#[test]
fn state_saved_before_the_link_port_still_loads() {
    const SB_ADDR: u16 = 0xFF01;
    const SC_ADDR: u16 = 0xFF02;
    const TRANSFER_BIT: u8 = 0x80;
    const MAX_STEPS: usize = 20_000;
    let program = [
        0x3E, 0x11, 0xEA, 0x01, 0xFF, 0x3E, 0x81, 0xEA, 0x02, 0xFF, 0x18, 0xFE,
    ];
    let mut rom = vec![0u8; 32 * 1024];
    rom[0x100..0x100 + program.len()].copy_from_slice(&program);
    common::write_header_checksum(&mut rom);
    let mut gb = common::game_boy(rom);

    gb.load_state(include_bytes!("data/v1-serial-transfer.state"))
        .expect("a state of the first format version loads");
    assert_ne!(gb.peek(SC_ADDR) & TRANSFER_BIT, 0);
    for _ in 0..MAX_STEPS {
        gb.step();
    }

    assert_eq!(gb.peek(SC_ADDR) & TRANSFER_BIT, 0);
    assert_eq!(gb.peek(SB_ADDR), 0xFF);
}
