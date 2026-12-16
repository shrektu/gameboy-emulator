use super::OPEN_BUS;
use super::rtc::Rtc;

pub(crate) const RAM_ENABLE_END: u16 = 0x1FFF;
pub(crate) const ROM_BANK_0_END: u16 = 0x3FFF;
pub(crate) const RAM_ENABLE_VALUE: u8 = 0x0A;

const RAM_ENABLE_MASK: u8 = 0x0F;
const ROM_BANK_SIZE: usize = 16 * 1024;
const RAM_BANK_SIZE: usize = 8 * 1024;
const ROM_OFFSET_MASK: usize = ROM_BANK_SIZE - 1;
const RAM_OFFSET_MASK: usize = RAM_BANK_SIZE - 1;

pub(crate) trait Mbc {
    fn write_register(&mut self, address: u16, value: u8);
    fn read_rom(&self, rom: &[u8], address: u16) -> u8;
    fn read_ram(&self, ram: &[u8], address: u16) -> u8;
    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8);

    fn rtc(&self) -> Option<&Rtc> {
        None
    }

    fn rtc_mut(&mut self) -> Option<&mut Rtc> {
        None
    }
}

pub(crate) fn rom_bank_mask(rom_size: usize) -> usize {
    (rom_size / ROM_BANK_SIZE).max(1) - 1
}

pub(crate) fn ram_enable_requested(value: u8) -> bool {
    (value & RAM_ENABLE_MASK) == RAM_ENABLE_VALUE
}

pub(crate) fn non_zero_bank(bank: u8) -> u8 {
    if bank == 0 { 1 } else { bank }
}

pub(crate) fn read_rom_bank(rom: &[u8], bank: usize, address: u16) -> u8 {
    read_byte(
        rom,
        bank * ROM_BANK_SIZE + (usize::from(address) & ROM_OFFSET_MASK),
    )
}

pub(crate) fn read_switchable_rom(rom: &[u8], switchable_bank: usize, address: u16) -> u8 {
    let bank = if address <= ROM_BANK_0_END {
        0
    } else {
        switchable_bank
    };
    read_rom_bank(rom, bank, address)
}

pub(crate) fn read_byte(memory: &[u8], offset: usize) -> u8 {
    memory.get(offset).copied().unwrap_or(OPEN_BUS)
}

pub(crate) fn write_byte(ram: &mut [u8], offset: usize, value: u8) {
    if let Some(slot) = ram.get_mut(offset) {
        *slot = value;
    }
}

pub(crate) fn read_banked_ram(ram: &[u8], bank: usize, address: u16) -> u8 {
    if ram.is_empty() {
        return OPEN_BUS;
    }
    read_byte(ram, banked_ram_offset(ram.len(), bank, address))
}

pub(crate) fn write_banked_ram(ram: &mut [u8], bank: usize, address: u16, value: u8) {
    if ram.is_empty() {
        return;
    }
    write_byte(ram, banked_ram_offset(ram.len(), bank, address), value);
}

fn banked_ram_offset(ram_len: usize, bank: usize, address: u16) -> usize {
    let local = usize::from(address) & RAM_OFFSET_MASK;
    if ram_len <= RAM_BANK_SIZE {
        return local & (ram_len - 1);
    }
    let bank_count = ram_len / RAM_BANK_SIZE;
    (bank & (bank_count - 1)) * RAM_BANK_SIZE + local
}
