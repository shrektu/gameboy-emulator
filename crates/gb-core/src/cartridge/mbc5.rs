use super::OPEN_BUS;
use super::banking::{
    Mbc, RAM_ENABLE_END, RAM_ENABLE_VALUE, read_banked_ram, read_switchable_rom, rom_bank_mask,
    write_banked_ram,
};

const ROM_BANK_LOW_END: u16 = 0x2FFF;
const ROM_BANK_HIGH_END: u16 = 0x3FFF;
const RAM_BANK_END: u16 = 0x5FFF;

const ROM_BANK_HIGH_MASK: u8 = 0x01;
const RAM_BANK_MASK: u8 = 0x0F;
const RAM_BANK_RUMBLE_MASK: u8 = 0x07;
#[cfg(feature = "save-state")]
const ROM_BANK_MAX: u16 = 0x01FF;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Mbc5 {
    rom_bank_mask: usize,
    ram_bank_mask: u8,
    ram_enabled: bool,
    rom_bank: u16,
    ram_bank: u8,
}

impl Mbc5 {
    pub(crate) fn new(rom_size: usize, has_rumble: bool) -> Mbc5 {
        Mbc5 {
            rom_bank_mask: rom_bank_mask(rom_size),
            ram_bank_mask: if has_rumble {
                RAM_BANK_RUMBLE_MASK
            } else {
                RAM_BANK_MASK
            },
            ram_enabled: false,
            rom_bank: 1,
            ram_bank: 0,
        }
    }

    #[cfg(feature = "save-state")]
    pub(super) fn is_valid(&self, live: &Mbc5) -> bool {
        self.rom_bank_mask == live.rom_bank_mask
            && self.ram_bank_mask == live.ram_bank_mask
            && self.rom_bank <= ROM_BANK_MAX
            && self.ram_bank & !self.ram_bank_mask == 0
    }
}

impl Mbc for Mbc5 {
    fn write_register(&mut self, address: u16, value: u8) {
        let [low, high] = self.rom_bank.to_le_bytes();
        if address <= RAM_ENABLE_END {
            self.ram_enabled = value == RAM_ENABLE_VALUE;
        } else if address <= ROM_BANK_LOW_END {
            self.rom_bank = u16::from_le_bytes([value, high]);
        } else if address <= ROM_BANK_HIGH_END {
            self.rom_bank = u16::from_le_bytes([low, value & ROM_BANK_HIGH_MASK]);
        } else if address <= RAM_BANK_END {
            self.ram_bank = value & self.ram_bank_mask;
        }
    }

    fn read_rom(&self, rom: &[u8], address: u16) -> u8 {
        read_switchable_rom(
            rom,
            usize::from(self.rom_bank) & self.rom_bank_mask,
            address,
        )
    }

    fn read_ram(&self, ram: &[u8], address: u16) -> u8 {
        if !self.ram_enabled {
            return OPEN_BUS;
        }
        read_banked_ram(ram, usize::from(self.ram_bank), address)
    }

    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8) {
        if self.ram_enabled {
            write_banked_ram(ram, usize::from(self.ram_bank), address, value);
        }
    }
}
