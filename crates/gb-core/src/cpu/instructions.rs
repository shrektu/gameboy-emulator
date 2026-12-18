use super::registers::Flags;
use super::{Bus, Cpu, CpuState, IME_DELAY_M_CYCLES, alu, cb, low_field, middle_field};

const IO_PAGE_BASE: u16 = 0xFF00;
const RST_MASK: u16 = 0x0038;
const PAIR_MASK: u8 = 0x03;
const PAIR_SHIFT: u8 = 4;
const COND_MASK: u8 = 0x03;
const COND_SHIFT: u8 = 3;

#[derive(Copy, Clone)]
enum FourthPair {
    Sp,
    Af,
}

pub(crate) fn execute<B: Bus>(cpu: &mut Cpu, bus: &mut B, opcode: u8) {
    match opcode {
        0x00 => {}
        0x08 => {
            let addr = cpu.fetch_u16(bus);
            let [hi, lo] = cpu.registers.sp.to_be_bytes();
            bus.write(addr, lo);
            bus.write(addr.wrapping_add(1), hi);
        }
        0x10 => {
            let _ = cpu.fetch_u8(bus);
            if !bus.switch_speed() {
                cpu.state = CpuState::Halted;
                bus.set_halted(true);
            }
        }
        0x18 => {
            let offset = cpu.fetch_u8(bus);
            jump_relative(cpu, bus, offset);
        }
        0x20 | 0x28 | 0x30 | 0x38 => {
            let offset = cpu.fetch_u8(bus);
            if check_condition(cpu, opcode) {
                jump_relative(cpu, bus, offset);
            }
        }
        0x01 | 0x11 | 0x21 | 0x31 => {
            let value = cpu.fetch_u16(bus);
            write_rr(cpu, pair_field(opcode), FourthPair::Sp, value);
        }
        0x09 | 0x19 | 0x29 | 0x39 => {
            let value = read_rr(cpu, pair_field(opcode), FourthPair::Sp);
            bus.idle();
            alu::add_hl(&mut cpu.registers, value);
        }
        0x02 => bus.write(cpu.registers.bc(), cpu.registers.a),
        0x12 => bus.write(cpu.registers.de(), cpu.registers.a),
        0x22 => bus.write(post_increment_hl(cpu), cpu.registers.a),
        0x32 => bus.write(post_decrement_hl(cpu), cpu.registers.a),
        0x0A => cpu.registers.a = bus.read(cpu.registers.bc()),
        0x1A => cpu.registers.a = bus.read(cpu.registers.de()),
        0x2A => cpu.registers.a = bus.read(post_increment_hl(cpu)),
        0x3A => cpu.registers.a = bus.read(post_decrement_hl(cpu)),
        0x03 | 0x13 | 0x23 | 0x33 => {
            let idx = pair_field(opcode);
            let value = read_rr(cpu, idx, FourthPair::Sp).wrapping_add(1);
            bus.idle();
            write_rr(cpu, idx, FourthPair::Sp, value);
        }
        0x0B | 0x1B | 0x2B | 0x3B => {
            let idx = pair_field(opcode);
            let value = read_rr(cpu, idx, FourthPair::Sp).wrapping_sub(1);
            bus.idle();
            write_rr(cpu, idx, FourthPair::Sp, value);
        }
        0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C => {
            let idx = middle_field(opcode);
            let value = cpu.read_r8(bus, idx);
            let result = alu::inc_u8(&mut cpu.registers, value);
            cpu.write_r8(bus, idx, result);
        }
        0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
            let idx = middle_field(opcode);
            let value = cpu.read_r8(bus, idx);
            let result = alu::dec_u8(&mut cpu.registers, value);
            cpu.write_r8(bus, idx, result);
        }
        0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E => {
            let value = cpu.fetch_u8(bus);
            cpu.write_r8(bus, middle_field(opcode), value);
        }
        0x07 => {
            let a = cpu.registers.a;
            cpu.registers.a = alu::rlc(&mut cpu.registers, a, false);
        }
        0x0F => {
            let a = cpu.registers.a;
            cpu.registers.a = alu::rrc(&mut cpu.registers, a, false);
        }
        0x17 => {
            let a = cpu.registers.a;
            cpu.registers.a = alu::rl(&mut cpu.registers, a, false);
        }
        0x1F => {
            let a = cpu.registers.a;
            cpu.registers.a = alu::rr(&mut cpu.registers, a, false);
        }
        0x27 => alu::daa(&mut cpu.registers),
        0x2F => alu::cpl(&mut cpu.registers),
        0x37 => alu::scf(&mut cpu.registers),
        0x3F => alu::ccf(&mut cpu.registers),
        0x76 => {
            if !cpu.ime && bus.pending_interrupts() != 0 {
                cpu.halt_bug = true;
            } else {
                cpu.state = CpuState::Halted;
                bus.set_halted(true);
            }
        }
        0x40..=0x7F => {
            let value = cpu.read_r8(bus, low_field(opcode));
            cpu.write_r8(bus, middle_field(opcode), value);
        }
        0x80..=0xBF => {
            let value = cpu.read_r8(bus, low_field(opcode));
            apply_alu(cpu, middle_field(opcode), value);
        }
        0xC0 | 0xC8 | 0xD0 | 0xD8 => {
            bus.idle();
            if check_condition(cpu, opcode) {
                ret(cpu, bus);
            }
        }
        0xC1 | 0xD1 | 0xE1 | 0xF1 => {
            let value = cpu.pop_u16(bus);
            write_rr(cpu, pair_field(opcode), FourthPair::Af, value);
        }
        0xC2 | 0xCA | 0xD2 | 0xDA => {
            let addr = cpu.fetch_u16(bus);
            if check_condition(cpu, opcode) {
                jump(cpu, bus, addr);
            }
        }
        0xC3 => {
            let addr = cpu.fetch_u16(bus);
            jump(cpu, bus, addr);
        }
        0xC4 | 0xCC | 0xD4 | 0xDC => {
            let addr = cpu.fetch_u16(bus);
            if check_condition(cpu, opcode) {
                call(cpu, bus, addr);
            }
        }
        0xC5 | 0xD5 | 0xE5 | 0xF5 => {
            let value = read_rr(cpu, pair_field(opcode), FourthPair::Af);
            bus.idle();
            cpu.push_u16(bus, value);
        }
        0xC6 | 0xCE | 0xD6 | 0xDE | 0xE6 | 0xEE | 0xF6 | 0xFE => {
            let value = cpu.fetch_u8(bus);
            apply_alu(cpu, middle_field(opcode), value);
        }
        0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
            call(cpu, bus, u16::from(opcode) & RST_MASK);
        }
        0xC9 => ret(cpu, bus),
        0xCB => cb::execute_cb(cpu, bus),
        0xCD => {
            let addr = cpu.fetch_u16(bus);
            call(cpu, bus, addr);
        }
        0xD9 => {
            ret(cpu, bus);
            cpu.ime = true;
        }
        0xE0 => {
            let offset = cpu.fetch_u8(bus);
            bus.write(IO_PAGE_BASE + u16::from(offset), cpu.registers.a);
        }
        0xE2 => bus.write(IO_PAGE_BASE + u16::from(cpu.registers.c), cpu.registers.a),
        0xE8 => {
            let offset = cpu.fetch_u8(bus);
            bus.idle();
            bus.idle();
            cpu.registers.sp = alu::add_sp_e8(&mut cpu.registers, offset);
        }
        0xE9 => cpu.registers.pc = cpu.registers.hl(),
        0xEA => {
            let addr = cpu.fetch_u16(bus);
            bus.write(addr, cpu.registers.a);
        }
        0xF0 => {
            let offset = cpu.fetch_u8(bus);
            cpu.registers.a = bus.read(IO_PAGE_BASE + u16::from(offset));
        }
        0xF2 => cpu.registers.a = bus.read(IO_PAGE_BASE + u16::from(cpu.registers.c)),
        0xF3 => {
            cpu.ime = false;
            cpu.ime_delay = 0;
        }
        0xF8 => {
            let offset = cpu.fetch_u8(bus);
            bus.idle();
            let result = alu::add_sp_e8(&mut cpu.registers, offset);
            cpu.registers.set_hl(result);
        }
        0xF9 => {
            bus.idle();
            cpu.registers.sp = cpu.registers.hl();
        }
        0xFA => {
            let addr = cpu.fetch_u16(bus);
            cpu.registers.a = bus.read(addr);
        }
        0xFB => {
            if !cpu.ime && cpu.ime_delay == 0 {
                cpu.ime_delay = IME_DELAY_M_CYCLES;
            }
        }
        0xD3 | 0xDB | 0xDD | 0xE3 | 0xE4 | 0xEB | 0xEC | 0xED | 0xF4 | 0xFC | 0xFD => {
            cpu.state = CpuState::Locked;
        }
    }
}

