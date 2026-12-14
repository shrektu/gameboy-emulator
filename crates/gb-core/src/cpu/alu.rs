use super::registers::{Flags, Registers};

const LOW_NIBBLE_MASK: u8 = 0x0F;
const NIBBLE_BITS: u32 = 4;
const BIT_7_MASK: u8 = 0x80;
const BIT_0_MASK: u8 = 0x01;
const DAA_LOW_THRESHOLD: u8 = 0x09;
const DAA_HIGH_THRESHOLD: u8 = 0x99;
const DAA_LOW_ADJUST: u8 = 0x06;
const DAA_HIGH_ADJUST: u8 = 0x60;
const HALF_CARRY_16_MASK: u16 = 0x0FFF;

pub(crate) fn add_a(regs: &mut Registers, value: u8) {
    add_with_carry(regs, value, false);
}

pub(crate) fn adc_a(regs: &mut Registers, value: u8) {
    let carry = regs.f.contains(Flags::CARRY);
    add_with_carry(regs, value, carry);
}

fn add_with_carry(regs: &mut Registers, value: u8, carry: bool) {
    let c = u8::from(carry);
    let a = regs.a;
    let sum = u16::from(a) + u16::from(value) + u16::from(c);
    let result = sum as u8;
    let half = (a & LOW_NIBBLE_MASK) + (value & LOW_NIBBLE_MASK) + c > LOW_NIBBLE_MASK;

    regs.a = result;
    regs.f = Flags::empty();
    regs.f.set(Flags::ZERO, result == 0);
    regs.f.set(Flags::HALF_CARRY, half);
    regs.f.set(Flags::CARRY, sum > u16::from(u8::MAX));
}

pub(crate) fn sub_a(regs: &mut Registers, value: u8) {
    let (result, flags) = sub_with_borrow(regs.a, value, false);
    regs.a = result;
    regs.f = flags;
}

pub(crate) fn sbc_a(regs: &mut Registers, value: u8) {
    let carry = regs.f.contains(Flags::CARRY);
    let (result, flags) = sub_with_borrow(regs.a, value, carry);
    regs.a = result;
    regs.f = flags;
}

pub(crate) fn cp_a(regs: &mut Registers, value: u8) {
    let (_, flags) = sub_with_borrow(regs.a, value, false);
    regs.f = flags;
}

fn sub_with_borrow(a: u8, value: u8, carry: bool) -> (u8, Flags) {
    let c = u8::from(carry);
    let result = a.wrapping_sub(value).wrapping_sub(c);
    let half = (a & LOW_NIBBLE_MASK) < (value & LOW_NIBBLE_MASK) + c;
    let full_borrow = u16::from(a) < u16::from(value) + u16::from(c);

    let mut flags = Flags::SUBTRACT;
    flags.set(Flags::ZERO, result == 0);
    flags.set(Flags::HALF_CARRY, half);
    flags.set(Flags::CARRY, full_borrow);
    (result, flags)
}

pub(crate) fn and_a(regs: &mut Registers, value: u8) {
    regs.a &= value;
    regs.f = Flags::HALF_CARRY;
    regs.f.set(Flags::ZERO, regs.a == 0);
}

pub(crate) fn xor_a(regs: &mut Registers, value: u8) {
    regs.a ^= value;
    regs.f = Flags::empty();
    regs.f.set(Flags::ZERO, regs.a == 0);
}

pub(crate) fn or_a(regs: &mut Registers, value: u8) {
    regs.a |= value;
    regs.f = Flags::empty();
    regs.f.set(Flags::ZERO, regs.a == 0);
}

pub(crate) fn inc_u8(regs: &mut Registers, value: u8) -> u8 {
    let result = value.wrapping_add(1);
    regs.f.set(Flags::ZERO, result == 0);
    regs.f.remove(Flags::SUBTRACT);
    regs.f.set(
        Flags::HALF_CARRY,
        (value & LOW_NIBBLE_MASK) == LOW_NIBBLE_MASK,
    );
    result
}

pub(crate) fn dec_u8(regs: &mut Registers, value: u8) -> u8 {
    let result = value.wrapping_sub(1);
    regs.f.set(Flags::ZERO, result == 0);
    regs.f.insert(Flags::SUBTRACT);
    regs.f
        .set(Flags::HALF_CARRY, (value & LOW_NIBBLE_MASK) == 0);
    result
}

pub(crate) fn daa(regs: &mut Registers) {
    let mut a = regs.a;
    let subtract = regs.f.contains(Flags::SUBTRACT);
    let half_carry = regs.f.contains(Flags::HALF_CARRY);
    let carry = regs.f.contains(Flags::CARRY);

    if subtract {
        if carry {
            a = a.wrapping_sub(DAA_HIGH_ADJUST);
        }
        if half_carry {
            a = a.wrapping_sub(DAA_LOW_ADJUST);
        }
    } else {
        if carry || a > DAA_HIGH_THRESHOLD {
            a = a.wrapping_add(DAA_HIGH_ADJUST);
            regs.f.insert(Flags::CARRY);
        }
        if half_carry || (a & LOW_NIBBLE_MASK) > DAA_LOW_THRESHOLD {
            a = a.wrapping_add(DAA_LOW_ADJUST);
        }
    }

    regs.a = a;
    regs.f.set(Flags::ZERO, a == 0);
    regs.f.remove(Flags::HALF_CARRY);
}

