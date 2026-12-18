use std::fs::{self, File};
use std::io::BufReader;
use std::path::PathBuf;

use gb_core::video::{DMG_SHADES, Pixel, SCREEN_HEIGHT, SCREEN_WIDTH, VideoSink, to_rgba8888};
use gb_core::{CartridgeHeader, GameBoy, Model};

#[allow(dead_code)]
pub const T_CYCLES_PER_SECOND: u64 = 4_194_304;
#[allow(dead_code)]
pub const BLARGG_MAX_T_CYCLES: u64 = 60 * T_CYCLES_PER_SECOND;
const REFERENCE_GRAY_LEVELS: [u8; 4] = [255, 170, 85, 0];
const SAMPLE_RATE: u32 = 48_000;
const HEADER_CHECKSUM_START: usize = 0x0134;
const HEADER_CHECKSUM_END: usize = 0x014C;
const HEADER_CHECKSUM_ADDR: usize = 0x014D;

fn test_rom_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("test-roms")
        .join("game-boy-test-roms")
        .join(relative)
}

pub fn load_rom(relative: &str) -> Vec<u8> {
    let rom_path = test_rom_path(relative);
    fs::read(&rom_path).unwrap_or_else(|err| {
        panic!(
            "failed to read {}: {err}; run scripts/fetch-test-roms.sh",
            rom_path.display()
        )
    })
}

#[allow(dead_code)]
pub fn game_boy(rom: Vec<u8>) -> GameBoy<Vec<u8>, Vec<u8>> {
    game_boy_with_model(rom, Model::Dmg)
}

pub fn game_boy_with_model(rom: Vec<u8>, model: Model) -> GameBoy<Vec<u8>, Vec<u8>> {
    let header = CartridgeHeader::parse(&rom).expect("parse cartridge header");
    let ram = vec![0u8; header.ram_size()];
    GameBoy::with_model(rom, ram, SAMPLE_RATE, model).expect("construct GameBoy")
}

#[allow(dead_code)]
pub fn write_header_checksum(rom: &mut [u8]) {
    rom[HEADER_CHECKSUM_ADDR] = rom[HEADER_CHECKSUM_START..=HEADER_CHECKSUM_END]
        .iter()
        .fold(0u8, |checksum, &byte| {
            checksum.wrapping_sub(byte).wrapping_sub(1)
        });
}

#[allow(dead_code)]
pub fn run_serial(
    gb: &mut GameBoy<Vec<u8>, Vec<u8>>,
    max_t_cycles: u64,
    done: impl Fn(&[u8]) -> bool,
) -> Vec<u8> {
    let mut output = Vec::new();
    let mut elapsed: u64 = 0;

    while elapsed < max_t_cycles {
        elapsed += u64::from(gb.step());
        if let Some(byte) = gb.take_serial_output() {
            output.push(byte);
            if done(&output) {
                break;
            }
        }
    }

    output
}

#[allow(dead_code)]
pub fn assert_blargg_passes(relative: &str, model: Model) {
    let mut gb = game_boy_with_model(load_rom(relative), model);
    let output_bytes = run_serial(&mut gb, BLARGG_MAX_T_CYCLES, |out| {
        let text = String::from_utf8_lossy(out);
        text.contains("Passed") || text.contains("Failed")
    });
    let output = String::from_utf8_lossy(&output_bytes);
    assert!(
        output.contains("Passed"),
        "ROM {relative} did not pass. Output:\n{output}"
    );
}

#[allow(dead_code)]
pub struct FrameSink {
    pub pixels: Vec<u8>,
}

impl FrameSink {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self {
            pixels: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT],
        }
    }
}

impl VideoSink for FrameSink {
    fn line(&mut self, y: u8, pixels: &[Pixel; SCREEN_WIDTH]) {
        let (rows, _) = self.pixels.as_chunks_mut::<SCREEN_WIDTH>();
        let Some(row) = rows.get_mut(usize::from(y)) else {
            return;
        };
        for (shade_index, &pixel) in row.iter_mut().zip(pixels) {
            *shade_index = (0u8..)
                .zip(DMG_SHADES)
                .find(|&(_, shade)| shade == pixel)
                .map(|(index, _)| index)
                .unwrap_or_else(|| panic!("unknown DMG pixel value: {pixel:#06x}"));
        }
    }
}

fn decode_png(relative: &str) -> (Vec<u8>, usize) {
    let png_path = test_rom_path(relative);
    let file = File::open(&png_path).unwrap_or_else(|err| {
        panic!("failed to open {}: {err}", png_path.display());
    });
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().expect("read png info");
    let mut buf = vec![0; reader.output_buffer_size().expect("png buffer size")];
    let info = reader.next_frame(&mut buf).expect("decode png frame");
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => panic!("unsupported png color type: {other:?}"),
    };
    buf.truncate(info.buffer_size());
    (buf, channels)
}

#[allow(dead_code)]
pub fn load_reference_png(relative: &str) -> Vec<u8> {
    let (buf, channels) = decode_png(relative);
    buf.chunks_exact(channels)
        .map(|px| nearest_shade_index(px[0]))
        .collect()
}

#[allow(dead_code)]
pub fn load_reference_rgba(relative: &str) -> Vec<[u8; 4]> {
    let (buf, channels) = decode_png(relative);
    buf.chunks_exact(channels)
        .map(|px| match channels {
            1 | 2 => [px[0], px[0], px[0], u8::MAX],
            _ => [px[0], px[1], px[2], u8::MAX],
        })
        .collect()
}

#[allow(dead_code)]
pub struct ColorFrameSink {
    pub pixels: Vec<[u8; 4]>,
}

impl ColorFrameSink {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self {
            pixels: vec![[0; 4]; SCREEN_WIDTH * SCREEN_HEIGHT],
        }
    }
}

impl VideoSink for ColorFrameSink {
    fn line(&mut self, y: u8, pixels: &[Pixel; SCREEN_WIDTH]) {
        let (rows, _) = self.pixels.as_chunks_mut::<SCREEN_WIDTH>();
        if let Some(row) = rows.get_mut(usize::from(y)) {
            for (rgba, &pixel) in row.iter_mut().zip(pixels) {
                *rgba = to_rgba8888(pixel);
            }
        }
    }
}

fn nearest_shade_index(gray: u8) -> u8 {
    (0u8..)
        .zip(REFERENCE_GRAY_LEVELS)
        .min_by_key(|&(_, level)| gray.abs_diff(level))
        .map(|(index, _)| index)
        .unwrap_or(0)
}
