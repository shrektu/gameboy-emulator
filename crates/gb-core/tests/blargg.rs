mod common;

const MAX_T_CYCLES: u64 = 60 * common::T_CYCLES_PER_SECOND;

fn run_blargg_rom(relative_path: &str) {
    let mut gb = common::game_boy(common::load_rom(relative_path));
    let output_bytes = common::run_serial(&mut gb, MAX_T_CYCLES, |out| {
        let text = String::from_utf8_lossy(out);
        text.contains("Passed") || text.contains("Failed")
    });
    let output = String::from_utf8_lossy(&output_bytes);
    assert!(
        output.contains("Passed"),
        "ROM {relative_path} did not pass. Output:\n{output}"
    );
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
