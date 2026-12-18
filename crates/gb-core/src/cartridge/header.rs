use super::CartridgeError;

const MIN_ROM_LEN: usize = 0x0150;
const CHECKSUM_START: usize = 0x0134;
const CHECKSUM_END: usize = 0x014C;
const HEADER_CHECKSUM_ADDR: usize = 0x014D;
const CARTRIDGE_TYPE_ADDR: usize = 0x0147;
const ROM_SIZE_ADDR: usize = 0x0148;
const RAM_SIZE_ADDR: usize = 0x0149;
const CGB_FLAG_ADDR: usize = 0x0143;
const CGB_FLAG_BIT: u8 = 0x80;

const MAX_ROM_SIZE_CODE: u8 = 8;
const MAX_ROM_ONLY_ROM_SIZE_CODE: u8 = 0;
const MAX_MBC1_ROM_SIZE_CODE: u8 = 6;
const MAX_MBC2_ROM_SIZE_CODE: u8 = 3;
const MAX_MBC3_ROM_SIZE_CODE: u8 = 7;
const MAX_MBC5_ROM_SIZE_CODE: u8 = 8;
const RAM_CODE_NONE: u8 = 0;
const RAM_CODE_2_KIB: u8 = 1;
const RAM_CODE_8_KIB: u8 = 2;
const RAM_CODE_32_KIB: u8 = 3;
const RAM_CODE_128_KIB: u8 = 4;
const RAM_CODE_64_KIB: u8 = 5;
const BASE_ROM_SIZE: usize = 32 * 1024;
const MBC2_RAM_SIZE: usize = 512;
const RAM_2_KIB: usize = 2 * 1024;
const RAM_8_KIB: usize = 8 * 1024;
const RAM_32_KIB: usize = 32 * 1024;
const RAM_64_KIB: usize = 64 * 1024;
const RAM_128_KIB: usize = 128 * 1024;

#[cfg(feature = "save-state")]
pub(crate) const MAX_RAM_SIZE: usize = RAM_128_KIB;

