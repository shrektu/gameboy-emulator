use std::collections::BTreeSet;
use std::sync::Arc;

use eframe::egui::{self, Key, Modifiers};
use gb_core::CpuMode;

use super::code_view::CodeView;
use super::graphics::GraphicsView;
use super::memory_view::MemoryView;
use super::{DebugCommand, DebugSnapshot, breakpoints, registers};
use crate::emulator::EmulatorHandle;

const WINDOW_TITLE: &str = "Debugger";
const VIEWPORT_KEY: &str = "gb-debugger";
const WINDOW_SIZE: [f32; 2] = [900.0, 720.0];
const MIN_WINDOW_SIZE: [f32; 2] = [700.0, 400.0];
const SIDE_PANEL_WIDTH: f32 = 190.0;
const MEMORY_PANEL_HEIGHT: f32 = 240.0;
const WAITING_TEXT: &str = "Waiting for the emulator...";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Code,
    Graphics,
}

const TABS: [(Tab, &str); 2] = [(Tab::Code, "Code"), (Tab::Graphics, "Graphics")];

#[derive(Clone, Copy)]
enum Action {
    TogglePause,
    Step,
    StepOver,
    RunFrame,
}

const SHORTCUTS: [(Key, Action); 3] = [
    (Key::F5, Action::TogglePause),
    (Key::F11, Action::Step),
    (Key::F10, Action::StepOver),
];

pub(crate) struct DebuggerWindow {
    breakpoints: BTreeSet<u16>,
    sent: Option<BTreeSet<u16>>,
    code: CodeView,
    memory: MemoryView,
    graphics: GraphicsView,
    tab: Tab,
}

fn shortcut_action(ctx: &egui::Context) -> Option<Action> {
    ctx.input_mut(|input| {
        SHORTCUTS
            .iter()
            .find(|(key, _)| input.consume_key(Modifiers::NONE, *key))
            .map(|&(_, action)| action)
    })
}

fn apply(emu: &EmulatorHandle, action: Action, paused: bool) {
    match action {
        Action::TogglePause => emu.set_paused(!paused),
        Action::Step if paused => emu.debug_command(DebugCommand::Step),
        Action::StepOver if paused => emu.debug_command(DebugCommand::StepOver),
        Action::RunFrame if paused => emu.debug_command(DebugCommand::RunFrame),
        Action::Step | Action::StepOver | Action::RunFrame => {}
    }
}

fn status_text(snapshot: Option<&DebugSnapshot>, paused: bool) -> &'static str {
    if !paused {
        return "Running";
    }
    match snapshot.map(|snapshot| snapshot.cpu.mode) {
        Some(CpuMode::Halted) => "Paused (CPU halted)",
        Some(CpuMode::Locked) => "Paused (CPU locked)",
        _ => "Paused",
    }
}

fn toolbar(ui: &mut egui::Ui, snapshot: Option<&DebugSnapshot>, paused: bool) -> Option<Action> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        let pause_label = if paused { "Resume (F5)" } else { "Pause (F5)" };
        let buttons = [
            (true, pause_label, Action::TogglePause),
            (paused, "Step into (F11)", Action::Step),
            (paused, "Step over (F10)", Action::StepOver),
            (paused, "Run one frame", Action::RunFrame),
        ];
        for (enabled, label, action) in buttons {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                clicked = Some(action);
            }
        }
        ui.separator();
        ui.label(status_text(snapshot, paused));
    });
    clicked
}

impl DebuggerWindow {
    pub(crate) fn new() -> Self {
        Self {
            breakpoints: BTreeSet::new(),
            sent: None,
            code: CodeView::new(),
            memory: MemoryView::new(),
            graphics: GraphicsView::new(),
            tab: Tab::Code,
        }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, emu: &EmulatorHandle) -> bool {
        let mut open = true;
        let builder = egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size(WINDOW_SIZE)
            .with_min_inner_size(MIN_WINDOW_SIZE);
        let id = egui::ViewportId::from_hash_of(VIEWPORT_KEY);
        ctx.show_viewport_immediate(id, builder, |ui, _class| {
            if ui.ctx().input(|input| input.viewport().close_requested()) {
                open = false;
                return;
            }
            self.draw(ui, emu);
        });
        open
    }

    fn draw(&mut self, ui: &mut egui::Ui, emu: &EmulatorHandle) {
        let paused = emu.is_paused();
        let snapshot = emu.debug_snapshot();
        let shortcut = shortcut_action(ui.ctx());
        let clicked = egui::Panel::top("debugger_toolbar")
            .show(ui, |ui| toolbar(ui, snapshot.as_deref(), paused))
            .inner;
        if let Some(action) = shortcut.or(clicked) {
            apply(emu, action, paused);
        }
        match snapshot.as_ref() {
            Some(snapshot) => self.draw_panels(ui, snapshot, paused),
            None => {
                egui::CentralPanel::default().show(ui, |ui| ui.label(WAITING_TEXT));
            }
        }
        self.sync_breakpoints(emu);
    }

    fn draw_panels(&mut self, ui: &mut egui::Ui, snapshot: &Arc<DebugSnapshot>, paused: bool) {
        self.code.note_running(paused);
        let goto = egui::Panel::left("debugger_side")
            .exact_size(SIDE_PANEL_WIDTH)
            .show(ui, |ui| {
                registers::show(ui, &snapshot.cpu);
                ui.separator();
                breakpoints::show(ui, &mut self.breakpoints)
            })
            .inner;
        if let Some(addr) = goto {
            self.code.goto(addr, paused.then_some(snapshot.cpu.pc));
            self.tab = Tab::Code;
        }
        egui::Panel::top("debugger_tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (tab, label) in TABS {
                    ui.selectable_value(&mut self.tab, tab, label);
                }
            });
        });
        if self.tab == Tab::Code {
            egui::Panel::bottom("debugger_memory")
                .default_size(MEMORY_PANEL_HEIGHT)
                .show(ui, |ui| self.memory.show(ui, &snapshot.memory));
        }
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Code => self.code.show(ui, snapshot, paused, &mut self.breakpoints),
            Tab::Graphics => self.graphics.show(ui, snapshot),
        });
    }

    fn sync_breakpoints(&mut self, emu: &EmulatorHandle) {
        if self.sent.as_ref() != Some(&self.breakpoints) {
            emu.debug_command(DebugCommand::Attach(self.breakpoints.clone()));
            self.sent = Some(self.breakpoints.clone());
        }
    }
}
