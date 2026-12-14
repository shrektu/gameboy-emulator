use super::CartridgeError;

const MIN_ROM_LEN: usize = 0x0150;
const CHECKSUM_START: usize = 0x0134;
const CHECKSUM_END: usize = 0x014C;
const HEADER_CHECKSUM_ADDR: usize = 0x014D;
const CARTRIDGE_TYPE_ADDR: usize = 0x0147;
const ROM_SIZE_ADDR: usize = 0x0148;
const RAM_SIZE_ADDR: usize = 0x0149;

const MAX_ROM_SIZE_CODE: u8 = 8;
const MAX_ROM_ONLY_ROM_SIZE_CODE: u8 = 0;
const MAX_ROM_ONLY_RAM_SIZE_CODE: u8 = 2;
const MAX_MBC1_ROM_SIZE_CODE: u8 = 6;
const MAX_MBC1_RAM_SIZE_CODE: u8 = 3;
const BASE_ROM_SIZE: usize = 32 * 1024;
const RAM_2_KIB: usize = 2 * 1024;
const RAM_8_KIB: usize = 8 * 1024;
const RAM_32_KIB: usize = 32 * 1024;
const RAM_64_KIB: usize = 64 * 1024;
const RAM_128_KIB: usize = 128 * 1024;

const TYPE_ROM_ONLY: u8 = 0x00;
pub(crate) const TYPE_MBC1: u8 = 0x01;
pub(crate) const TYPE_MBC1_RAM: u8 = 0x02;
pub(crate) const TYPE_MBC1_RAM_BATTERY: u8 = 0x03;
const TYPE_ROM_RAM: u8 = 0x08;
const TYPE_ROM_RAM_BATTERY: u8 = 0x09;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CartridgeHeader {
    cartridge_type: u8,
    rom_size: usize,
    ram_size: usize,
    has_battery: bool,
    header_checksum: u8,
}

impl CartridgeHeader {
    pub fn parse(rom: &[u8]) -> Result<CartridgeHeader, CartridgeError> {
        if rom.len() < MIN_ROM_LEN {
            return Err(CartridgeError::Truncated);
        }

        let mut checksum: u8 = 0;
        for &byte in &rom[CHECKSUM_START..=CHECKSUM_END] {
            checksum = checksum.wrapping_sub(byte).wrapping_sub(1);
        }
        if checksum != rom[HEADER_CHECKSUM_ADDR] {
            return Err(CartridgeError::HeaderChecksum);
        }

        let rom_code = rom[ROM_SIZE_ADDR];
        if rom_code > MAX_ROM_SIZE_CODE {
            return Err(CartridgeError::UnsupportedRomSize(rom_code));
        }
        let rom_size = BASE_ROM_SIZE << rom_code;
        if rom.len() < rom_size {
            return Err(CartridgeError::Truncated);
        }

        let ram_code = rom[RAM_SIZE_ADDR];
        let cartridge_type = rom[CARTRIDGE_TYPE_ADDR];
        let has_ram = match cartridge_type {
            TYPE_ROM_ONLY => {
                if rom_code > MAX_ROM_ONLY_ROM_SIZE_CODE {
                    return Err(CartridgeError::UnsupportedRomSize(rom_code));
                }
                false
            }
            TYPE_ROM_RAM | TYPE_ROM_RAM_BATTERY => {
                if rom_code > MAX_ROM_ONLY_ROM_SIZE_CODE {
                    return Err(CartridgeError::UnsupportedRomSize(rom_code));
                }
                if ram_code > MAX_ROM_ONLY_RAM_SIZE_CODE {
                    return Err(CartridgeError::UnsupportedRamSize(ram_code));
                }
                true
            }
            TYPE_MBC1 => {
                if rom_code > MAX_MBC1_ROM_SIZE_CODE {
                    return Err(CartridgeError::UnsupportedRomSize(rom_code));
                }
                false
            }
            TYPE_MBC1_RAM | TYPE_MBC1_RAM_BATTERY => {
                if rom_code > MAX_MBC1_ROM_SIZE_CODE {
                    return Err(CartridgeError::UnsupportedRomSize(rom_code));
                }
                if ram_code > MAX_MBC1_RAM_SIZE_CODE {
                    return Err(CartridgeError::UnsupportedRamSize(ram_code));
                }
                true
            }
            _ => return Err(CartridgeError::UnsupportedMapper(cartridge_type)),
        };

        let ram_size = if has_ram {
            match ram_code {
                0 => 0,
                1 => RAM_2_KIB,
                2 => RAM_8_KIB,
                3 => RAM_32_KIB,
                4 => RAM_128_KIB,
                5 => RAM_64_KIB,
                _ => return Err(CartridgeError::UnsupportedRamSize(ram_code)),
            }
        } else {
            0
        };

        let has_battery = matches!(cartridge_type, TYPE_MBC1_RAM_BATTERY | TYPE_ROM_RAM_BATTERY);

        Ok(CartridgeHeader {
            cartridge_type,
            rom_size,
            ram_size,
            has_battery,
            header_checksum: checksum,
        })
    }

    pub fn ram_size(&self) -> usize {
        self.ram_size
    }

    pub fn has_battery(&self) -> bool {
        self.has_battery
    }

    pub(crate) fn rom_size(&self) -> usize {
        self.rom_size
    }

    pub(crate) fn cartridge_type(&self) -> u8 {
        self.cartridge_type
    }

    pub(crate) fn header_checksum(&self) -> u8 {
        self.header_checksum
    }
}