pub(crate) fn cpl(regs: &mut Registers) {
    regs.a = !regs.a;
    regs.f.insert(Flags::SUBTRACT | Flags::HALF_CARRY);
}

pub(crate) fn scf(regs: &mut Registers) {
    regs.f.remove(Flags::SUBTRACT | Flags::HALF_CARRY);
    regs.f.insert(Flags::CARRY);
}

pub(crate) fn ccf(regs: &mut Registers) {
    let carry = regs.f.contains(Flags::CARRY);
    regs.f.remove(Flags::SUBTRACT | Flags::HALF_CARRY);
    regs.f.set(Flags::CARRY, !carry);
}

pub(crate) fn rlc(regs: &mut Registers, value: u8, set_zero: bool) -> u8 {
    let carry = (value & BIT_7_MASK) != 0;
    let result = value.rotate_left(1);
    set_rotate_flags(regs, result, carry, set_zero);
    result
}

pub(crate) fn rrc(regs: &mut Registers, value: u8, set_zero: bool) -> u8 {
    let carry = (value & BIT_0_MASK) != 0;
    let result = value.rotate_right(1);
    set_rotate_flags(regs, result, carry, set_zero);
    result
}

pub(crate) fn rl(regs: &mut Registers, value: u8, set_zero: bool) -> u8 {
    let old_carry = u8::from(regs.f.contains(Flags::CARRY));
    let carry = (value & BIT_7_MASK) != 0;
    let result = (value << 1) | old_carry;
    set_rotate_flags(regs, result, carry, set_zero);
    result
}

pub(crate) fn rr(regs: &mut Registers, value: u8, set_zero: bool) -> u8 {
    let old_carry = u8::from(regs.f.contains(Flags::CARRY)) << 7;
    let carry = (value & BIT_0_MASK) != 0;
    let result = (value >> 1) | old_carry;
    set_rotate_flags(regs, result, carry, set_zero);
    result
}

pub(crate) fn sla(regs: &mut Registers, value: u8) -> u8 {
    let carry = (value & BIT_7_MASK) != 0;
    let result = value << 1;
    set_rotate_flags(regs, result, carry, true);
    result
}

pub(crate) fn sra(regs: &mut Registers, value: u8) -> u8 {
    let carry = (value & BIT_0_MASK) != 0;
    let result = (value >> 1) | (value & BIT_7_MASK);
    set_rotate_flags(regs, result, carry, true);
    result
}

pub(crate) fn swap(regs: &mut Registers, value: u8) -> u8 {
    let result = value.rotate_left(NIBBLE_BITS);
    set_rotate_flags(regs, result, false, true);
    result
}

pub(crate) fn srl(regs: &mut Registers, value: u8) -> u8 {
    let carry = (value & BIT_0_MASK) != 0;
    let result = value >> 1;
    set_rotate_flags(regs, result, carry, true);
    result
}

fn set_rotate_flags(regs: &mut Registers, result: u8, carry: bool, set_zero: bool) {
    regs.f = Flags::empty();
    if set_zero {
        regs.f.set(Flags::ZERO, result == 0);
    }
    regs.f.set(Flags::CARRY, carry);
}

pub(crate) fn bit(regs: &mut Registers, bit_index: u8, value: u8) {
    let is_zero = (value & (1 << bit_index)) == 0;
    regs.f.set(Flags::ZERO, is_zero);
    regs.f.remove(Flags::SUBTRACT);
    regs.f.insert(Flags::HALF_CARRY);
}

pub(crate) fn add_hl(regs: &mut Registers, value: u16) {
    let hl = regs.hl();
    let result = hl.wrapping_add(value);
    let half = (hl & HALF_CARRY_16_MASK) + (value & HALF_CARRY_16_MASK) > HALF_CARRY_16_MASK;
    let carry = u32::from(hl) + u32::from(value) > u32::from(u16::MAX);

    regs.set_hl(result);
    regs.f.remove(Flags::SUBTRACT);
    regs.f.set(Flags::HALF_CARRY, half);
    regs.f.set(Flags::CARRY, carry);
}

pub(crate) fn add_sp_e8(regs: &mut Registers, offset: u8) -> u16 {
    let sp = regs.sp;
    let sp_lo = sp as u8;
    let half = (sp_lo & LOW_NIBBLE_MASK) + (offset & LOW_NIBBLE_MASK) > LOW_NIBBLE_MASK;
    let carry = u16::from(sp_lo) + u16::from(offset) > u16::from(u8::MAX);

    regs.f = Flags::empty();
    regs.f.set(Flags::HALF_CARRY, half);
    regs.f.set(Flags::CARRY, carry);

    sp.wrapping_add_signed(i16::from(offset as i8))
}
