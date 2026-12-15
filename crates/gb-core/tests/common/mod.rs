use std::fs;
use std::path::PathBuf;

use gb_core::{CartridgeHeader, GameBoy};

pub const T_CYCLES_PER_SECOND: u64 = 4_194_304;

pub fn load_rom(relative: &str) -> Vec<u8> {
    let rom_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("test-roms")
        .join("game-boy-test-roms")
        .join(relative);

    fs::read(&rom_path).unwrap_or_else(|err| {
        panic!(
            "failed to read {}: {err}; run scripts/fetch-test-roms.sh",
            rom_path.display()
        )
    })
}

pub fn game_boy(rom: Vec<u8>) -> GameBoy<Vec<u8>, Vec<u8>> {
    let header = CartridgeHeader::parse(&rom).expect("parse cartridge header");
    let ram = vec![0u8; header.ram_size()];
    GameBoy::new(rom, ram).expect("construct GameBoy")
}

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