fn apply_alu(cpu: &mut Cpu, op: u8, value: u8) {
    match op {
        0 => alu::add_a(&mut cpu.registers, value),
        1 => alu::adc_a(&mut cpu.registers, value),
        2 => alu::sub_a(&mut cpu.registers, value),
        3 => alu::sbc_a(&mut cpu.registers, value),
        4 => alu::and_a(&mut cpu.registers, value),
        5 => alu::xor_a(&mut cpu.registers, value),
        6 => alu::or_a(&mut cpu.registers, value),
        _ => alu::cp_a(&mut cpu.registers, value),
    }
}

fn check_condition(cpu: &Cpu, opcode: u8) -> bool {
    match (opcode >> COND_SHIFT) & COND_MASK {
        0 => !cpu.registers.f.contains(Flags::ZERO),
        1 => cpu.registers.f.contains(Flags::ZERO),
        2 => !cpu.registers.f.contains(Flags::CARRY),
        _ => cpu.registers.f.contains(Flags::CARRY),
    }
}

fn jump<B: Bus>(cpu: &mut Cpu, bus: &mut B, addr: u16) {
    bus.idle();
    cpu.registers.pc = addr;
}

fn jump_relative<B: Bus>(cpu: &mut Cpu, bus: &mut B, offset: u8) {
    let target = cpu
        .registers
        .pc
        .wrapping_add_signed(i16::from(offset as i8));
    jump(cpu, bus, target);
}

