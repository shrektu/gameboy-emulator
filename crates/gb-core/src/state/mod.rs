pub(crate) mod bits;
mod error;
pub(crate) mod header;
pub(crate) mod parts;

use crate::bus::FIXED_BULK_BYTES;
use crate::cartridge::MAX_RAM_SIZE;
use crc::{CRC_32_ISO_HDLC, Crc};
pub use error::StateError;
use header::{CRC_BYTES, HEADER_BYTES};

const MAX_PAYLOAD_BYTES: usize = 1536;

pub const MAX_STATE_BYTES: usize =
    HEADER_BYTES + MAX_PAYLOAD_BYTES + FIXED_BULK_BYTES + MAX_RAM_SIZE + CRC_BYTES;

const CRC32: Crc<u32> = Crc::<u32>::new(&CRC_32_ISO_HDLC);

pub(crate) fn checksum(bytes: &[u8]) -> u32 {
    CRC32.checksum(bytes)
}
