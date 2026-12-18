use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gb_host::slot::{HEADER_LEN, SLOT_COUNT, Slot, SlotError, saved_at};

use crate::battery;

const SLOT_EXTENSION_PREFIX: &str = "ss";

pub(crate) type SharedNotice = Arc<Mutex<Option<Notice>>>;

pub(crate) struct Notice {
    pub(crate) text: String,
    pub(crate) failed: bool,
}

impl Notice {
    pub(crate) fn done(text: String) -> Self {
        Self {
            text,
            failed: false,
        }
    }

    pub(crate) fn failure(text: String) -> Self {
        Self { text, failed: true }
    }
}

pub(crate) enum SlotFailure {
    Empty,
    Read(io::Error),
    Write(io::Error),
    Backup(io::Error),
    Format(SlotError),
}

impl fmt::Display for SlotFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlotFailure::Empty => write!(f, "the slot is empty"),
            SlotFailure::Read(err) => write!(f, "the slot file cannot be read: {err}"),
            SlotFailure::Write(err) => write!(f, "the slot file cannot be written: {err}"),
            SlotFailure::Backup(err) => {
                write!(f, "the battery save cannot be backed up: {err}")
            }
            SlotFailure::Format(err) => err.fmt(f),
        }
    }
}

impl From<SlotError> for SlotFailure {
    fn from(err: SlotError) -> Self {
        SlotFailure::Format(err)
    }
}

#[derive(Clone)]
pub(crate) struct SlotFiles {
    rom_path: PathBuf,
}

impl SlotFiles {
    pub(crate) fn new(rom_path: &Path) -> Self {
        Self {
            rom_path: rom_path.to_path_buf(),
        }
    }

    pub(crate) fn path(&self, slot: Slot) -> PathBuf {
        let extension = format!("{SLOT_EXTENSION_PREFIX}{}", slot.number());
        battery::sibling_path(&self.rom_path, &extension)
    }

    pub(crate) fn read(&self, slot: Slot) -> Result<Vec<u8>, SlotFailure> {
        std::fs::read(self.path(slot)).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => SlotFailure::Empty,
            _ => SlotFailure::Read(err),
        })
    }

    pub(crate) fn write(&self, slot: Slot, bytes: &[u8]) -> Result<(), SlotFailure> {
        battery::store(&self.path(slot), bytes).map_err(SlotFailure::Write)
    }

    pub(crate) fn saved_times(&self) -> [Option<u64>; SLOT_COUNT] {
        Slot::ALL.map(|slot| self.saved_at(slot))
    }

    fn saved_at(&self, slot: Slot) -> Option<u64> {
        let mut header = [0; HEADER_LEN];
        File::open(self.path(slot))
            .and_then(|mut file| file.read_exact(&mut header))
            .ok()?;
        saved_at(&header)
    }
}
