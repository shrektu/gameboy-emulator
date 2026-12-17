use std::collections::BTreeSet;

use eframe::egui;

use super::code_view::CodeView;

const HEADING: &str = "Breakpoints";
const LIST_ID: &str = "debugger_breakpoints";

pub(crate) fn show(ui: &mut egui::Ui, breakpoints: &mut BTreeSet<u16>, code: &mut CodeView) {
    ui.strong(HEADING);
    let mut removed = None;
    egui::ScrollArea::vertical()
        .id_salt(LIST_ID)
        .show(ui, |ui| {
            for &addr in breakpoints.iter() {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{addr:04X}"));
                    if ui.small_button("Go to").clicked() {
                        code.goto(addr);
                    }
                    if ui.small_button("Remove").clicked() {
                        removed = Some(addr);
                    }
                });
            }
        });
    if let Some(addr) = removed {
        breakpoints.remove(&addr);
    }
}
