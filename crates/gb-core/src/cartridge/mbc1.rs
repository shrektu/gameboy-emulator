use super::OPEN_BUS;
use super::banking::{
    Mbc, RAM_ENABLE_END, ROM_BANK_0_END, non_zero_bank, ram_enable_requested, read_banked_ram,
    read_rom_bank, rom_bank_mask, write_banked_ram,
};

const BANK_HIGH_END: u16 = 0x5FFF;

const BANK_LOW_MASK: u8 = 0x1F;
const BANK_HIGH_MASK: u8 = 0x03;
const BANK_HIGH_SHIFT: usize = 5;
const MODE_MASK: u8 = 0x01;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Mbc1 {
    rom_bank_mask: usize,
    ram_enabled: bool,
    bank_low: u8,
    bank_high: u8,
    advanced_mode: bool,
}

impl Mbc1 {
    pub(crate) fn new(rom_size: usize) -> Mbc1 {
        Mbc1 {
            rom_bank_mask: rom_bank_mask(rom_size),
            ram_enabled: false,
            bank_low: 1,
            bank_high: 0,
            advanced_mode: false,
        }
    }

    #[cfg(feature = "save-state")]
    pub(super) fn is_valid(&self, live: &Mbc1) -> bool {
        self.rom_bank_mask == live.rom_bank_mask
            && (1..=BANK_LOW_MASK).contains(&self.bank_low)
            && self.bank_high <= BANK_HIGH_MASK
    }

    fn high_bank_bits(&self) -> usize {
        usize::from(self.bank_high) << BANK_HIGH_SHIFT
    }

    fn ram_bank(&self) -> usize {
        if self.advanced_mode {
            usize::from(self.bank_high)
        } else {
            0
        }
    }
}

impl Mbc for Mbc1 {
    fn write_register(&mut self, address: u16, value: u8) {
        if address <= RAM_ENABLE_END {
            self.ram_enabled = ram_enable_requested(value);
        } else if address <= ROM_BANK_0_END {
            self.bank_low = non_zero_bank(value & BANK_LOW_MASK);
        } else if address <= BANK_HIGH_END {
            self.bank_high = value & BANK_HIGH_MASK;
        } else {
            self.advanced_mode = (value & MODE_MASK) != 0;
        }
    }

    fn read_rom(&self, rom: &[u8], address: u16) -> u8 {
        let raw_bank = if address > ROM_BANK_0_END {
            self.high_bank_bits() | usize::from(self.bank_low)
        } else if self.advanced_mode {
            self.high_bank_bits()
        } else {
            0
        };
        read_rom_bank(rom, raw_bank & self.rom_bank_mask, address)
    }

    fn read_ram(&self, ram: &[u8], address: u16) -> u8 {
        if !self.ram_enabled {
            return OPEN_BUS;
        }
        read_banked_ram(ram, self.ram_bank(), address)
    }

    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8) {
        if self.ram_enabled {
            write_banked_ram(ram, self.ram_bank(), address, value);
        }
    }
}