const TYPE_ROM_ONLY: u8 = 0x00;
pub(crate) const TYPE_MBC1: u8 = 0x01;
pub(crate) const TYPE_MBC1_RAM: u8 = 0x02;
pub(crate) const TYPE_MBC1_RAM_BATTERY: u8 = 0x03;
pub(crate) const TYPE_MBC2: u8 = 0x05;
pub(crate) const TYPE_MBC2_BATTERY: u8 = 0x06;
const TYPE_ROM_RAM: u8 = 0x08;
const TYPE_ROM_RAM_BATTERY: u8 = 0x09;
pub(crate) const TYPE_MBC3_TIMER_BATTERY: u8 = 0x0F;
pub(crate) const TYPE_MBC3_TIMER_RAM_BATTERY: u8 = 0x10;
pub(crate) const TYPE_MBC3: u8 = 0x11;
pub(crate) const TYPE_MBC3_RAM: u8 = 0x12;
pub(crate) const TYPE_MBC3_RAM_BATTERY: u8 = 0x13;
pub(crate) const TYPE_MBC5: u8 = 0x19;
pub(crate) const TYPE_MBC5_RAM: u8 = 0x1A;
pub(crate) const TYPE_MBC5_RAM_BATTERY: u8 = 0x1B;
pub(crate) const TYPE_MBC5_RUMBLE: u8 = 0x1C;
pub(crate) const TYPE_MBC5_RUMBLE_RAM: u8 = 0x1D;
pub(crate) const TYPE_MBC5_RUMBLE_RAM_BATTERY: u8 = 0x1E;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CartridgeHeader {
    cartridge_type: u8,
    rom_size: usize,
    ram_size: usize,
    has_battery: bool,
    has_rtc: bool,
    header_checksum: u8,
    supports_cgb: bool,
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
        let limits = MapperLimits::for_type(cartridge_type)
            .ok_or(CartridgeError::UnsupportedMapper(cartridge_type))?;
        if rom_code > limits.max_rom_code {
            return Err(CartridgeError::UnsupportedRomSize(rom_code));
        }
        let ram_size = limits.ram.size(ram_code)?;

        let has_battery = matches!(
            cartridge_type,
            TYPE_ROM_RAM_BATTERY
                | TYPE_MBC1_RAM_BATTERY
                | TYPE_MBC2_BATTERY
                | TYPE_MBC3_TIMER_BATTERY
                | TYPE_MBC3_TIMER_RAM_BATTERY
                | TYPE_MBC3_RAM_BATTERY
                | TYPE_MBC5_RAM_BATTERY
                | TYPE_MBC5_RUMBLE_RAM_BATTERY
        );
        let has_rtc = matches!(
            cartridge_type,
            TYPE_MBC3_TIMER_BATTERY | TYPE_MBC3_TIMER_RAM_BATTERY
        );

        Ok(CartridgeHeader {
            cartridge_type,
            rom_size,
            ram_size,
            has_battery,
            has_rtc,
            header_checksum: checksum,
            supports_cgb: (rom[CGB_FLAG_ADDR] & CGB_FLAG_BIT) != 0,
        })
    }

    pub fn ram_size(&self) -> usize {
        self.ram_size
    }

    pub fn has_battery(&self) -> bool {
        self.has_battery
    }

    pub fn has_rtc(&self) -> bool {
        self.has_rtc
    }

    pub fn supports_cgb(&self) -> bool {
        self.supports_cgb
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

#[derive(Copy, Clone)]
enum RamRule {
    Absent,
    UpTo(u8),
    Mbc2,
    Mbc3,
    Mbc5Rumble,
}

impl RamRule {
    fn size(self, ram_code: u8) -> Result<usize, CartridgeError> {
        let unsupported = CartridgeError::UnsupportedRamSize(ram_code);
        match self {
            RamRule::Absent => Ok(0),
            RamRule::Mbc2 => (ram_code == RAM_CODE_NONE)
                .then_some(MBC2_RAM_SIZE)
                .ok_or(unsupported),
            RamRule::UpTo(max_code) if ram_code <= max_code => decode_ram_size(ram_code),
            RamRule::Mbc3 if ram_code <= RAM_CODE_32_KIB || ram_code == RAM_CODE_64_KIB => {
                decode_ram_size(ram_code)
            }
            RamRule::Mbc5Rumble if ram_code != RAM_CODE_128_KIB => decode_ram_size(ram_code),
            _ => Err(unsupported),
        }
    }
}

struct MapperLimits {
    max_rom_code: u8,
    ram: RamRule,
}

impl MapperLimits {
    fn for_type(cartridge_type: u8) -> Option<MapperLimits> {
        let (max_rom_code, ram) = match cartridge_type {
            TYPE_ROM_ONLY => (MAX_ROM_ONLY_ROM_SIZE_CODE, RamRule::Absent),
            TYPE_ROM_RAM | TYPE_ROM_RAM_BATTERY => {
                (MAX_ROM_ONLY_ROM_SIZE_CODE, RamRule::UpTo(RAM_CODE_8_KIB))
            }
            TYPE_MBC1 => (MAX_MBC1_ROM_SIZE_CODE, RamRule::Absent),
            TYPE_MBC1_RAM | TYPE_MBC1_RAM_BATTERY => {
                (MAX_MBC1_ROM_SIZE_CODE, RamRule::UpTo(RAM_CODE_32_KIB))
            }
            TYPE_MBC2 | TYPE_MBC2_BATTERY => (MAX_MBC2_ROM_SIZE_CODE, RamRule::Mbc2),
            TYPE_MBC3 | TYPE_MBC3_TIMER_BATTERY => (MAX_MBC3_ROM_SIZE_CODE, RamRule::Absent),
            TYPE_MBC3_RAM | TYPE_MBC3_RAM_BATTERY | TYPE_MBC3_TIMER_RAM_BATTERY => {
                (MAX_MBC3_ROM_SIZE_CODE, RamRule::Mbc3)
            }
            TYPE_MBC5 | TYPE_MBC5_RUMBLE => (MAX_MBC5_ROM_SIZE_CODE, RamRule::Absent),
            TYPE_MBC5_RAM | TYPE_MBC5_RAM_BATTERY => {
                (MAX_MBC5_ROM_SIZE_CODE, RamRule::UpTo(RAM_CODE_64_KIB))
            }
            TYPE_MBC5_RUMBLE_RAM | TYPE_MBC5_RUMBLE_RAM_BATTERY => {
                (MAX_MBC5_ROM_SIZE_CODE, RamRule::Mbc5Rumble)
            }
            _ => return None,
        };
        Some(MapperLimits { max_rom_code, ram })
    }
}

fn decode_ram_size(ram_code: u8) -> Result<usize, CartridgeError> {
    match ram_code {
        RAM_CODE_NONE => Ok(0),
        RAM_CODE_2_KIB => Ok(RAM_2_KIB),
        RAM_CODE_8_KIB => Ok(RAM_8_KIB),
        RAM_CODE_32_KIB => Ok(RAM_32_KIB),
        RAM_CODE_128_KIB => Ok(RAM_128_KIB),
        RAM_CODE_64_KIB => Ok(RAM_64_KIB),
        _ => Err(CartridgeError::UnsupportedRamSize(ram_code)),
    }
}
