use core::ops::{Deref, DerefMut};

use postcard::ser_flavors::Size;

use super::GameBoy;
use crate::state::header::{CRC_BYTES, HEADER_BYTES, Header, RomId, memory_layout};
use crate::state::parts::{Parts, PartsRef};
use crate::state::{StateError, checksum};

struct Decoded<'a> {
    parts: Parts,
    bulk: &'a [u8],
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> GameBoy<R, S> {
    pub fn save_state(&self, out: &mut [u8]) -> Result<usize, StateError> {
        let parts = self.parts();
        let payload_len = postcard::serialize_with_flavor(&parts, Size::default())
            .map_err(|_| StateError::Damaged)?;
        let total = HEADER_BYTES + payload_len + self.bus.bulk_len() + CRC_BYTES;
        let provided = out.len();
        let area = out.get_mut(..total).ok_or(StateError::BufferTooSmall {
            required: total,
            provided,
        })?;
        self.write_state(area, &parts, payload_len)?;
        Ok(total)
    }

    pub fn check_state(&self, data: &[u8]) -> Result<(), StateError> {
        self.decode_state(data).map(|_| ())
    }

    pub fn load_state(&mut self, data: &[u8]) -> Result<(), StateError> {
        let Decoded { parts, bulk } = self.decode_state(data)?;
        self.cpu = parts.cpu;
        self.frame_cycles = parts.frame_cycles;
        self.bus.restore_parts(parts.bus);
        self.bus.restore_bulk(bulk);
        Ok(())
    }

    fn decode_state<'a>(&self, data: &'a [u8]) -> Result<Decoded<'a>, StateError> {
        let header = Header::decode(data)?;
        self.check_header(&header)?;
        let (body, stored_crc) = split_checksum(data).ok_or(StateError::Damaged)?;
        if checksum(body) != stored_crc {
            return Err(StateError::Damaged);
        }
        let payload_len = usize::try_from(header.payload_len).map_err(|_| StateError::Damaged)?;
        let (payload, bulk) = body
            .get(HEADER_BYTES..)
            .and_then(|rest| rest.split_at_checked(payload_len))
            .ok_or(StateError::Damaged)?;
        let parts = parse_parts(payload)?;
        if bulk.len() != self.bus.bulk_len() || !self.is_valid_parts(&parts) {
            return Err(StateError::Damaged);
        }
        Ok(Decoded { parts, bulk })
    }

    fn parts(&self) -> PartsRef<'_> {
        PartsRef {
            cpu: &self.cpu,
            frame_cycles: &self.frame_cycles,
            bus: self.bus.parts(),
        }
    }

    fn is_valid_parts(&self, parts: &Parts) -> bool {
        parts.cpu.is_valid() && self.bus.is_valid_parts(&parts.bus, &parts.cpu)
    }

    fn header(&self, payload_len: usize) -> Result<Header, StateError> {
        Ok(Header {
            color_mode: self.bus.color_mode(),
            layout: memory_layout(),
            rom: RomId::of(self.bus.rom()),
            ram_len: self.ram_len_field()?,
            payload_len: u32::try_from(payload_len).map_err(|_| StateError::Damaged)?,
        })
    }

    fn ram_len_field(&self) -> Result<u32, StateError> {
        u32::try_from(self.bus.ram_len()).map_err(|_| StateError::Damaged)
    }

    fn check_header(&self, header: &Header) -> Result<(), StateError> {
        if header.color_mode != self.bus.color_mode() {
            return Err(StateError::OtherModel);
        }
        if header.layout != memory_layout() {
            return Err(StateError::OtherBuild);
        }
        if header.ram_len != self.ram_len_field()? {
            return Err(StateError::WrongRamSize {
                expected: self.bus.ram_len(),
                found: usize::try_from(header.ram_len).unwrap_or(usize::MAX),
            });
        }
        if header.rom != RomId::of(self.bus.rom()) {
            return Err(StateError::OtherGame);
        }
        Ok(())
    }

    fn write_state(
        &self,
        area: &mut [u8],
        parts: &PartsRef<'_>,
        payload_len: usize,
    ) -> Result<(), StateError> {
        let (body, tail) = area
            .split_last_chunk_mut::<CRC_BYTES>()
            .ok_or(StateError::Damaged)?;
        let (head, rest) = body
            .split_first_chunk_mut::<HEADER_BYTES>()
            .ok_or(StateError::Damaged)?;
        let (payload, mut bulk) = rest
            .split_at_mut_checked(payload_len)
            .ok_or(StateError::Damaged)?;
        *head = self.header(payload_len)?.encode();
        postcard::to_slice(parts, payload).map_err(|_| StateError::Damaged)?;
        for section in self.bus.bulk_sections() {
            let target = bulk
                .split_off_mut(..section.len())
                .ok_or(StateError::Damaged)?;
            target.copy_from_slice(section);
        }
        *tail = checksum(body).to_le_bytes();
        Ok(())
    }
}

fn parse_parts(payload: &[u8]) -> Result<Parts, StateError> {
    match postcard::take_from_bytes::<Parts>(payload) {
        Ok((parts, [])) => Ok(parts),
        _ => Err(StateError::Damaged),
    }
}

fn split_checksum(data: &[u8]) -> Option<(&[u8], u32)> {
    let (body, tail) = data.split_last_chunk::<CRC_BYTES>()?;
    Some((body, u32::from_le_bytes(*tail)))
}
