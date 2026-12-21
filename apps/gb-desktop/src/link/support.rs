use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use gb_host::frame::FRAME_BYTE_LEN;
use gb_host::test_rom::{RAM_SIZE_NONE, TYPE_ROM_ONLY, build_rom};

use super::SessionLink;
use super::pump::Pump;
use crate::debugger::{DebugCommand, DebugSnapshot, SharedSnapshot};
use crate::session::{Command, Machine, SaveFiles, Session, UiLink, lock};
use crate::slots::{SharedNotice, SlotFiles};

const SAMPLE_RATE: u32 = 48_000;
const REFRESH_WAIT: Duration = Duration::from_secs(5);
const REFRESH_POLL: Duration = Duration::from_millis(2);

pub(super) struct Patch<'a> {
    pub(super) address: usize,
    pub(super) bytes: &'a [u8],
}

pub(super) struct Console {
    pub(super) commands: Sender<Command>,
    debug: SharedSnapshot,
    join: JoinHandle<()>,
}

impl Console {
    pub(super) fn start(patches: &[Patch], link: SessionLink) -> Console {
        let mut rom = build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE);
        for patch in patches {
            rom[patch.address..patch.address + patch.bytes.len()].copy_from_slice(patch.bytes);
        }
        let gb = Machine::new(rom, Vec::new(), SAMPLE_RATE).expect("machine");
        let debug = SharedSnapshot::default();
        let ui = UiLink::new(
            Arc::new(std::sync::Mutex::new(vec![0; FRAME_BYTE_LEN])),
            Arc::new(AtomicBool::new(false)),
            Arc::clone(&debug),
            SharedNotice::default(),
            None,
        );
        let files = SaveFiles {
            battery: None,
            slots: SlotFiles::new(Path::new("link-session.gb")),
        };
        let (commands, rx) = mpsc::channel();
        commands
            .send(Command::AttachLink(Pump::new(link)))
            .expect("attach");
        commands
            .send(Command::Debug(DebugCommand::Attach(BTreeSet::new())))
            .expect("debug");
        let join = thread::spawn(move || Session::new(gb, rx, ui, files, None).run());
        Console {
            commands,
            debug,
            join,
        }
    }

    pub(super) fn byte(&self, address: usize) -> Option<u8> {
        lock(&self.debug)
            .as_ref()
            .map(|snapshot| snapshot.memory[address])
    }

    pub(super) fn range(&self, address: usize, len: usize) -> Option<Vec<u8>> {
        lock(&self.debug)
            .as_ref()
            .map(|snapshot| snapshot.memory[address..address + len].to_vec())
    }

    pub(super) fn snapshot(&self) -> Option<Arc<DebugSnapshot>> {
        lock(&self.debug).clone()
    }

    pub(super) fn refreshed_snapshot(&self) -> Arc<DebugSnapshot> {
        let before = self.snapshot();
        self.commands
            .send(Command::Debug(DebugCommand::Attach(BTreeSet::new())))
            .expect("debug");
        let started = Instant::now();
        loop {
            let current = self.snapshot();
            let changed = match (&before, &current) {
                (Some(old), Some(new)) => !Arc::ptr_eq(old, new),
                (None, Some(_)) => true,
                _ => false,
            };
            if let Some(snapshot) = current.filter(|_| changed) {
                return snapshot;
            }
            assert!(started.elapsed() < REFRESH_WAIT, "no fresh snapshot");
            thread::sleep(REFRESH_POLL);
        }
    }

    pub(super) fn stop(self) {
        let _ = self.commands.send(Command::Stop);
        let _ = self.join.join();
    }
}
