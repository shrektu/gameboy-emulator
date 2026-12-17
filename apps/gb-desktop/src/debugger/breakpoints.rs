use std::collections::BTreeSet;

use eframe::egui;

const HEADING: &str = "Breakpoints";
const LIST_ID: &str = "debugger_breakpoints";

pub(crate) fn show(ui: &mut egui::Ui, breakpoints: &mut BTreeSet<u16>) -> Option<u16> {
    ui.strong(HEADING);
    let mut removed = None;
    let mut goto = None;
    egui::ScrollArea::vertical()
        .id_salt(LIST_ID)
        .show(ui, |ui| {
            for &addr in breakpoints.iter() {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{addr:04X}"));
                    if ui.small_button("Go to").clicked() {
                        goto = Some(addr);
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
    goto
}
