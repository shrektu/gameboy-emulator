use core::ops::{Deref, DerefMut};

use crate::bus::SystemBus;
use crate::cartridge::{Cartridge, CartridgeError};
use crate::cpu::Cpu;
use crate::cpu::registers::Flags;
use crate::joypad::Buttons;

pub struct GameBoy<R, S> {
    cpu: Cpu,
    bus: SystemBus<R, S>,
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> GameBoy<R, S> {
    pub fn new(rom: R, ram: S) -> Result<GameBoy<R, S>, CartridgeError> {
        let cartridge = Cartridge::new(rom, ram)?;
        let mut cpu = Cpu::new_dmg();
        if cartridge.header().header_checksum() == 0 {
            cpu.registers.f = Flags::ZERO;
        }
        Ok(GameBoy {
            cpu,
            bus: SystemBus::new(cartridge),
        })
    }

    pub fn step(&mut self) -> u32 {
        let start = self.bus.t_cycles();
        self.cpu.step(&mut self.bus);
        self.bus.t_cycles().wrapping_sub(start) as u32
    }

    pub fn take_serial_output(&mut self) -> Option<u8> {
        self.bus.take_serial_output()
    }

    pub fn cartridge_ram(&self) -> &[u8] {
        self.bus.cartridge_ram()
    }

    pub fn set_buttons(&mut self, pressed: Buttons) {
        self.bus.set_buttons(pressed);
    }
}
