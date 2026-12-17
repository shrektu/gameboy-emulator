use std::collections::BTreeSet;

use eframe::egui::{self, Align2, Color32, Rect, Sense, TextStyle, pos2, vec2};

use super::DebugSnapshot;
use super::disassembly::{Instruction, decode_at, listing, previous_start};
use super::hex::goto_field;

const MARKER_RADIUS: f32 = 4.0;
const MARKER_COLOR: Color32 = Color32::RED;
const MARKER_COLUMN: f32 = 14.0;
const ADDRESS_COLUMN: f32 = 52.0;
const BYTES_COLUMN: f32 = 96.0;
const PC_ROW_ALPHA: u8 = 90;
const HOVER_ROW_ALPHA: u8 = 24;
const HEADING: &str = "Disassembly";
const ROW_ID: &str = "debugger_code_row";

pub(crate) struct CodeView {
    top: u16,
    followed: Option<u16>,
    scroll_remainder: f32,
    goto: String,
}

fn toggle(breakpoints: &mut BTreeSet<u16>, addr: u16) {
    if !breakpoints.remove(&addr) {
        breakpoints.insert(addr);
    }
}

struct RowStyle {
    font: egui::FontId,
    text_color: Color32,
    pc_fill: Color32,
    hover_fill: Color32,
}

struct RowState {
    is_pc: bool,
    hovered: bool,
    marked: bool,
}

impl RowStyle {
    fn new(ui: &egui::Ui) -> Self {
        let selection = ui.visuals().selection.bg_fill;
        Self {
            font: TextStyle::Monospace.resolve(ui.style()),
            text_color: ui.visuals().text_color(),
            pc_fill: selection.gamma_multiply_u8(PC_ROW_ALPHA),
            hover_fill: ui.visuals().text_color().gamma_multiply_u8(HOVER_ROW_ALPHA),
        }
    }
}

impl CodeView {
    pub(crate) fn new() -> Self {
        Self {
            top: 0,
            followed: None,
            scroll_remainder: 0.0,
            goto: String::new(),
        }
    }

    pub(crate) fn goto(&mut self, addr: u16, pc: Option<u16>) {
        self.top = addr;
        self.followed = pc;
    }

    pub(crate) fn note_running(&mut self, paused: bool) {
        if !paused {
            self.followed = None;
        }
    }

    fn follow_pc(&mut self, pc: Option<u16>, memory: &[u8], rows: usize) {
        if pc == self.followed {
            return;
        }
        self.followed = pc;
        let Some(pc) = pc else { return };
        let visible = listing(memory, self.top, rows)
            .iter()
            .any(|instruction| instruction.addr == pc);
        if !visible {
            self.top = pc;
        }
    }

    fn scroll(&mut self, memory: &[u8], delta_y: f32, row_height: f32) {
        self.scroll_remainder += delta_y;
        let notches = (self.scroll_remainder / row_height).trunc();
        self.scroll_remainder -= notches * row_height;
        let backwards = notches > 0.0;
        for _ in 0..notches.abs() as u32 {
            self.top = if backwards {
                previous_start(memory, self.top)
            } else {
                decode_at(memory, self.top).next_addr()
            };
        }
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &DebugSnapshot,
        paused: bool,
        breakpoints: &mut BTreeSet<u16>,
    ) {
        ui.strong(HEADING);
        let pc = paused.then_some(snapshot.cpu.pc);
        if let Some(addr) = goto_field(ui, &mut self.goto) {
            self.goto(addr, pc);
        }
        let row_height = ui.text_style_height(&TextStyle::Monospace);
        let rows = (ui.available_height() / row_height).floor().max(1.0) as usize;
        let memory = &snapshot.memory;
        self.follow_pc(pc, memory, rows);
        let size = vec2(ui.available_width(), rows as f32 * row_height);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        if ui.rect_contains_pointer(area) {
            let delta = ui.input(|input| input.smooth_scroll_delta.y);
            self.scroll(memory, delta, row_height);
        }
        let style = RowStyle::new(ui);
        for (index, instruction) in listing(memory, self.top, rows).iter().enumerate() {
            let min = area.min + vec2(0.0, index as f32 * row_height);
            let rect = Rect::from_min_size(min, vec2(area.width(), row_height));
            let row_id = ui.scope_id().with((ROW_ID, instruction.addr));
            let row = ui.interact(rect, row_id, Sense::click());
            if row.clicked() {
                toggle(breakpoints, instruction.addr);
            }
            let is_pc = pc == Some(instruction.addr);
            let marked = breakpoints.contains(&instruction.addr);
            paint_row(
                ui,
                rect,
                instruction,
                &style,
                RowState {
                    is_pc,
                    hovered: row.hovered(),
                    marked,
                },
            );
        }
    }
}

fn paint_row(
    ui: &egui::Ui,
    rect: Rect,
    instruction: &Instruction,
    style: &RowStyle,
    RowState {
        is_pc,
        hovered,
        marked,
    }: RowState,
) {
    let painter = ui.painter();
    if is_pc {
        painter.rect_filled(rect, 0.0, style.pc_fill);
    } else if hovered {
        painter.rect_filled(rect, 0.0, style.hover_fill);
    }
    let middle = rect.left_center();
    if marked {
        let center = middle + vec2(MARKER_COLUMN / 2.0, 0.0);
        painter.circle_filled(center, MARKER_RADIUS, MARKER_COLOR);
    }
    let columns = [
        (MARKER_COLUMN, format!("{:04X}", instruction.addr)),
        (MARKER_COLUMN + ADDRESS_COLUMN, instruction.bytes_text()),
        (
            MARKER_COLUMN + ADDRESS_COLUMN + BYTES_COLUMN,
            instruction.text.clone(),
        ),
    ];
    for (offset, text) in columns {
        let at = pos2(middle.x + offset, middle.y);
        painter.text(
            at,
            Align2::LEFT_CENTER,
            text,
            style.font.clone(),
            style.text_color,
        );
    }
}
