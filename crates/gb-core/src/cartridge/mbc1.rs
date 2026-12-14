use super::OPEN_BUS;

const RAM_ENABLE_END: u16 = 0x1FFF;
const BANK_LOW_END: u16 = 0x3FFF;
const BANK_HIGH_END: u16 = 0x5FFF;

const RAM_ENABLE_MASK: u8 = 0x0F;
const RAM_ENABLE_VALUE: u8 = 0x0A;
const BANK_LOW_MASK: u8 = 0x1F;
const BANK_HIGH_MASK: u8 = 0x03;
const BANK_HIGH_SHIFT: usize = 5;
const MODE_MASK: u8 = 0x01;

const ROM_BANK_SIZE: usize = 16 * 1024;
const RAM_BANK_SIZE: usize = 8 * 1024;
const ROM_OFFSET_MASK: usize = ROM_BANK_SIZE - 1;
const RAM_OFFSET_MASK: usize = RAM_BANK_SIZE - 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mbc1 {
    rom_bank_mask: usize,
    ram_enabled: bool,
    bank_low: u8,
    bank_high: u8,
    advanced_mode: bool,
}

impl Mbc1 {
    pub(crate) fn new(rom_size: usize) -> Mbc1 {
        let bank_count = (rom_size / ROM_BANK_SIZE).max(1);
        Mbc1 {
            rom_bank_mask: bank_count - 1,
            ram_enabled: false,
            bank_low: 1,
            bank_high: 0,
            advanced_mode: false,
        }
    }

    pub(crate) fn write_register(&mut self, address: u16, value: u8) {
        if address <= RAM_ENABLE_END {
            self.ram_enabled = (value & RAM_ENABLE_MASK) == RAM_ENABLE_VALUE;
        } else if address <= BANK_LOW_END {
            let masked = value & BANK_LOW_MASK;
            self.bank_low = if masked == 0 { 1 } else { masked };
        } else if address <= BANK_HIGH_END {
            self.bank_high = value & BANK_HIGH_MASK;
        } else {
            self.advanced_mode = (value & MODE_MASK) != 0;
        }
    }

    pub(crate) fn read_rom(&self, rom: &[u8], address: u16) -> u8 {
        let raw_bank = if address <= BANK_LOW_END {
            if self.advanced_mode {
                usize::from(self.bank_high) << BANK_HIGH_SHIFT
            } else {
                0
            }
        } else {
            (usize::from(self.bank_high) << BANK_HIGH_SHIFT) | usize::from(self.bank_low)
        };
        let bank = raw_bank & self.rom_bank_mask;
        let offset = bank * ROM_BANK_SIZE + (usize::from(address) & ROM_OFFSET_MASK);
        rom.get(offset).copied().unwrap_or(OPEN_BUS)
    }

    pub(crate) fn read_ram(&self, ram: &[u8], address: u16) -> u8 {
        if !self.ram_enabled || ram.is_empty() {
            return OPEN_BUS;
        }
        let offset = self.ram_offset(ram.len(), address);
        ram.get(offset).copied().unwrap_or(OPEN_BUS)
    }

    pub(crate) fn write_ram(&self, ram: &mut [u8], address: u16, value: u8) {
        if !self.ram_enabled || ram.is_empty() {
            return;
        }
        let offset = self.ram_offset(ram.len(), address);
        if let Some(slot) = ram.get_mut(offset) {
            *slot = value;
        }
    }

    fn ram_offset(&self, ram_len: usize, address: u16) -> usize {
        let local = usize::from(address) & RAM_OFFSET_MASK;
        if ram_len <= RAM_BANK_SIZE {
            return local & (ram_len - 1);
        }
        let bank_count = ram_len / RAM_BANK_SIZE;
        let raw_bank = if self.advanced_mode {
            usize::from(self.bank_high)
        } else {
            0
        };
        let bank = raw_bank & (bank_count - 1);
        bank * RAM_BANK_SIZE + local
    }
}
