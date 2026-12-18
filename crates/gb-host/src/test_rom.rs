pub const ROM_LEN: usize = 0x8000;
pub const RAM_LEN: usize = 0x2000;
pub const TYPE_ROM_ONLY: u8 = 0x00;
pub const TYPE_MBC3_TIMER_RAM_BATTERY: u8 = 0x10;
pub const RAM_SIZE_NONE: u8 = 0x00;
pub const RAM_SIZE_8K: u8 = 0x02;
pub const CGB_FLAG_NONE: u8 = 0x00;
pub const CGB_FLAG_ONLY: u8 = 0xC0;

const HEADER_CGB_FLAG_OFFSET: usize = 0x0143;
const HEADER_TYPE_OFFSET: usize = 0x0147;
const HEADER_ROM_SIZE_OFFSET: usize = 0x0148;
const HEADER_RAM_SIZE_OFFSET: usize = 0x0149;
const HEADER_CHECKSUM_START: usize = 0x0134;
const HEADER_CHECKSUM_END: usize = 0x014C;
const HEADER_CHECKSUM_OFFSET: usize = 0x014D;
const ROM_SIZE_32K: u8 = 0x00;

pub fn build_rom(cart_type: u8, ram_size: u8) -> Vec<u8> {
    build_rom_with_cgb_flag(cart_type, ram_size, CGB_FLAG_NONE)
}

pub fn build_rom_with_cgb_flag(cart_type: u8, ram_size: u8, cgb_flag: u8) -> Vec<u8> {
    let mut rom = vec![0u8; ROM_LEN];
    rom[HEADER_CGB_FLAG_OFFSET] = cgb_flag;
    rom[HEADER_TYPE_OFFSET] = cart_type;
    rom[HEADER_ROM_SIZE_OFFSET] = ROM_SIZE_32K;
    rom[HEADER_RAM_SIZE_OFFSET] = ram_size;
    let mut checksum: u8 = 0;
    for &byte in &rom[HEADER_CHECKSUM_START..=HEADER_CHECKSUM_END] {
        checksum = checksum.wrapping_sub(byte).wrapping_sub(1);
    }
    rom[HEADER_CHECKSUM_OFFSET] = checksum;
    rom
}
