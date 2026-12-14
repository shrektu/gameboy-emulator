use super::{Bus, Cpu, alu, low_field, middle_field};

const GROUP_SHIFT: u8 = 6;

pub(crate) fn execute_cb<B: Bus>(cpu: &mut Cpu, bus: &mut B) {
    let opcode = cpu.fetch_u8(bus);
    let reg = low_field(opcode);
    let op = middle_field(opcode);
    let value = cpu.read_r8(bus, reg);

    match opcode >> GROUP_SHIFT {
        0 => {
            let result = match op {
                0 => alu::rlc(&mut cpu.registers, value, true),
                1 => alu::rrc(&mut cpu.registers, value, true),
                2 => alu::rl(&mut cpu.registers, value, true),
                3 => alu::rr(&mut cpu.registers, value, true),
                4 => alu::sla(&mut cpu.registers, value),
                5 => alu::sra(&mut cpu.registers, value),
                6 => alu::swap(&mut cpu.registers, value),
                _ => alu::srl(&mut cpu.registers, value),
            };
            cpu.write_r8(bus, reg, result);
        }
        1 => alu::bit(&mut cpu.registers, op, value),
        2 => cpu.write_r8(bus, reg, value & !(1 << op)),
        _ => cpu.write_r8(bus, reg, value | (1 << op)),
    }
}
