use super::OPEN_BUS;
use super::banking::{
    Mbc, RAM_ENABLE_END, ROM_BANK_0_END, non_zero_bank, ram_enable_requested, read_banked_ram,
    read_switchable_rom, rom_bank_mask, write_banked_ram,
};
use super::rtc::{Rtc, selects_rtc_register};

const RAM_OR_RTC_END: u16 = 0x5FFF;

const STANDARD_ROM_MAX_SIZE: usize = 2 * 1024 * 1024;
const STANDARD_RAM_MAX_SIZE: usize = 32 * 1024;
const STANDARD_ROM_BANK_MASK: u8 = 0x7F;
const MBC30_ROM_BANK_MASK: u8 = 0xFF;
const STANDARD_RAM_BANK_MAX: u8 = 0x03;
const MBC30_RAM_BANK_MAX: u8 = 0x07;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Mbc3 {
    rom_bank_mask: usize,
    rom_bank_register_mask: u8,
    ram_bank_max: u8,
    ram_rtc_enabled: bool,
    rom_bank: u8,
    ram_or_rtc: u8,
    rtc: Option<Rtc>,
}

impl Mbc3 {
    pub(crate) fn new(rom_size: usize, ram_size: usize, has_rtc: bool) -> Mbc3 {
        let is_mbc30 = rom_size > STANDARD_ROM_MAX_SIZE || ram_size > STANDARD_RAM_MAX_SIZE;
        Mbc3 {
            rom_bank_mask: rom_bank_mask(rom_size),
            rom_bank_register_mask: if is_mbc30 {
                MBC30_ROM_BANK_MASK
            } else {
                STANDARD_ROM_BANK_MASK
            },
            ram_bank_max: if is_mbc30 {
                MBC30_RAM_BANK_MAX
            } else {
                STANDARD_RAM_BANK_MAX
            },
            ram_rtc_enabled: false,
            rom_bank: 1,
            ram_or_rtc: 0,
            rtc: has_rtc.then(Rtc::new),
        }
    }

    #[cfg(feature = "save-state")]
    pub(super) fn is_valid(&self, live: &Mbc3) -> bool {
        self.rom_bank_mask == live.rom_bank_mask
            && self.rom_bank_register_mask == live.rom_bank_register_mask
            && self.ram_bank_max == live.ram_bank_max
            && self.rtc.is_some() == live.rtc.is_some()
            && self.rtc.is_none_or(|rtc| rtc.is_valid())
    }

    fn ram_bank(&self) -> Option<usize> {
        (self.ram_or_rtc <= self.ram_bank_max).then_some(usize::from(self.ram_or_rtc))
    }
}

impl Mbc for Mbc3 {
    fn write_register(&mut self, address: u16, value: u8) {
        if address <= RAM_ENABLE_END {
            self.ram_rtc_enabled = ram_enable_requested(value);
        } else if address <= ROM_BANK_0_END {
            self.rom_bank = non_zero_bank(value & self.rom_bank_register_mask);
        } else if address <= RAM_OR_RTC_END {
            self.ram_or_rtc = value;
        } else if let Some(rtc) = &mut self.rtc {
            rtc.write_latch(value);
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
        if !self.ram_rtc_enabled {
            return OPEN_BUS;
        }
        if selects_rtc_register(self.ram_or_rtc) {
            return self
                .rtc
                .as_ref()
                .map_or(OPEN_BUS, |rtc| rtc.read_register(self.ram_or_rtc));
        }
        self.ram_bank()
            .map_or(OPEN_BUS, |bank| read_banked_ram(ram, bank, address))
    }

    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8) {
        if !self.ram_rtc_enabled {
            return;
        }
        if selects_rtc_register(self.ram_or_rtc) {
            if let Some(rtc) = &mut self.rtc {
                rtc.write_register(self.ram_or_rtc, value);
            }
            return;
        }
        if let Some(bank) = self.ram_bank() {
            write_banked_ram(ram, bank, address, value);
        }
    }

    fn rtc(&self) -> Option<&Rtc> {
        self.rtc.as_ref()
    }

    fn rtc_mut(&mut self) -> Option<&mut Rtc> {
        self.rtc.as_mut()
    }
}
