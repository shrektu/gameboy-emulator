use super::OPEN_BUS;
use super::banking::{
    Mbc, ROM_BANK_0_END, non_zero_bank, ram_enable_requested, read_byte, read_switchable_rom,
    rom_bank_mask, write_byte,
};

const ROM_BANK_SELECT_BIT: u16 = 0x0100;
const ROM_BANK_MASK: u8 = 0x0F;
const RAM_ADDR_MASK: usize = 0x01FF;
const RAM_HIGH_NIBBLE: u8 = 0xF0;
const RAM_LOW_NIBBLE_MASK: u8 = 0x0F;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Mbc2 {
    rom_bank_mask: usize,
    ram_enabled: bool,
    rom_bank: u8,
}

impl Mbc2 {
    pub(crate) fn new(rom_size: usize) -> Mbc2 {
        Mbc2 {
            rom_bank_mask: rom_bank_mask(rom_size),
            ram_enabled: false,
            rom_bank: 1,
        }
    }

    #[cfg(feature = "save-state")]
    pub(super) fn is_valid(&self, live: &Mbc2) -> bool {
        self.rom_bank_mask == live.rom_bank_mask && (1..=ROM_BANK_MASK).contains(&self.rom_bank)
    }
}

impl Mbc for Mbc2 {
    fn write_register(&mut self, address: u16, value: u8) {
        if address > ROM_BANK_0_END {
            return;
        }
        if (address & ROM_BANK_SELECT_BIT) == 0 {
            self.ram_enabled = ram_enable_requested(value);
        } else {
            self.rom_bank = non_zero_bank(value & ROM_BANK_MASK);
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
        let nibble = read_byte(ram, usize::from(address) & RAM_ADDR_MASK);
        (nibble & RAM_LOW_NIBBLE_MASK) | RAM_HIGH_NIBBLE
    }

    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8) {
        if self.ram_enabled {
            let offset = usize::from(address) & RAM_ADDR_MASK;
            write_byte(ram, offset, value & RAM_LOW_NIBBLE_MASK);
        }
    }
}
