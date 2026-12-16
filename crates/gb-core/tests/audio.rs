use gb_core::GameBoy;
use gb_core::audio::AudioSink;

const ROM_SIZE: usize = 32 * 1024;
const ENTRY_POINT: usize = 0x0100;
const HEADER_CHECKSUM_START: usize = 0x0134;
const HEADER_CHECKSUM_END: usize = 0x014C;
const HEADER_CHECKSUM_ADDR: usize = 0x014D;
const SAMPLE_RATE: u32 = 48_000;
const EXPECTED_SAMPLES_PER_FRAME: usize = 803;
const SAMPLE_COUNT_TOLERANCE: usize = 1;
const FRAME_COUNT: usize = 4;
const DECAY_FRAMES: usize = 300;
const SILENT_FRAME: [i16; 2] = [0, 0];

const LD_A_N: u8 = 0x3E;
const LDH_N_A: u8 = 0xE0;
const JR_E: u8 = 0x18;
const JR_SELF_OFFSET: u8 = 0xFE;

const NR12: u8 = 0x12;
const NR50: u8 = 0x24;
const NR51: u8 = 0x25;
const NR52: u8 = 0x26;
const APU_OFF: u8 = 0x00;
const APU_ON: u8 = 0x80;
const ALL_CHANNELS_BOTH_SIDES: u8 = 0xFF;
const MIN_MASTER_VOLUME: u8 = 0x00;
const DAC_ON_MAX_VOLUME: u8 = 0xF0;

struct IoWrite {
    register: u8,
    value: u8,
}

struct CollectingAudio {
    frames: Vec<[i16; 2]>,
}

impl CollectingAudio {
    fn new() -> Self {
        Self { frames: Vec::new() }
    }

    fn is_silent(&self) -> bool {
        self.frames.iter().all(|&frame| frame == SILENT_FRAME)
    }
}

impl AudioSink for CollectingAudio {
    fn samples(&mut self, frames: &[[i16; 2]]) {
        self.frames.extend_from_slice(frames);
    }
}

fn build_rom(writes: &[IoWrite]) -> Vec<u8> {
    let mut program: Vec<u8> = writes
        .iter()
        .flat_map(|write| [LD_A_N, write.value, LDH_N_A, write.register])
        .collect();
    program.extend_from_slice(&[JR_E, JR_SELF_OFFSET]);

    let mut rom = vec![0u8; ROM_SIZE];
    rom[ENTRY_POINT..ENTRY_POINT + program.len()].copy_from_slice(&program);
    let mut checksum: u8 = 0;
    for &byte in &rom[HEADER_CHECKSUM_START..=HEADER_CHECKSUM_END] {
        checksum = checksum.wrapping_sub(byte).wrapping_sub(1);
    }
    rom[HEADER_CHECKSUM_ADDR] = checksum;
    rom
}

fn silent_rom() -> Vec<u8> {
    build_rom(&[IoWrite {
        register: NR52,
        value: APU_OFF,
    }])
}

fn dac_only_rom() -> Vec<u8> {
    build_rom(&[
        IoWrite {
            register: NR52,
            value: APU_OFF,
        },
        IoWrite {
            register: NR52,
            value: APU_ON,
        },
        IoWrite {
            register: NR51,
            value: ALL_CHANNELS_BOTH_SIDES,
        },
        IoWrite {
            register: NR50,
            value: MIN_MASTER_VOLUME,
        },
        IoWrite {
            register: NR12,
            value: DAC_ON_MAX_VOLUME,
        },
    ])
}

#[test]
fn silent_rom_produces_exact_zero_samples_at_expected_rate() {
    let mut gb = GameBoy::new(silent_rom(), Vec::new(), SAMPLE_RATE).expect("construct GameBoy");
    let mut warmup = CollectingAudio::new();
    gb.skip_frame(&mut warmup);
    let expected_range = EXPECTED_SAMPLES_PER_FRAME - SAMPLE_COUNT_TOLERANCE
        ..=EXPECTED_SAMPLES_PER_FRAME + SAMPLE_COUNT_TOLERANCE;
    for _ in 0..FRAME_COUNT {
        let mut audio = CollectingAudio::new();
        gb.skip_frame(&mut audio);
        let count = audio.frames.len();
        assert!(
            expected_range.contains(&count),
            "expected ~{EXPECTED_SAMPLES_PER_FRAME} samples, got {count}"
        );
        assert!(audio.is_silent(), "expected all samples to be [0, 0]");
    }
}

#[test]
fn dac_on_untriggered_channel_decays_to_zero() {
    let mut gb = GameBoy::new(dac_only_rom(), Vec::new(), SAMPLE_RATE).expect("construct GameBoy");
    let mut last_audio = CollectingAudio::new();
    for _ in 0..DECAY_FRAMES {
        last_audio.frames.clear();
        gb.skip_frame(&mut last_audio);
    }
    assert!(!last_audio.frames.is_empty());
    assert!(
        last_audio.is_silent(),
        "expected last frame to decay to [0, 0]"
    );
}
