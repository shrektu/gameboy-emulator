use eframe::egui::{self, Color32, RichText, Sense, TextStyle, Ui, pos2, vec2};

use super::decode::{Registers, SPRITE_TALL_HEIGHT};
use super::paint::Frame;
use super::sprite_decode::{
    SPRITE_COUNT, SPRITE_WIDTH, Sprite, sprite_atlas, sprite_atlas_origin, sprites,
};
use super::texture::TextureSlot;

const SPRITE_ZOOM: f32 = 4.0;
const CELL_TEXT_WIDTH: f32 = 130.0;
const CELL_SPACING: f32 = 10.0;
const CELL_HEIGHT: f32 = 84.0;
const BACKDROP: Color32 = Color32::from_gray(128);
const DIMMED_OPACITY: f32 = 0.35;

fn attribute_lines(sprite: &Sprite) -> [String; 4] {
    let flips = match (sprite.x_flip(), sprite.y_flip()) {
        (true, true) => "flip X Y",
        (true, false) => "flip X",
        (false, true) => "flip Y",
        (false, false) => "no flip",
    };
    let priority = if sprite.behind_background() {
        "behind BG"
    } else {
        "above BG"
    };
    let palette = if sprite.uses_obp1() { "OBP1" } else { "OBP0" };
    [
        format!("#{:02} X {} Y {}", sprite.index, sprite.x, sprite.y),
        format!("tile ${:02X} {palette}", sprite.tile),
        priority.to_owned(),
        flips.to_owned(),
    ]
}

fn atlas_uv(index: usize, height: usize, [atlas_width, atlas_height]: [usize; 2]) -> egui::Rect {
    let (left, top) = sprite_atlas_origin(index);
    let min = pos2(
        left as f32 / atlas_width as f32,
        top as f32 / atlas_height as f32,
    );
    let max = pos2(
        (left + SPRITE_WIDTH) as f32 / atlas_width as f32,
        (top + height) as f32 / atlas_height as f32,
    );
    egui::Rect::from_min_max(min, max)
}

fn status_text(regs: &Registers) -> String {
    let size = if regs.sprite_height() == SPRITE_TALL_HEIGHT {
        "8x16"
    } else {
        "8x8"
    };
    let state = if !regs.lcd_on() {
        "LCD off (LCDC bit 7)"
    } else if regs.objects_enabled() {
        "enabled (LCDC bit 1)"
    } else {
        "disabled (LCDC bit 1)"
    };
    format!("Sprites: size {size} (LCDC bit 2), {state}")
}

fn show_cell(ui: &mut Ui, sprite: &Sprite, texture: &egui::TextureHandle, regs: &Registers) {
    let height = regs.sprite_height();
    let visible = sprite.on_screen(regs);
    ui.horizontal_top(|ui| {
        if !visible {
            ui.set_opacity(DIMMED_OPACITY);
        }
        let slot = vec2(SPRITE_WIDTH as f32, SPRITE_TALL_HEIGHT as f32) * SPRITE_ZOOM;
        let (rect, _) = ui.allocate_exact_size(slot, Sense::hover());
        let drawn = egui::Rect::from_min_size(
            rect.min,
            vec2(SPRITE_WIDTH as f32, height as f32) * SPRITE_ZOOM,
        );
        let uv = atlas_uv(sprite.index, height, texture.resolution());
        ui.painter().rect_filled(drawn, 0.0, BACKDROP);
        ui.painter().image(texture.id(), drawn, uv, Color32::WHITE);
        ui.vertical(|ui| {
            ui.set_width(CELL_TEXT_WIDTH);
            for line in attribute_lines(sprite) {
                ui.label(RichText::new(line).text_style(TextStyle::Monospace));
            }
        });
    });
}

pub(super) fn show(ui: &mut Ui, frame: &Frame, slot: &mut TextureSlot) {
    let texture = slot.texture(ui.ctx(), frame.snapshot, 0, || {
        sprite_atlas(frame.memory(), &frame.regs)
    });
    ui.label(status_text(&frame.regs));
    let entries = sprites(frame.memory());
    let cell_width = SPRITE_WIDTH as f32 * SPRITE_ZOOM + CELL_TEXT_WIDTH + CELL_SPACING;
    let spacing = ui.spacing().item_spacing.x;
    let fitting = ((ui.available_width() + spacing) / (cell_width + spacing)) as usize;
    let columns = fitting.clamp(1, SPRITE_COUNT);
    egui::ScrollArea::vertical().show(ui, |ui| {
        for row in entries.chunks(columns) {
            ui.horizontal_top(|ui| {
                for sprite in row {
                    ui.allocate_ui(vec2(cell_width, CELL_HEIGHT), |ui| {
                        ui.set_min_size(vec2(cell_width, CELL_HEIGHT));
                        show_cell(ui, sprite, &texture, &frame.regs);
                    });
                }
            });
        }
    });
}
