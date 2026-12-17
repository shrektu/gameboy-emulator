use std::collections::BTreeSet;
use std::sync::Arc;

use gb_core::audio::NullAudio;

use super::{Session, lock};
use crate::debugger::control::{DebugControl, Goal};
use crate::debugger::disassembly::decode_with;
use crate::debugger::{DebugCommand, DebugSnapshot};

impl Session {
    pub(super) fn apply_debug(&mut self, command: DebugCommand) {
        match command {
            DebugCommand::Attach(breakpoints) => self.attach_debugger(breakpoints),
            DebugCommand::Detach => self.detach_debugger(),
            DebugCommand::Step => self.run_slice(Goal::Step),
            DebugCommand::StepOver => self.step_over(),
            DebugCommand::RunFrame => self.run_slice(Goal::Free),
        }
    }

    pub(super) fn clear_debug_goal(&mut self) {
        if let Some(control) = self.debug.as_mut() {
            control.clear_goal();
        }
    }

    pub(super) fn publish_debug(&self) {
        if self.debug.is_some() {
            let snapshot = Arc::new(DebugSnapshot::capture(&self.gb));
            *lock(&self.ui.debug) = Some(snapshot);
            self.request_repaint();
        }
    }

    fn attach_debugger(&mut self, breakpoints: BTreeSet<u16>) {
        match self.debug.as_mut() {
            Some(control) => control.set_breakpoints(breakpoints),
            None => self.debug = Some(DebugControl::new(breakpoints, self.gb.cpu_state())),
        }
        self.publish_debug();
    }

    fn detach_debugger(&mut self) {
        self.debug = None;
        *lock(&self.ui.debug) = None;
        self.request_repaint();
    }

    fn run_slice(&mut self, goal: Goal) {
        if !self.pause.is_paused() {
            return;
        }
        let Self {
            gb, sink, debug, ..
        } = self;
        let Some(control) = debug.as_mut() else {
            return;
        };
        control.start(goal, gb.cpu_state());
        sink.render_until(gb, &mut NullAudio, |cpu| control.after_step(cpu));
        control.clear_goal();
        self.publish_frame();
        self.publish_debug();
    }

    fn step_over(&mut self) {
        if !self.pause.is_paused() {
            return;
        }
        let cpu = self.gb.cpu_state();
        let instruction = decode_with(|addr| self.gb.peek(addr), cpu.pc);
        let Some(goal) = Goal::over_call(cpu, &instruction) else {
            self.run_slice(Goal::Step);
            return;
        };
        if let Some(control) = self.debug.as_mut() {
            control.start(goal, cpu);
            self.set_paused(false);
        }
    }
}
