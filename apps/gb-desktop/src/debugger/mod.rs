mod breakpoints;
mod code_view;
pub(crate) mod control;
pub(crate) mod disassembly;
mod graphics;
mod hex;
mod memory_view;
mod registers;
pub(crate) mod video;
mod window;

#[cfg(test)]
mod session_tests;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use gb_core::CpuSnapshot;

use crate::session::Machine;

pub(crate) use video::VideoSnapshot;
pub(crate) use window::DebuggerWindow;

pub(crate) const MEMORY_SIZE: usize = 0x1_0000;

pub(crate) struct DebugSnapshot {
    pub(crate) cpu: CpuSnapshot,
    pub(crate) memory: Vec<u8>,
    pub(crate) video: VideoSnapshot,
}

impl DebugSnapshot {
    pub(crate) fn capture(gb: &Machine) -> Self {
        let memory = (0..=u16::MAX).map(|addr| gb.peek(addr)).collect();
        Self {
            cpu: gb.cpu_state(),
            memory,
            video: VideoSnapshot::capture(gb),
        }
    }
}

pub(crate) type SharedSnapshot = Arc<Mutex<Option<Arc<DebugSnapshot>>>>;

pub(crate) enum DebugCommand {
    Attach(BTreeSet<u16>),
    Detach,
    Step,
    StepOver,
    RunFrame,
}
