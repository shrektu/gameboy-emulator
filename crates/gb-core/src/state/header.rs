use super::StateError;
use crate::model::{ColorMode, VRAM_BANKS, WRAM_BANKS};

pub(crate) const HEADER_BYTES: usize = 24;
pub(crate) const CRC_BYTES: usize = 4;

const FORMAT_VERSION: u16 = 1;
const MAGIC: [u8; 4] = *b"GBST";
const VERSION_AT: usize = 4;
const MODE_AT: usize = 6;
const LAYOUT_AT: usize = 7;
const ROM_CRC_AT: usize = 8;
const ROM_LEN_AT: usize = 12;
const RAM_LEN_AT: usize = 16;
const PAYLOAD_LEN_AT: usize = 20;
const MODE_MONOCHROME: u8 = 0;
const MODE_COMPATIBILITY: u8 = 1;
const MODE_COLOR: u8 = 2;
const LAYOUT_BANK_SHIFT: u32 = 4;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct RomId {
    pub(crate) crc: u32,
    pub(crate) len: u32,
}

impl RomId {
    pub(crate) fn of(rom: &[u8]) -> RomId {
        RomId {
            crc: super::checksum(rom),
            len: u32::try_from(rom.len()).unwrap_or(u32::MAX),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) color_mode: ColorMode,
    pub(crate) layout: u8,
    pub(crate) rom: RomId,
    pub(crate) ram_len: u32,
    pub(crate) payload_len: u32,
}

pub(crate) fn memory_layout() -> u8 {
    let packed = (WRAM_BANKS << LAYOUT_BANK_SHIFT) | VRAM_BANKS;
    u8::try_from(packed).unwrap_or(u8::MAX)
}

impl Header {
    pub(crate) fn encode(&self) -> [u8; HEADER_BYTES] {
        let mut bytes = [0u8; HEADER_BYTES];
        bytes[..MAGIC.len()].copy_from_slice(&MAGIC);
        bytes[VERSION_AT..MODE_AT].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
        bytes[MODE_AT] = mode_code(self.color_mode);
        bytes[LAYOUT_AT] = self.layout;
        bytes[ROM_CRC_AT..ROM_LEN_AT].copy_from_slice(&self.rom.crc.to_le_bytes());
        bytes[ROM_LEN_AT..RAM_LEN_AT].copy_from_slice(&self.rom.len.to_le_bytes());
        bytes[RAM_LEN_AT..PAYLOAD_LEN_AT].copy_from_slice(&self.ram_len.to_le_bytes());
        bytes[PAYLOAD_LEN_AT..].copy_from_slice(&self.payload_len.to_le_bytes());
        bytes
    }

    pub(crate) fn decode(data: &[u8]) -> Result<Header, StateError> {
        if data.get(..MAGIC.len()) != Some(&MAGIC[..]) {
            return Err(StateError::NotASaveState);
        }
        let version = le_u16(data, VERSION_AT).ok_or(StateError::NotASaveState)?;
        if version != FORMAT_VERSION {
            return Err(StateError::UnsupportedVersion(version));
        }
        Header::decode_fields(data).ok_or(StateError::Damaged)
    }

    fn decode_fields(data: &[u8]) -> Option<Header> {
        Some(Header {
            color_mode: mode_from_code(*data.get(MODE_AT)?)?,
            layout: *data.get(LAYOUT_AT)?,
            rom: RomId {
                crc: le_u32(data, ROM_CRC_AT)?,
                len: le_u32(data, ROM_LEN_AT)?,
            },
            ram_len: le_u32(data, RAM_LEN_AT)?,
            payload_len: le_u32(data, PAYLOAD_LEN_AT)?,
        })
    }
}

fn mode_code(mode: ColorMode) -> u8 {
    match mode {
        ColorMode::Monochrome => MODE_MONOCHROME,
        ColorMode::Compatibility => MODE_COMPATIBILITY,
        ColorMode::Color => MODE_COLOR,
    }
}

fn mode_from_code(code: u8) -> Option<ColorMode> {
    match code {
        MODE_MONOCHROME => Some(ColorMode::Monochrome),
        MODE_COMPATIBILITY => Some(ColorMode::Compatibility),
        MODE_COLOR => Some(ColorMode::Color),
        _ => None,
    }
}

fn le_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*data.get(at..)?.first_chunk()?))
}

fn le_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*data.get(at..)?.first_chunk()?))
}
