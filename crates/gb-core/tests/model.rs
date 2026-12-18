#[allow(dead_code)]
mod common;

use gb_core::{CartridgeHeader, GameBoy, Model};

const ROM_SIZE: usize = 32 * 1024;
const CGB_FLAG_ADDR: usize = 0x0143;
const CGB_COMPATIBLE: u8 = 0x80;
const CGB_ONLY: u8 = 0xC0;
const SAMPLE_RATE: u32 = 48_000;

fn rom_with_cgb_flag(flag: u8) -> Vec<u8> {
    let mut rom = vec![0u8; ROM_SIZE];
    rom[CGB_FLAG_ADDR] = flag;
    common::write_header_checksum(&mut rom);
    rom
}

fn model_of_new(flag: u8) -> Model {
    let rom = rom_with_cgb_flag(flag);
    GameBoy::new(rom, Vec::new(), SAMPLE_RATE)
        .expect("construct GameBoy")
        .model()
}

#[test]
fn header_exposes_the_cgb_flag() {
    let supports = |flag| {
        CartridgeHeader::parse(&rom_with_cgb_flag(flag))
            .expect("parse header")
            .supports_cgb()
    };

    assert!(supports(CGB_COMPATIBLE));
    assert!(supports(CGB_ONLY));
    assert!(!supports(0x00));
}

#[test]
fn monochrome_rom_selects_dmg() {
    assert_eq!(model_of_new(0x00), Model::Dmg);
}

#[test]
fn forced_dmg_overrides_the_cgb_flag() {
    let gb = common::game_boy(rom_with_cgb_flag(CGB_ONLY));

    assert_eq!(gb.model(), Model::Dmg);
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_flagged_rom_selects_cgb_with_the_feature() {
    assert_eq!(model_of_new(CGB_COMPATIBLE), Model::Cgb);
    assert_eq!(model_of_new(CGB_ONLY), Model::Cgb);
}

#[cfg(not(feature = "cgb"))]
#[test]
fn cgb_flagged_rom_selects_dmg_without_the_feature() {
    assert_eq!(model_of_new(CGB_COMPATIBLE), Model::Dmg);
}

#[cfg(feature = "cgb")]
#[test]
fn only_a_monochrome_rom_on_the_color_model_runs_in_compatibility_mode() {
    let runs_compatible = |flag, model| {
        common::game_boy_with_model(rom_with_cgb_flag(flag), model).is_compatibility_mode()
    };

    assert!(runs_compatible(0x00, Model::Cgb));
    assert!(!runs_compatible(CGB_COMPATIBLE, Model::Cgb));
    assert!(!runs_compatible(CGB_ONLY, Model::Cgb));
    assert!(!runs_compatible(0x00, Model::Dmg));
}
