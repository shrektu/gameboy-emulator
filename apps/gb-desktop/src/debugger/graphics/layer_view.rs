use eframe::egui::{self, Color32, Stroke, StrokeKind, Ui};

use super::decode::{
    CellInfo, Layer, LayerInfo, Region, Registers, TILE_PIXELS, cell_info, layer_image, layer_info,
    visible_regions,
};
use super::paint::{Frame, hovered_pixel, scaled_rect, show_texture};
use super::texture::TextureSlot;

const OUTLINE_COLOR: Color32 = Color32::RED;
const OUTLINE_WIDTH: f32 = 2.0;
const LCD_OFF_TEXT: &str = "LCD off (LCDC bit 7)";
const NOT_VISIBLE_TEXT: &str = "not visible on screen with the current WX/WY";

fn layer_name(layer: Layer) -> &'static str {
    match layer {
        Layer::Background => "Background",
        Layer::Window => "Window",
    }
}

fn enabled_text(layer: Layer, enabled: bool) -> &'static str {
    match (layer, enabled) {
        (Layer::Background, true) => "enabled (LCDC bit 0)",
        (Layer::Background, false) => "disabled (LCDC bit 0)",
        (Layer::Window, true) => "enabled (LCDC bits 0 and 5)",
        (Layer::Window, false) => "disabled (LCDC bits 0 and 5)",
    }
}

fn position_text(layer: Layer, regs: &Registers) -> String {
    match layer {
        Layer::Background => format!("SCX {} SCY {}", regs.scx, regs.scy),
        Layer::Window => format!("WX {} WY {}", regs.wx, regs.wy),
    }
}

fn summary_text(layer: Layer, regs: &Registers, info: &LayerInfo, regions: &[Region]) -> String {
    let data_range = info.data_area.range();
    let state = if regs.lcd_on() {
        enabled_text(layer, info.enabled)
    } else {
        LCD_OFF_TEXT
    };
    let mut text = format!(
        "{}: map ${:04X}, tile data ${:04X}-${:04X}, {}, {}",
        layer_name(layer),
        info.map_base,
        data_range.start(),
        data_range.end(),
        position_text(layer, regs),
        state,
    );
    if regs.lcd_on() && info.enabled && regions.is_empty() {
        text.push_str(", ");
        text.push_str(NOT_VISIBLE_TEXT);
    }
    text
}

fn cell_text((column, row): (usize, usize), info: &CellInfo) -> String {
    format!(
        "Column {column} row {row}\nmap ${:04X}\ntile id ${:02X}\ntile at ${:04X}",
        info.map_address, info.tile_id, info.tile_address
    )
}

fn draw_outlines(ui: &Ui, origin: egui::Rect, regions: &[Region], zoom: f32) {
    let painter = ui.painter();
    for region in regions {
        painter.rect_stroke(
            scaled_rect(origin, region, zoom),
            0.0,
            Stroke::new(OUTLINE_WIDTH, OUTLINE_COLOR),
            StrokeKind::Outside,
        );
    }
}

pub(super) fn show(ui: &mut Ui, frame: &Frame, slot: &mut TextureSlot, layer: Layer) {
    let info = layer_info(&frame.regs, layer);
    let regions = visible_regions(&frame.regs, layer);
    ui.label(summary_text(layer, &frame.regs, &info, &regions));
    let texture = slot.texture(ui.ctx(), frame.snapshot, 0, || {
        layer_image(frame.memory(), &frame.regs, layer)
    });
    egui::ScrollArea::both().show(ui, |ui| {
        egui::Frame::NONE
            .inner_margin(OUTLINE_WIDTH)
            .show(ui, |ui| {
                let (rect, response) = show_texture(ui, &texture, frame.zoom);
                draw_outlines(ui, rect, &regions, frame.zoom);
                if let Some((x, y)) = hovered_pixel(rect, &response, frame.zoom) {
                    let cell = (x / TILE_PIXELS, y / TILE_PIXELS);
                    let cell_data = cell_info(frame.memory(), &frame.regs, layer, cell);
                    response.on_hover_text_at_pointer(cell_text(cell, &cell_data));
                }
            });
    });
}
