mod banking;
mod header;
mod mbc1;
mod mbc2;
mod mbc3;
mod mbc5;
mod rom_only;
mod rtc;
#[cfg(feature = "save-state")]
mod state;

use core::fmt;
use core::ops::{Deref, DerefMut};

use banking::Mbc;
pub use header::CartridgeHeader;
#[cfg(feature = "save-state")]
pub(crate) use header::MAX_RAM_SIZE;
use header::{
    TYPE_MBC1, TYPE_MBC1_RAM, TYPE_MBC1_RAM_BATTERY, TYPE_MBC2, TYPE_MBC2_BATTERY, TYPE_MBC3,
    TYPE_MBC3_RAM, TYPE_MBC3_RAM_BATTERY, TYPE_MBC3_TIMER_BATTERY, TYPE_MBC3_TIMER_RAM_BATTERY,
    TYPE_MBC5, TYPE_MBC5_RAM, TYPE_MBC5_RAM_BATTERY, TYPE_MBC5_RUMBLE, TYPE_MBC5_RUMBLE_RAM,
    TYPE_MBC5_RUMBLE_RAM_BATTERY,
};
use mbc1::Mbc1;
use mbc2::Mbc2;
use mbc3::Mbc3;
use mbc5::Mbc5;
use rom_only::RomOnly;
use rtc::Rtc;
pub use rtc::{RTC_REGISTER_COUNT, RtcState};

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

#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) enum Mapper {
    RomOnly(RomOnly),
    Mbc1(Mbc1),
    Mbc2(Mbc2),
    Mbc3(Mbc3),
    Mbc5(Mbc5),
}

impl Mapper {
    fn for_header(header: &CartridgeHeader) -> Mapper {
        let rom_size = header.rom_size();
        match header.cartridge_type() {
            TYPE_MBC1 | TYPE_MBC1_RAM | TYPE_MBC1_RAM_BATTERY => Mapper::Mbc1(Mbc1::new(rom_size)),
            TYPE_MBC2 | TYPE_MBC2_BATTERY => Mapper::Mbc2(Mbc2::new(rom_size)),
            TYPE_MBC3
            | TYPE_MBC3_RAM
            | TYPE_MBC3_RAM_BATTERY
            | TYPE_MBC3_TIMER_BATTERY
            | TYPE_MBC3_TIMER_RAM_BATTERY => {
                Mapper::Mbc3(Mbc3::new(rom_size, header.ram_size(), header.has_rtc()))
            }
            TYPE_MBC5 | TYPE_MBC5_RAM | TYPE_MBC5_RAM_BATTERY => {
                Mapper::Mbc5(Mbc5::new(rom_size, false))
            }
            TYPE_MBC5_RUMBLE | TYPE_MBC5_RUMBLE_RAM | TYPE_MBC5_RUMBLE_RAM_BATTERY => {
                Mapper::Mbc5(Mbc5::new(rom_size, true))
            }
            _ => Mapper::RomOnly(RomOnly),
        }
    }

    fn mbc(&self) -> &dyn Mbc {
        match self {
            Mapper::RomOnly(rom_only) => rom_only,
            Mapper::Mbc1(mbc1) => mbc1,
            Mapper::Mbc2(mbc2) => mbc2,
            Mapper::Mbc3(mbc3) => mbc3,
            Mapper::Mbc5(mbc5) => mbc5,
        }
    }

    fn mbc_mut(&mut self) -> &mut dyn Mbc {
        match self {
            Mapper::RomOnly(rom_only) => rom_only,
            Mapper::Mbc1(mbc1) => mbc1,
            Mapper::Mbc2(mbc2) => mbc2,
            Mapper::Mbc3(mbc3) => mbc3,
            Mapper::Mbc5(mbc5) => mbc5,
        }
    }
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

        Ok(Cartridge {
            rom,
            ram,
            header,
            mapper: Mapper::for_header(&header),
        })
    }

    pub(crate) fn tick(&mut self, t_cycles: u32) {
        if let Some(rtc) = self.mapper.mbc_mut().rtc_mut() {
            rtc.tick(t_cycles);
        }
    }

    pub(crate) fn rtc_state(&self) -> Option<RtcState> {
        self.mapper.mbc().rtc().map(Rtc::state)
    }

    pub(crate) fn set_rtc_state(&mut self, state: RtcState) {
        if let Some(rtc) = self.mapper.mbc_mut().rtc_mut() {
            rtc.set_state(state);
        }
    }

    pub(crate) fn advance_rtc(&mut self, seconds: u64) {
        if let Some(rtc) = self.mapper.mbc_mut().rtc_mut() {
            rtc.advance_seconds(seconds);
        }
    }

    pub(crate) fn read(&self, address: u16) -> u8 {
        if address <= ROM_END {
            return self.mapper.mbc().read_rom(&self.rom, address);
        }
        if (RAM_START..=RAM_END).contains(&address) {
            return self.mapper.mbc().read_ram(self.ram(), address);
        }
        OPEN_BUS
    }

    pub(crate) fn write(&mut self, address: u16, value: u8) {
        let mbc = self.mapper.mbc_mut();
        if address <= ROM_END {
            mbc.write_register(address, value);
        } else if (RAM_START..=RAM_END).contains(&address) {
            mbc.write_ram(&mut self.ram[..self.header.ram_size()], address, value);
        }
    }

    pub(crate) fn ram(&self) -> &[u8] {
        &self.ram[..self.header.ram_size()]
    }

    pub(crate) fn header(&self) -> CartridgeHeader {
        self.header
    }
}
