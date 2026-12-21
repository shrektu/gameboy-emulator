use core::ops::{Deref, DerefMut};

use super::{HRAM_SIZE, SPEED_SWITCH_PAUSE_M_CYCLES, SystemBus, WRAM_SIZE};
use crate::cgb::CgbRegisters;
use crate::cpu::{Cpu, CpuState};
use crate::hdma::Hdma;
use crate::model::ColorMode;
use crate::ppu::VRAM_BYTES;
use crate::state::parts::{BusParts, BusPartsRef};

pub(crate) const FIXED_BULK_BYTES: usize = HRAM_SIZE + WRAM_SIZE + VRAM_BYTES;

const BULK_SECTIONS: usize = 4;

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> SystemBus<R, S> {
    pub(crate) fn color_mode(&self) -> ColorMode {
        self.color_mode
    }

    pub(crate) fn rom(&self) -> &[u8] {
        self.cartridge.rom()
    }

    pub(crate) fn parts(&self) -> BusPartsRef<'_> {
        BusPartsRef {
            interrupts: &self.interrupts,
            timer: &self.timer,
            serial: &self.serial,
            ppu: self.ppu.state(),
            apu: &self.apu,
            dma: &self.dma,
            joypad: &self.joypad,
            cgb: &self.cgb,
            hdma: &self.hdma,
            mapper: self.cartridge.mapper(),
            cpu_halted: &self.cpu_halted,
            stall_m_cycles: &self.stall_m_cycles,
            t_cycles: &self.t_cycles,
        }
    }

    pub(crate) fn is_valid_parts(&self, parts: &BusParts, cpu: &Cpu) -> bool {
        self.has_valid_timing(parts, cpu)
            && self.has_valid_peripherals(parts)
            && self.has_valid_model_state(parts)
    }

    fn has_valid_timing(&self, parts: &BusParts, cpu: &Cpu) -> bool {
        parts.stall_m_cycles <= SPEED_SWITCH_PAUSE_M_CYCLES
            && parts.cpu_halted == (cpu.state == CpuState::Halted)
            && parts.timer.is_valid(parts.cgb.is_double_speed())
            && parts.apu.is_valid(&self.apu, parts.t_cycles)
    }

    fn has_valid_peripherals(&self, parts: &BusParts) -> bool {
        parts.serial.is_valid(&self.serial)
            && parts.joypad.is_valid()
            && parts.dma.is_valid()
            && parts.ppu.is_valid(self.ppu.state())
            && parts.mapper.is_valid(self.cartridge.mapper())
    }

    fn has_valid_model_state(&self, parts: &BusParts) -> bool {
        let locked = self.color_mode == ColorMode::Compatibility;
        let color = self.color_mode == ColorMode::Color;
        parts.cgb.is_valid(locked)
            && (self.model.is_cgb() || parts.cgb == CgbRegisters::default())
            && parts.hdma.is_valid()
            && (color || parts.hdma == Hdma::new())
    }

    pub(crate) fn restore_parts(&mut self, parts: BusParts) {
        self.interrupts = parts.interrupts;
        self.timer = parts.timer;
        self.serial.restore(parts.serial);
        self.ppu.restore(parts.ppu);
        self.apu.restore(parts.apu);
        self.dma = parts.dma;
        self.joypad = parts.joypad;
        self.cgb = parts.cgb;
        self.hdma = parts.hdma;
        self.cartridge.restore_mapper(parts.mapper);
        self.cpu_halted = parts.cpu_halted;
        self.stall_m_cycles = parts.stall_m_cycles;
        self.t_cycles = parts.t_cycles;
    }

    pub(crate) fn ram_len(&self) -> usize {
        self.cartridge.ram().len()
    }

    pub(crate) fn bulk_len(&self) -> usize {
        FIXED_BULK_BYTES + self.ram_len()
    }

    pub(crate) fn bulk_sections(&self) -> [&[u8]; BULK_SECTIONS] {
        [
            &self.hram,
            &self.wram,
            self.ppu.vram(),
            self.cartridge.ram(),
        ]
    }

    pub(crate) fn restore_bulk(&mut self, mut bulk: &[u8]) {
        let sections: [&mut [u8]; BULK_SECTIONS] = [
            &mut self.hram,
            &mut self.wram,
            self.ppu.vram_mut(),
            self.cartridge.ram_mut(),
        ];
        for section in sections {
            let Some(chunk) = bulk.split_off(..section.len()) else {
                return;
            };
            section.copy_from_slice(chunk);
        }
    }
}