fn call<B: Bus>(cpu: &mut Cpu, bus: &mut B, addr: u16) {
    bus.idle();
    cpu.push_u16(bus, cpu.registers.pc);
    cpu.registers.pc = addr;
}

fn ret<B: Bus>(cpu: &mut Cpu, bus: &mut B) {
    let addr = cpu.pop_u16(bus);
    jump(cpu, bus, addr);
}

fn post_increment_hl(cpu: &mut Cpu) -> u16 {
    let hl = cpu.registers.hl();
    cpu.registers.set_hl(hl.wrapping_add(1));
    hl
}

fn post_decrement_hl(cpu: &mut Cpu) -> u16 {
    let hl = cpu.registers.hl();
    cpu.registers.set_hl(hl.wrapping_sub(1));
    hl
}

fn pair_field(opcode: u8) -> u8 {
    (opcode >> PAIR_SHIFT) & PAIR_MASK
}

fn read_rr(cpu: &Cpu, idx: u8, fourth: FourthPair) -> u16 {
    match (idx, fourth) {
        (0, _) => cpu.registers.bc(),
        (1, _) => cpu.registers.de(),
        (2, _) => cpu.registers.hl(),
        (_, FourthPair::Sp) => cpu.registers.sp,
        (_, FourthPair::Af) => cpu.registers.af(),
    }
}

fn write_rr(cpu: &mut Cpu, idx: u8, fourth: FourthPair, value: u16) {
    match (idx, fourth) {
        (0, _) => cpu.registers.set_bc(value),
        (1, _) => cpu.registers.set_de(value),
        (2, _) => cpu.registers.set_hl(value),
        (_, FourthPair::Sp) => cpu.registers.sp = value,
        (_, FourthPair::Af) => cpu.registers.set_af(value),
    }
}
