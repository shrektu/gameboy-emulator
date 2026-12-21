use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use gb_core::RtcState;
use gb_host::backup::{BACKUP_COUNT, same_ram};
use gb_host::save::{SavedRtc, decode, encode};

const SAVE_EXTENSION: &str = "sav";
const BACKUP_EXTENSION: &str = "bak";
const BEFORE_LOAD_EXTENSION: &str = "before-load";
const INCOMING_SUFFIX: &str = ".new";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct LoadedSave {
    pub data: Vec<u8>,
    pub rtc: Option<SavedRtc>,
    pub can_save: bool,
    pub warning: Option<String>,
    pub resolved_path: PathBuf,
}

impl LoadedSave {
    fn usable(data: Vec<u8>, rtc: Option<SavedRtc>, resolved_path: PathBuf) -> LoadedSave {
        LoadedSave {
            data,
            rtc,
            can_save: true,
            warning: None,
            resolved_path,
        }
    }
}

pub fn unix_timestamp_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

pub fn save_path(rom_path: &Path) -> PathBuf {
    sibling_path(rom_path, SAVE_EXTENSION)
}

fn backup_path(save_path: &Path) -> PathBuf {
    with_suffix(save_path, &format!(".{BACKUP_EXTENSION}"))
}

pub fn before_load_path(save_path: &Path, rank: usize) -> PathBuf {
    let base = with_suffix(save_path, &format!(".{BEFORE_LOAD_EXTENSION}"));
    if rank <= 1 {
        base
    } else {
        with_suffix(&base, &format!(".{rank}"))
    }
}

pub fn rotate_backup(save_path: &Path, encoded: &[u8], ram: &[u8]) -> io::Result<()> {
    let newest = before_load_path(save_path, 1);
    if fs::read(&newest).is_ok_and(|saved| same_ram(&saved, ram)) {
        return Ok(());
    }
    let incoming = with_suffix(&newest, INCOMING_SUFFIX);
    let _ = fs::remove_file(&incoming);
    store(&incoming, encoded)?;
    let first_free = (1..=BACKUP_COUNT).find(|&rank| !before_load_path(save_path, rank).exists());
    for rank in (1..first_free.unwrap_or(BACKUP_COUNT)).rev() {
        let moved = fs::rename(
            before_load_path(save_path, rank),
            before_load_path(save_path, rank + 1),
        );
        if let Err(err) = moved
            && err.kind() != io::ErrorKind::NotFound
        {
            return Err(err);
        }
    }
    fs::rename(&incoming, &newest)
}

pub fn sibling_path(rom_path: &Path, extension: &str) -> PathBuf {
    let has_extension = rom_path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension));
    if has_extension {
        with_suffix(rom_path, &format!(".{extension}"))
    } else {
        rom_path.with_extension(extension)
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

    let mut bak_path = backup_path(path);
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
        Ok(data) => match decode(data, expected_len, has_rtc) {
            Ok(save) => return LoadedSave::usable(save.ram, save.rtc, resolved_path),
            Err(err) => {
                eprintln!(
                    "battery save {} has wrong size ({} bytes, expected {}); using zeros",
                    resolved_path.display(),
                    err.actual_len,
                    err.expected_len
                );
                backup_corrupt_save(&resolved_path)
            }
        },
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
    store(path, &encode(ram, rtc, timestamp))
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
    fn backups_rotate_to_three_newest_first_and_skip_a_repeat() {
        let dir = unique_temp_dir("battery_rotate");
        let sav = dir.join("game.sav");
        let read = |rank| fs::read(before_load_path(&sav, rank)).ok();

        for ram in [[1u8], [2], [3], [3], [4]] {
            rotate_backup(&sav, &ram, &ram).expect("rotate backup");
        }
        assert_eq!(read(1), Some(vec![4]));
        assert_eq!(read(2), Some(vec![3]));
        assert_eq!(read(3), Some(vec![2]));
        assert_eq!(read(4), None);

        fs::remove_file(before_load_path(&sav, 2)).expect("free the second place");
        rotate_backup(&sav, &[5], &[5]).expect("rotate into a free place");
        assert_eq!(read(1), Some(vec![5]));
        assert_eq!(read(2), Some(vec![4]));
        assert_eq!(read(3), Some(vec![2]));
        assert!(!with_suffix(&before_load_path(&sav, 1), INCOMING_SUFFIX).exists());

        let _ = fs::remove_dir_all(&dir);
    }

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
}
