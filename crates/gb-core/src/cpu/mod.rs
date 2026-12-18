mod alu;
mod cb;
mod instructions;
pub(crate) mod registers;
#[cfg(test)]
mod tests;

use crate::debug::{CpuMode, CpuSnapshot};
use crate::model::ModelSpec;
use registers::{Flags, Registers};

const INTERRUPT_VECTOR_BASE: u16 = 0x0040;
const INTERRUPT_VECTOR_STRIDE: u16 = 8;
const CANCELLED_DISPATCH_VECTOR: u16 = 0x0000;

const FIELD_MASK: u8 = 0x07;
const MIDDLE_FIELD_SHIFT: u8 = 3;

pub(super) const IME_DELAY_M_CYCLES: u8 = 2;
const BOOT_SP: u16 = 0xFFFE;
const BOOT_PC: u16 = 0x0100;

pub(crate) trait Bus {
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
    fn idle(&mut self);
    fn switch_speed(&mut self) -> bool {
        false
    }
    fn set_halted(&mut self, _halted: bool) {}
    fn pending_interrupts(&self) -> u8;
    fn acknowledge_interrupt(&mut self, mask: u8);
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) enum CpuState {
    Running,
    Halted,
    Locked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Cpu {
    pub(crate) registers: Registers,
    pub(crate) ime: bool,
    pub(crate) state: CpuState,
    ime_delay: u8,
    halt_bug: bool,
}

impl Cpu {
    pub(crate) fn new(spec: &ModelSpec, color_cart: bool) -> Cpu {
        let (de, hl) = if color_cart {
            (spec.boot_de, spec.boot_hl)
        } else {
            (spec.monochrome_cart_de, spec.monochrome_cart_hl)
        };
        let [a, f] = spec.boot_af.to_be_bytes();
        let [b, c] = spec.boot_bc.to_be_bytes();
        let [d, e] = de.to_be_bytes();
        let [h, l] = hl.to_be_bytes();
        Cpu {
            registers: Registers {
                a,
                f: Flags::from_bits_truncate(f),
                b,
                c,
                d,
                e,
                h,
                l,
                sp: BOOT_SP,
                pc: BOOT_PC,
            },
            ime: false,
            state: CpuState::Running,
            ime_delay: 0,
            halt_bug: false,
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self) -> bool {
        self.ime_delay <= IME_DELAY_M_CYCLES
    }

    pub(crate) fn snapshot(&self) -> CpuSnapshot {
        let mode = match self.state {
            CpuState::Running => CpuMode::Running,
            CpuState::Halted => CpuMode::Halted,
            CpuState::Locked => CpuMode::Locked,
        };
        CpuSnapshot {
            af: self.registers.af(),
            bc: self.registers.bc(),
            de: self.registers.de(),
            hl: self.registers.hl(),
            sp: self.registers.sp,
            pc: self.registers.pc,
            ime: self.ime,
            mode,
        }
    }

    pub(crate) fn step<B: Bus>(&mut self, bus: &mut B) {
        if self.state == CpuState::Locked {
            bus.idle();
            return;
        }

        let opcode = bus.read(self.registers.pc);
        if self.state == CpuState::Halted {
            if bus.pending_interrupts() == 0 {
                return;
            }
            self.state = CpuState::Running;
            bus.set_halted(false);
        }
        if self.ime && bus.pending_interrupts() != 0 {
            self.dispatch_interrupt(bus);
            return;
        }

        if self.halt_bug {
            self.halt_bug = false;
        } else {
            self.registers.pc = self.registers.pc.wrapping_add(1);
        }

        instructions::execute(self, bus, opcode);

        if self.ime_delay > 0 {
            self.ime_delay -= 1;
            if self.ime_delay == 0 {
                self.ime = true;
            }
        }
    }

    fn dispatch_interrupt<B: Bus>(&mut self, bus: &mut B) {
        self.ime = false;
        bus.idle();
        bus.idle();
        let return_pc = if self.halt_bug {
            self.halt_bug = false;
            self.registers.pc.wrapping_sub(1)
        } else {
            self.registers.pc
        };
        let [lo, hi] = return_pc.to_le_bytes();
        self.registers.sp = self.registers.sp.wrapping_sub(1);
        bus.write(self.registers.sp, hi);
        let pending = bus.pending_interrupts();
        self.registers.sp = self.registers.sp.wrapping_sub(1);
        bus.write(self.registers.sp, lo);

        if pending == 0 {
            self.registers.pc = CANCELLED_DISPATCH_VECTOR;
        } else {
            let bit = pending.trailing_zeros() as u8;
            bus.acknowledge_interrupt(1 << bit);
            self.registers.pc = INTERRUPT_VECTOR_BASE + INTERRUPT_VECTOR_STRIDE * u16::from(bit);
        }
    }

    fn fetch_u8<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let value = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);
        value
    }

    fn fetch_u16<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.fetch_u8(bus);
        let hi = self.fetch_u8(bus);
        u16::from_le_bytes([lo, hi])
    }

    fn push_u16<B: Bus>(&mut self, bus: &mut B, value: u16) {
        let [hi, lo] = value.to_be_bytes();
        self.registers.sp = self.registers.sp.wrapping_sub(1);
        bus.write(self.registers.sp, hi);
        self.registers.sp = self.registers.sp.wrapping_sub(1);
        bus.write(self.registers.sp, lo);
    }

    fn pop_u16<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = bus.read(self.registers.sp);
        self.registers.sp = self.registers.sp.wrapping_add(1);
        let hi = bus.read(self.registers.sp);
        self.registers.sp = self.registers.sp.wrapping_add(1);
        u16::from_le_bytes([lo, hi])
    }

    fn read_r8<B: Bus>(&mut self, bus: &mut B, index: u8) -> u8 {
        match index {
            0 => self.registers.b,
            1 => self.registers.c,
            2 => self.registers.d,
            3 => self.registers.e,
            4 => self.registers.h,
            5 => self.registers.l,
            6 => bus.read(self.registers.hl()),
            _ => self.registers.a,
        }
    }

    fn write_r8<B: Bus>(&mut self, bus: &mut B, index: u8, value: u8) {
        match index {
            0 => self.registers.b = value,
            1 => self.registers.c = value,
            2 => self.registers.d = value,
            3 => self.registers.e = value,
            4 => self.registers.h = value,
            5 => self.registers.l = value,
            6 => bus.write(self.registers.hl(), value),
            _ => self.registers.a = value,
        }
    }
}

fn low_field(opcode: u8) -> u8 {
    opcode & FIELD_MASK
}

fn middle_field(opcode: u8) -> u8 {
    (opcode >> MIDDLE_FIELD_SHIFT) & FIELD_MASK
}
