mod common;

const MAX_T_CYCLES: u64 = 120 * common::T_CYCLES_PER_SECOND;
const PASS_SIGNATURE: [u8; 6] = [3, 5, 8, 13, 21, 34];
const FAIL_SIGNATURE: [u8; 6] = [0x42; 6];

fn run_mooneye_suite(base: &str, roms: &[&str]) {
    let mut failed = Vec::new();
    for &relative in roms {
        let full_path = format!("{base}/{relative}.gb");
        let mut gb = common::game_boy(common::load_rom(&full_path));
        let output = common::run_serial(&mut gb, MAX_T_CYCLES, |out| {
            out.ends_with(&PASS_SIGNATURE) || out.ends_with(&FAIL_SIGNATURE)
        });
        if !output.ends_with(&PASS_SIGNATURE) {
            failed.push(relative);
        }
    }
    assert!(failed.is_empty(), "mooneye ROMs failed: {failed:?}");
}

#[test]
fn timer() {
    run_mooneye_suite(
        "mooneye-test-suite/acceptance",
        &[
            "timer/div_write",
            "timer/rapid_toggle",
            "timer/tim00",
            "timer/tim00_div_trigger",
            "timer/tim01",
            "timer/tim01_div_trigger",
            "timer/tim10",
            "timer/tim10_div_trigger",
            "timer/tim11",
            "timer/tim11_div_trigger",
            "timer/tima_reload",
            "timer/tima_write_reloading",
            "timer/tma_write_reloading",
        ],
    );
}

#[test]
fn interrupts_and_instruction_timing() {
    run_mooneye_suite(
        "mooneye-test-suite/acceptance",
        &[
            "ei_sequence",
            "ei_timing",
            "halt_ime0_ei",
            "halt_ime0_nointr_timing",
            "halt_ime1_timing",
            "if_ie_registers",
            "intr_timing",
            "rapid_di_ei",
            "reti_intr_timing",
            "reti_timing",
            "div_timing",
            "pop_timing",
            "push_timing",
            "ret_timing",
            "ret_cc_timing",
            "rst_timing",
            "add_sp_e_timing",
            "ld_hl_sp_e_timing",
            "call_timing",
            "call_timing2",
            "call_cc_timing",
            "call_cc_timing2",
            "jp_timing",
            "jp_cc_timing",
            "boot_regs-dmgABC",
            "instr/daa",
            "bits/mem_oam",
            "bits/reg_f",
            "bits/unused_hwio-GS",
            "di_timing-GS",
            "halt_ime1_timing2-GS",
            "interrupts/ie_push",
        ],
    );
}

#[test]
fn ppu() {
    run_mooneye_suite(
        "mooneye-test-suite/acceptance",
        &[
            "ppu/hblank_ly_scx_timing-GS",
            "ppu/intr_1_2_timing-GS",
            "ppu/intr_2_0_timing",
            "ppu/intr_2_mode0_timing",
            "ppu/intr_2_mode3_timing",
            "ppu/intr_2_oam_ok_timing",
            "ppu/stat_irq_blocking",
            "ppu/stat_lyc_onoff",
            "ppu/vblank_stat_intr-GS",
        ],
    );
}

#[test]
fn oam_dma() {
    run_mooneye_suite(
        "mooneye-test-suite/acceptance",
        &[
            "oam_dma/basic",
            "oam_dma/reg_read",
            "oam_dma/sources-GS",
            "oam_dma_restart",
            "oam_dma_start",
            "oam_dma_timing",
        ],
    );
}

#[test]
fn mbc1() {
    run_mooneye_suite(
        "mooneye-test-suite/emulator-only/mbc1",
        &[
            "bits_bank1",
            "bits_bank2",
            "bits_mode",
            "bits_ramg",
            "ram_256kb",
            "ram_64kb",
            "rom_16Mb",
            "rom_1Mb",
            "rom_2Mb",
            "rom_4Mb",
            "rom_512kb",
            "rom_8Mb",
        ],
    );
}

#[test]
fn mbc2() {
    run_mooneye_suite(
        "mooneye-test-suite/emulator-only/mbc2",
        &[
            "bits_ramg",
            "bits_romb",
            "bits_unused",
            "ram",
            "rom_1Mb",
            "rom_2Mb",
            "rom_512kb",
        ],
    );
}

#[test]
fn mbc5() {
    run_mooneye_suite(
        "mooneye-test-suite/emulator-only/mbc5",
        &[
            "rom_16Mb",
            "rom_1Mb",
            "rom_2Mb",
            "rom_32Mb",
            "rom_4Mb",
            "rom_512kb",
            "rom_64Mb",
            "rom_8Mb",
        ],
    );
}
