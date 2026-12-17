use std::fmt::Write;

use eframe::egui;

use super::MEMORY_SIZE;
use super::hex::goto_field;

const BYTES_PER_ROW: usize = 16;
const ROW_COUNT: usize = MEMORY_SIZE / BYTES_PER_ROW;
const ASCII_FIRST: u8 = 0x20;
const ASCII_LAST: u8 = 0x7E;
const NON_PRINTABLE: char = '.';
const HEADING: &str = "Memory";

pub(crate) struct MemoryView {
    goto: String,
    pending_row: Option<usize>,
}

fn ascii_char(byte: u8) -> char {
    if (ASCII_FIRST..=ASCII_LAST).contains(&byte) {
        char::from(byte)
    } else {
        NON_PRINTABLE
    }
}

fn row_text(memory: &[u8], row: usize) -> String {
    let start = row * BYTES_PER_ROW;
    let bytes = memory.get(start..start + BYTES_PER_ROW).unwrap_or_default();
    let mut text = format!("{start:04X} ");
    for byte in bytes {
        let _ = write!(text, " {byte:02X}");
    }
    text.push_str("  ");
    text.extend(bytes.iter().map(|&byte| ascii_char(byte)));
    text
}

impl MemoryView {
    pub(crate) fn new() -> Self {
        Self {
            goto: String::new(),
            pending_row: None,
        }
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, memory: &[u8]) {
        ui.strong(HEADING);
        if let Some(addr) = goto_field(ui, &mut self.goto) {
            self.pending_row = Some(usize::from(addr) / BYTES_PER_ROW);
        }
        let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
        let row_pitch = row_height + ui.spacing().item_spacing.y;
        let mut area = egui::ScrollArea::both().auto_shrink([false, false]);
        if let Some(row) = self.pending_row.take() {
            area = area.vertical_scroll_offset(row as f32 * row_pitch);
        }
        area.show_rows(ui, row_height, ROW_COUNT, |ui, rows| {
            for row in rows {
                let text = egui::RichText::new(row_text(memory, row)).monospace();
                ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend));
            }
        });
    }
}
