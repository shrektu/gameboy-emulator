use super::banking::{Mbc, read_banked_ram, read_byte, write_banked_ram};

const RAM_BANK: usize = 0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct RomOnly;

impl Mbc for RomOnly {
    fn write_register(&mut self, _address: u16, _value: u8) {}

    fn read_rom(&self, rom: &[u8], address: u16) -> u8 {
        read_byte(rom, usize::from(address))
    }

    fn read_ram(&self, ram: &[u8], address: u16) -> u8 {
        read_banked_ram(ram, RAM_BANK, address)
    }

    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8) {
        write_banked_ram(ram, RAM_BANK, address, value);
    }
}
