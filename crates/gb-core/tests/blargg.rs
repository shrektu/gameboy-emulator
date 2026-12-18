mod common;

use gb_core::Model;

fn run_blargg_rom(relative_path: &str) {
    common::assert_blargg_passes(relative_path, Model::Dmg);
}

#[test]
fn cpu_instrs_01_special() {
    run_blargg_rom("blargg/cpu_instrs/individual/01-special.gb");
}

#[test]
fn cpu_instrs_02_interrupts() {
    run_blargg_rom("blargg/cpu_instrs/individual/02-interrupts.gb");
}

#[test]
fn cpu_instrs_03_op_sp_hl() {
    run_blargg_rom("blargg/cpu_instrs/individual/03-op sp,hl.gb");
}

#[test]
fn cpu_instrs_04_op_r_imm() {
    run_blargg_rom("blargg/cpu_instrs/individual/04-op r,imm.gb");
}

#[test]
fn cpu_instrs_05_op_rp() {
    run_blargg_rom("blargg/cpu_instrs/individual/05-op rp.gb");
}

#[test]
fn cpu_instrs_06_ld_r_r() {
    run_blargg_rom("blargg/cpu_instrs/individual/06-ld r,r.gb");
}

#[test]
fn cpu_instrs_07_jr_jp_call_ret_rst() {
    run_blargg_rom("blargg/cpu_instrs/individual/07-jr,jp,call,ret,rst.gb");
}

#[test]
fn cpu_instrs_08_misc_instrs() {
    run_blargg_rom("blargg/cpu_instrs/individual/08-misc instrs.gb");
}

#[test]
fn cpu_instrs_09_op_r_r() {
    run_blargg_rom("blargg/cpu_instrs/individual/09-op r,r.gb");
}

#[test]
fn cpu_instrs_10_bit_ops() {
    run_blargg_rom("blargg/cpu_instrs/individual/10-bit ops.gb");
}

#[test]
fn cpu_instrs_11_op_a_hl() {
    run_blargg_rom("blargg/cpu_instrs/individual/11-op a,(hl).gb");
}

#[test]
fn cpu_instrs_all() {
    run_blargg_rom("blargg/cpu_instrs/cpu_instrs.gb");
}

#[test]
fn instr_timing() {
    run_blargg_rom("blargg/instr_timing/instr_timing.gb");
}

#[test]
fn mem_timing_01_read_timing() {
    run_blargg_rom("blargg/mem_timing/individual/01-read_timing.gb");
}

#[test]
fn mem_timing_02_write_timing() {
    run_blargg_rom("blargg/mem_timing/individual/02-write_timing.gb");
}

#[test]
fn mem_timing_03_modify_timing() {
    run_blargg_rom("blargg/mem_timing/individual/03-modify_timing.gb");
}

#[test]
fn mem_timing_all() {
    run_blargg_rom("blargg/mem_timing/mem_timing.gb");
}

const RAM_SIGNATURE: [u8; 3] = [0xDE, 0xB0, 0x61];
const RAM_SIGNATURE_START: usize = 1;
const RAM_TEXT_START: usize = RAM_SIGNATURE_START + RAM_SIGNATURE.len();
const RAM_RUNNING: u8 = 0x80;
const RAM_PASSED: u8 = 0x00;
const TEXT_TERMINATOR: u8 = 0x00;

fn has_ram_signature(ram: &[u8]) -> bool {
    ram.get(RAM_SIGNATURE_START..RAM_TEXT_START) == Some(&RAM_SIGNATURE[..])
}

fn run_blargg_ram_rom(relative_path: &str) {
    assert_blargg_ram_passes(relative_path, Model::Dmg);
}

#[cfg(feature = "cgb")]
fn run_cgb_blargg_ram_rom(relative_path: &str) {
    assert_blargg_ram_passes(relative_path, Model::Cgb);
}

fn assert_blargg_ram_passes(relative_path: &str, model: Model) {
    let mut gb = common::game_boy_with_model(common::load_rom(relative_path), model);
    let mut elapsed: u64 = 0;
    let mut seen_running = false;
    let mut completed = false;
    while elapsed < common::BLARGG_MAX_T_CYCLES {
        elapsed += u64::from(gb.step());
        let ram = gb.cartridge_ram();
        if !has_ram_signature(ram) {
            continue;
        }
        seen_running |= ram[0] == RAM_RUNNING;
        if seen_running && ram[0] != RAM_RUNNING {
            completed = true;
            break;
        }
    }
    let ram = gb.cartridge_ram();
    let status = ram.first().copied().unwrap_or(RAM_RUNNING);
    let text_bytes = ram.get(RAM_TEXT_START..).unwrap_or(&[]);
    let end = text_bytes
        .iter()
        .position(|&b| b == TEXT_TERMINATOR)
        .unwrap_or(text_bytes.len());
    let text = String::from_utf8_lossy(&text_bytes[..end]);
    assert!(
        completed,
        "ROM {relative_path} did not complete within the cycle limit"
    );
    assert!(
        has_ram_signature(ram) && status == RAM_PASSED,
        "ROM {relative_path} failed (status={status:#04x}):\n{text}"
    );
}

#[test]
fn dmg_sound_01_registers() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/01-registers.gb");
}

#[test]
fn dmg_sound_02_len_ctr() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/02-len ctr.gb");
}

#[test]
fn dmg_sound_03_trigger() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/03-trigger.gb");
}

#[test]
fn dmg_sound_04_sweep() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/04-sweep.gb");
}

#[test]
fn dmg_sound_05_sweep_details() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/05-sweep details.gb");
}

#[test]
fn dmg_sound_06_overflow_on_trigger() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/06-overflow on trigger.gb");
}

#[test]
fn dmg_sound_07_len_sweep_period_sync() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/07-len sweep period sync.gb");
}

#[test]
fn dmg_sound_08_len_ctr_during_power() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/08-len ctr during power.gb");
}

#[test]
fn dmg_sound_09_wave_read_while_on() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/09-wave read while on.gb");
}

#[test]
fn dmg_sound_10_wave_trigger_while_on() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/10-wave trigger while on.gb");
}

#[test]
fn dmg_sound_11_regs_after_power() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/11-regs after power.gb");
}

#[test]
fn dmg_sound_12_wave_write_while_on() {
    run_blargg_ram_rom("blargg/dmg_sound/rom_singles/12-wave write while on.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_01_registers() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/01-registers.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_02_len_ctr() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/02-len ctr.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_03_trigger() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/03-trigger.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_04_sweep() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/04-sweep.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_05_sweep_details() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/05-sweep details.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_06_overflow_on_trigger() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/06-overflow on trigger.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_07_len_sweep_period_sync() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/07-len sweep period sync.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_08_len_ctr_during_power() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/08-len ctr during power.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_09_wave_read_while_on() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/09-wave read while on.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_10_wave_trigger_while_on() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/10-wave trigger while on.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_11_regs_after_power() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/11-regs after power.gb");
}

#[cfg(feature = "cgb")]
#[test]
fn cgb_sound_12_wave() {
    run_cgb_blargg_ram_rom("blargg/cgb_sound/rom_singles/12-wave.gb");
}
