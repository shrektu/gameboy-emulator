use std::array;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use gb_core::{RTC_REGISTER_COUNT, RtcState};

const SAVE_EXTENSION: &str = "sav";
const BACKUP_EXTENSION: &str = "bak";
const U32_LEN: usize = size_of::<u32>();
const U64_LEN: usize = size_of::<u64>();
const RTC_TIMESTAMP_OFFSET: usize = 2 * RTC_REGISTER_COUNT * U32_LEN;
const RTC_FOOTER_LEN_48: usize = RTC_TIMESTAMP_OFFSET + U64_LEN;
const RTC_FOOTER_LEN_44: usize = RTC_TIMESTAMP_OFFSET + U32_LEN;
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LoadedRtc {
    pub state: RtcState,
    pub timestamp: u64,
}

pub struct LoadedSave {
    pub data: Vec<u8>,
    pub rtc: Option<LoadedRtc>,
    pub can_save: bool,
    pub warning: Option<String>,
    pub resolved_path: PathBuf,
}

impl LoadedSave {
    fn usable(data: Vec<u8>, rtc: Option<LoadedRtc>, resolved_path: PathBuf) -> LoadedSave {
        LoadedSave {
            data,
            rtc,
            can_save: true,
            warning: None,
            resolved_path,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct RtcFooter {
    current: [u32; RTC_REGISTER_COUNT],
    latched: [u32; RTC_REGISTER_COUNT],
    timestamp: u64,
}

impl RtcFooter {
    fn from_state(state: RtcState, timestamp: u64) -> RtcFooter {
        RtcFooter {
            current: state.registers().map(u32::from),
            latched: state.latched.map(u32::from),
            timestamp,
        }
    }

    fn to_loaded(self) -> LoadedRtc {
        let truncate = |register: u32| register as u8;
        LoadedRtc {
            state: RtcState::from_registers(self.current.map(truncate), self.latched.map(truncate)),
            timestamp: self.timestamp,
        }
    }
}

pub fn unix_timestamp_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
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

pub fn save_path(rom_path: &Path) -> PathBuf {
    let is_sav = rom_path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(SAVE_EXTENSION));
    if is_sav {
        with_suffix(rom_path, &format!(".{SAVE_EXTENSION}"))
    } else {
        rom_path.with_extension(SAVE_EXTENSION)
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn backup_corrupt_save(path: &Path) -> Option<String> {
    let is_regular = fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file());
    if !is_regular {
        let msg = format!(
            "{} is not a regular file; disabling battery saves",
            path.display()
        );
        eprintln!("{msg}");
        return Some(msg);
    }

    let mut bak_path = with_suffix(path, &format!(".{BACKUP_EXTENSION}"));
    let mut suffix: u32 = 1;
    while bak_path.exists() {
        bak_path = with_suffix(path, &format!(".{BACKUP_EXTENSION}.{suffix}"));
        suffix += 1;
    }
    match fs::rename(path, &bak_path) {
        Ok(()) => {
            eprintln!(
                "moved unusable battery save {} to {}",
                path.display(),
                bak_path.display()
            );
            None
        }
        Err(err) => {
            let msg = format!(
                "failed to move unusable battery save {} to {}: {err}; disabling battery saves",
                path.display(),
                bak_path.display()
            );
            eprintln!("{msg}");
            Some(msg)
        }
    }
}

fn resolve_save_path(path: &Path) -> PathBuf {
    let is_symlink = fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());
    if is_symlink {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    }
}

pub fn load(path: &Path, expected_len: usize, has_rtc: bool) -> LoadedSave {
    let resolved_path = resolve_save_path(path);
    if expected_len == 0 && !has_rtc {
        return LoadedSave {
            data: Vec::new(),
            rtc: None,
            can_save: false,
            warning: None,
            resolved_path,
        };
    }
    let warning = match fs::read(&resolved_path) {
        Ok(data) if data.len() == expected_len => {
            return LoadedSave::usable(data, None, resolved_path);
        }
        Ok(mut data)
            if has_rtc
                && data
                    .len()
                    .checked_sub(expected_len)
                    .is_some_and(is_rtc_footer_len) =>
        {
            let footer = data.split_off(expected_len);
            let rtc = parse_rtc_footer(&footer).map(RtcFooter::to_loaded);
            return LoadedSave::usable(data, rtc, resolved_path);
        }
        Ok(data) => {
            eprintln!(
                "battery save {} has wrong size ({} bytes, expected {}); using zeros",
                resolved_path.display(),
                data.len(),
                expected_len
            );
            backup_corrupt_save(&resolved_path)
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => {
            eprintln!(
                "failed to read battery save {}: {err}",
                resolved_path.display()
            );
            if resolved_path.exists() {
                backup_corrupt_save(&resolved_path)
            } else {
                None
            }
        }
    };
    LoadedSave {
        data: vec![0; expected_len],
        rtc: None,
        can_save: warning.is_none(),
        warning,
        resolved_path,
    }
}

pub fn store_with_rtc(
    path: &Path,
    ram: &[u8],
    rtc: Option<RtcState>,
    timestamp: u64,
) -> io::Result<()> {
    let Some(state) = rtc else {
        return store(path, ram);
    };
    let footer = encode_rtc_footer(&RtcFooter::from_state(state, timestamp));
    let mut buf = Vec::with_capacity(ram.len() + RTC_FOOTER_LEN_48);
    buf.extend_from_slice(ram);
    buf.extend_from_slice(&footer);
    store(path, &buf)
}

pub fn store(path: &Path, data: &[u8]) -> io::Result<()> {
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = with_suffix(path, &format!(".tmp.{}.{seq}", std::process::id()));
    let written = {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(data)
    };
    let result = written.and_then(|()| fs::rename(&tmp_path, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::unique_temp_dir;

    #[test]
    fn store_then_load_roundtrip_and_wrong_size_returns_zeros() {
        assert_eq!(
            save_path(Path::new("game.sav")),
            PathBuf::from("game.sav.sav")
        );
        assert_eq!(
            save_path(Path::new("game.SAV")),
            PathBuf::from("game.SAV.sav")
        );

        const WRONG_LEN: usize = 8;
        let dir = unique_temp_dir("battery_test");
        let sav = dir.join("game.sav");
        let expected = vec![0x12, 0x34, 0x56, 0x78];

        store(&sav, &expected).expect("store battery");
        let loaded = load(&sav, expected.len(), false);
        assert!(loaded.can_save);
        assert_eq!(loaded.data, expected);

        let wrong = load(&sav, WRONG_LEN, false);
        assert!(wrong.can_save);
        assert_eq!(wrong.data, vec![0; WRONG_LEN]);
        let bak = dir.join("game.sav.bak");
        assert_eq!(fs::read(&bak).expect("read backup"), expected);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_44_byte_rtc_footer() {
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
        let encoded = encode_rtc_footer(&RtcFooter::from_state(STATE, TIMESTAMP));

        let footer = parse_rtc_footer(&encoded[..RTC_FOOTER_LEN_44]).expect("parse 44-byte footer");
        assert_eq!(
            footer.to_loaded(),
            LoadedRtc {
                state: STATE,
                timestamp: TIMESTAMP
            }
        );
    }
}
