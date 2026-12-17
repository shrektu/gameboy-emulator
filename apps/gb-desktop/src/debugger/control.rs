use std::collections::BTreeSet;

use gb_core::{CpuMode, CpuSnapshot};

use super::disassembly::Instruction;

pub(crate) enum Goal {
    Free,
    Step,
    Over { pc: u16, sp: u16 },
}

impl Goal {
    pub(crate) fn over_call(cpu: CpuSnapshot, instruction: &Instruction) -> Option<Self> {
        let is_running_call = instruction.is_call && cpu.mode == CpuMode::Running;
        is_running_call.then(|| Goal::Over {
            pc: instruction.next_addr(),
            sp: cpu.sp,
        })
    }
}

pub(crate) struct DebugControl {
    breakpoints: BTreeSet<u16>,
    previous: CpuSnapshot,
    goal: Goal,
}

fn is_idle(previous: CpuSnapshot, now: CpuSnapshot) -> bool {
    now.mode != CpuMode::Running && now == previous
}

impl DebugControl {
    pub(crate) fn new(breakpoints: BTreeSet<u16>, cpu: CpuSnapshot) -> Self {
        Self {
            breakpoints,
            previous: cpu,
            goal: Goal::Free,
        }
    }

    pub(crate) fn set_breakpoints(&mut self, breakpoints: BTreeSet<u16>) {
        self.breakpoints = breakpoints;
    }

    pub(crate) fn sync(&mut self, cpu: CpuSnapshot) {
        self.previous = cpu;
    }

    pub(crate) fn start(&mut self, goal: Goal, cpu: CpuSnapshot) {
        self.goal = goal;
        self.sync(cpu);
    }

    pub(crate) fn clear_goal(&mut self) {
        self.goal = Goal::Free;
    }

    pub(crate) fn after_step(&mut self, now: CpuSnapshot) -> bool {
        let idle = is_idle(self.previous, now);
        self.previous = now;
        if idle {
            return false;
        }
        if self.breakpoints.contains(&now.pc) {
            return true;
        }
        match self.goal {
            Goal::Free => false,
            Goal::Step => true,
            Goal::Over { pc, sp } => now.pc == pc && now.sp >= sp,
        }
    }
}
