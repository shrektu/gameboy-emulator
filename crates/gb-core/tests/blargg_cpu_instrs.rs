use std::fs;
use std::path::PathBuf;

use gb_core::{CartridgeHeader, GameBoy};

const MAX_T_CYCLES: u64 = 60 * 4_194_304;

fn run_blargg_rom(relative_path: &str) {
    let rom_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("test-roms")
        .join("game-boy-test-roms")
        .join("blargg")
        .join("cpu_instrs")
        .join(relative_path);

    let rom = fs::read(&rom_path).unwrap_or_else(|err| {
        panic!(
            "failed to read {}: {err}; run scripts/fetch-test-roms.sh",
            rom_path.display()
        )
    });
    let header = CartridgeHeader::parse(&rom).expect("parse cartridge header");
    let ram = vec![0u8; header.ram_size()];
    let mut gb = GameBoy::new(rom, ram).expect("construct GameBoy");

    let mut output = String::new();
    let mut elapsed: u64 = 0;

    while elapsed < MAX_T_CYCLES {
        elapsed += u64::from(gb.step());
        if let Some(byte) = gb.take_serial_output() {
            output.push(byte as char);
            if output.contains("Passed") || output.contains("Failed") {
                break;
            }
        }
    }

    assert!(
        output.contains("Passed"),
        "ROM {relative_path} did not pass (elapsed {elapsed} T-cycles). Output:\n{output}"
    );
}

#[test]
fn cpu_instrs_01_special() {
    run_blargg_rom("individual/01-special.gb");
}

#[test]
fn cpu_instrs_02_interrupts() {
    run_blargg_rom("individual/02-interrupts.gb");
}

#[test]
fn cpu_instrs_03_op_sp_hl() {
    run_blargg_rom("individual/03-op sp,hl.gb");
}

#[test]
fn cpu_instrs_04_op_r_imm() {
    run_blargg_rom("individual/04-op r,imm.gb");
}

#[test]
fn cpu_instrs_05_op_rp() {
    run_blargg_rom("individual/05-op rp.gb");
}

#[test]
fn cpu_instrs_06_ld_r_r() {
    run_blargg_rom("individual/06-ld r,r.gb");
}

#[test]
fn cpu_instrs_07_jr_jp_call_ret_rst() {
    run_blargg_rom("individual/07-jr,jp,call,ret,rst.gb");
}

#[test]
fn cpu_instrs_08_misc_instrs() {
    run_blargg_rom("individual/08-misc instrs.gb");
}

#[test]
fn cpu_instrs_09_op_r_r() {
    run_blargg_rom("individual/09-op r,r.gb");
}

#[test]
fn cpu_instrs_10_bit_ops() {
    run_blargg_rom("individual/10-bit ops.gb");
}

#[test]
fn cpu_instrs_11_op_a_hl() {
    run_blargg_rom("individual/11-op a,(hl).gb");
}

#[test]
fn cpu_instrs_all() {
    run_blargg_rom("cpu_instrs.gb");
}
