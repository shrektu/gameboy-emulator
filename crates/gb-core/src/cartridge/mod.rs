mod header;
mod mbc1;

use core::fmt;
use core::ops::{Deref, DerefMut};

pub use header::CartridgeHeader;
use header::{TYPE_MBC1, TYPE_MBC1_RAM, TYPE_MBC1_RAM_BATTERY};
use mbc1::Mbc1;

pub(crate) const ROM_END: u16 = 0x7FFF;
pub(crate) const RAM_START: u16 = 0xA000;
pub(crate) const RAM_END: u16 = 0xBFFF;
const OPEN_BUS: u8 = 0xFF;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CartridgeError {
    Truncated,
    HeaderChecksum,
    UnsupportedMapper(u8),
    UnsupportedRomSize(u8),
    UnsupportedRamSize(u8),
    RamTooSmall { required: usize, provided: usize },
}

impl fmt::Display for CartridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CartridgeError::Truncated => write!(f, "ROM is truncated"),
            CartridgeError::HeaderChecksum => write!(f, "invalid cartridge header checksum"),
            CartridgeError::UnsupportedMapper(code) => {
                write!(f, "unsupported cartridge mapper: 0x{code:02X}")
            }
            CartridgeError::UnsupportedRomSize(code) => {
                write!(f, "unsupported ROM size code: 0x{code:02X}")
            }
            CartridgeError::UnsupportedRamSize(code) => {
                write!(f, "unsupported RAM size code: 0x{code:02X}")
            }
            CartridgeError::RamTooSmall { required, provided } => {
                write!(
                    f,
                    "RAM buffer too small: required {required} bytes, provided {provided}"
                )
            }
        }
    }
}

enum Mapper {
    RomOnly,
    Mbc1(Mbc1),
}

pub(crate) struct Cartridge<R, S> {
    rom: R,
    ram: S,
    header: CartridgeHeader,
    mapper: Mapper,
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> Cartridge<R, S> {
    pub(crate) fn new(rom: R, ram: S) -> Result<Cartridge<R, S>, CartridgeError> {
        let header = CartridgeHeader::parse(&rom)?;
        let required = header.ram_size();
        let provided = ram.len();
        if provided < required {
            return Err(CartridgeError::RamTooSmall { required, provided });
        }

        let mapper = match header.cartridge_type() {
            TYPE_MBC1 | TYPE_MBC1_RAM | TYPE_MBC1_RAM_BATTERY => {
                Mapper::Mbc1(Mbc1::new(header.rom_size()))
            }
            _ => Mapper::RomOnly,
        };

        Ok(Cartridge {
            rom,
            ram,
            header,
            mapper,
        })
    }

    pub(crate) fn read(&self, address: u16) -> u8 {
        if address <= ROM_END {
            return match &self.mapper {
                Mapper::RomOnly => self
                    .rom
                    .get(usize::from(address))
                    .copied()
                    .unwrap_or(OPEN_BUS),
                Mapper::Mbc1(mbc1) => mbc1.read_rom(&self.rom, address),
            };
        }

        if (RAM_START..=RAM_END).contains(&address) {
            let ram = self.ram();
            return match &self.mapper {
                Mapper::RomOnly => {
                    if ram.is_empty() {
                        OPEN_BUS
                    } else {
                        let offset = usize::from(address - RAM_START) & (ram.len() - 1);
                        ram.get(offset).copied().unwrap_or(OPEN_BUS)
                    }
                }
                Mapper::Mbc1(mbc1) => mbc1.read_ram(ram, address),
            };
        }

        OPEN_BUS
    }

    pub(crate) fn write(&mut self, address: u16, value: u8) {
        if address <= ROM_END {
            if let Mapper::Mbc1(mbc1) = &mut self.mapper {
                mbc1.write_register(address, value);
            }
            return;
        }

        if (RAM_START..=RAM_END).contains(&address) {
            let ram = &mut self.ram[..self.header.ram_size()];
            match &self.mapper {
                Mapper::RomOnly => {
                    if !ram.is_empty() {
                        let offset = usize::from(address - RAM_START) & (ram.len() - 1);
                        if let Some(slot) = ram.get_mut(offset) {
                            *slot = value;
                        }
                    }
                }
                Mapper::Mbc1(mbc1) => mbc1.write_ram(ram, address, value),
            }
        }
    }

    pub(crate) fn ram(&self) -> &[u8] {
        &self.ram[..self.header.ram_size()]
    }

    pub(crate) fn header(&self) -> CartridgeHeader {
        self.header
    }
}
