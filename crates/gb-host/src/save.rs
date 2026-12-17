use std::array;

use gb_core::{RTC_REGISTER_COUNT, RtcState};

const U32_LEN: usize = size_of::<u32>();
const U64_LEN: usize = size_of::<u64>();
const RTC_TIMESTAMP_OFFSET: usize = 2 * RTC_REGISTER_COUNT * U32_LEN;
const RTC_FOOTER_LEN_48: usize = RTC_TIMESTAMP_OFFSET + U64_LEN;
const RTC_FOOTER_LEN_44: usize = RTC_TIMESTAMP_OFFSET + U32_LEN;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SavedRtc {
    pub state: RtcState,
    pub timestamp: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveData {
    pub ram: Vec<u8>,
    pub rtc: Option<SavedRtc>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SaveError {
    pub actual_len: usize,
    pub expected_len: usize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct RtcFooter {
    current: [u32; RTC_REGISTER_COUNT],
    latched: [u32; RTC_REGISTER_COUNT],
    timestamp: u64,
}

impl RtcFooter {
    fn from_state(state: RtcState, timestamp: u64) -> Self {
        Self {
            current: state.registers().map(u32::from),
            latched: state.latched.map(u32::from),
            timestamp,
        }
    }

    fn to_saved(self) -> SavedRtc {
        let truncate = |register: u32| register as u8;
        SavedRtc {
            state: RtcState::from_registers(self.current.map(truncate), self.latched.map(truncate)),
            timestamp: self.timestamp,
        }
    }
}

fn is_rtc_footer_len(len: usize) -> bool {
    len == RTC_FOOTER_LEN_48 || len == RTC_FOOTER_LEN_44
}

fn le_bytes<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    bytes
        .get(offset..offset + N)
        .and_then(|slice| slice.try_into().ok())
        .unwrap_or([0; N])
}

fn read_u32_le(bytes: &[u8], index: usize) -> u32 {
    u32::from_le_bytes(le_bytes(bytes, index * U32_LEN))
}

fn parse_rtc_footer(bytes: &[u8]) -> Option<RtcFooter> {
    let timestamp = match bytes.len() {
        RTC_FOOTER_LEN_48 => u64::from_le_bytes(le_bytes(bytes, RTC_TIMESTAMP_OFFSET)),
        RTC_FOOTER_LEN_44 => u64::from(u32::from_le_bytes(le_bytes(bytes, RTC_TIMESTAMP_OFFSET))),
        _ => return None,
    };
    Some(RtcFooter {
        current: array::from_fn(|index| read_u32_le(bytes, index)),
        latched: array::from_fn(|index| read_u32_le(bytes, RTC_REGISTER_COUNT + index)),
        timestamp,
    })
}

fn encode_rtc_footer(footer: &RtcFooter) -> [u8; RTC_FOOTER_LEN_48] {
    let mut out = [0u8; RTC_FOOTER_LEN_48];
    let registers = footer.current.iter().chain(&footer.latched);
    let (chunks, _) = out.as_chunks_mut::<U32_LEN>();
    for (chunk, register) in chunks.iter_mut().zip(registers) {
        *chunk = register.to_le_bytes();
    }
    out[RTC_TIMESTAMP_OFFSET..].copy_from_slice(&footer.timestamp.to_le_bytes());
    out
}

pub fn encode(ram: &[u8], rtc: Option<RtcState>, timestamp: u64) -> Vec<u8> {
    let Some(state) = rtc else {
        return ram.to_vec();
    };
    let footer = encode_rtc_footer(&RtcFooter::from_state(state, timestamp));
    let mut out = Vec::with_capacity(ram.len() + RTC_FOOTER_LEN_48);
    out.extend_from_slice(ram);
    out.extend_from_slice(&footer);
    out
}

pub fn decode(mut bytes: Vec<u8>, ram_len: usize, has_rtc: bool) -> Result<SaveData, SaveError> {
    if bytes.len() == ram_len {
        return Ok(SaveData {
            ram: bytes,
            rtc: None,
        });
    }
    if has_rtc
        && bytes
            .len()
            .checked_sub(ram_len)
            .is_some_and(is_rtc_footer_len)
    {
        let footer = bytes.split_off(ram_len);
        let rtc = parse_rtc_footer(&footer).map(RtcFooter::to_saved);
        return Ok(SaveData { ram: bytes, rtc });
    }
    Err(SaveError {
        actual_len: bytes.len(),
        expected_len: ram_len,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMESTAMP: u64 = 1_700_000_000;
    const STATE: RtcState = RtcState {
        seconds: 42,
        minutes: 15,
        hours: 9,
        days: 0x134,
        halted: true,
        day_carry: true,
        latched: [0; RTC_REGISTER_COUNT],
        sub_second: 0,
    };

    #[test]
    fn parse_44_byte_rtc_footer() {
        let encoded = encode_rtc_footer(&RtcFooter::from_state(STATE, TIMESTAMP));

        let footer = parse_rtc_footer(&encoded[..RTC_FOOTER_LEN_44]).expect("parse 44-byte footer");
        assert_eq!(
            footer.to_saved(),
            SavedRtc {
                state: STATE,
                timestamp: TIMESTAMP,
            }
        );
    }

    #[test]
    fn encode_then_decode_rtc_roundtrip() {
        let ram = vec![0xAA, 0xBB, 0xCC, 0xDD];
        let encoded = encode(&ram, Some(STATE), TIMESTAMP);
        assert_eq!(encoded.len(), ram.len() + RTC_FOOTER_LEN_48);

        let decoded = decode(encoded, ram.len(), true).expect("decode rtc save");
        assert_eq!(decoded.ram, ram);
        assert_eq!(
            decoded.rtc,
            Some(SavedRtc {
                state: STATE,
                timestamp: TIMESTAMP,
            })
        );
    }
}
