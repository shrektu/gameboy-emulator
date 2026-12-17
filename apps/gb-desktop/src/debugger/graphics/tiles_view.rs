use eframe::egui::{self, Ui};

use super::decode::{
    PLAIN_PALETTE, Registers, TILE_COUNT, TILE_PIXELS, TILES_PER_ROW, tile_info, tiles_image,
};
use super::paint::{Frame, hovered_pixel, show_texture};
use super::texture::TextureSlot;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PaletteChoice {
    Plain,
    Bgp,
    Obp0,
    Obp1,
}

const PALETTE_CHOICES: [(PaletteChoice, &str); 4] = [
    (PaletteChoice::Plain, "Plain"),
    (PaletteChoice::Bgp, "BGP"),
    (PaletteChoice::Obp0, "OBP0"),
    (PaletteChoice::Obp1, "OBP1"),
];

impl PaletteChoice {
    fn byte(self, regs: &Registers) -> u8 {
        match self {
            Self::Plain => PLAIN_PALETTE,
            Self::Bgp => regs.bgp,
            Self::Obp0 => regs.obp0,
            Self::Obp1 => regs.obp1,
        }
    }
}

fn hover_text(index: usize) -> String {
    let info = tile_info(index);
    let unsigned = info
        .unsigned_id
        .map_or_else(|| "none".to_owned(), |id| format!("${id:02X}"));
    let signed = info
        .signed_id
        .map_or_else(|| "none".to_owned(), |id| format!("{id}"));
    format!(
        "Tile {index} at ${:04X}\nid in $8000 mode: {unsigned}\nid in $8800 mode: {signed}",
        info.address
    )
}

pub(super) fn show(ui: &mut Ui, frame: &Frame, slot: &mut TextureSlot, choice: &mut PaletteChoice) {
    ui.horizontal(|ui| {
        ui.label("Palette");
        for (value, label) in PALETTE_CHOICES {
            ui.selectable_value(choice, value, label);
        }
    });
    let palette = choice.byte(&frame.regs);
    let key = *choice as u8;
    let texture = slot.texture(ui.ctx(), frame.snapshot, key, || {
        tiles_image(frame.memory(), palette)
    });
    egui::ScrollArea::both().show(ui, |ui| {
        let (rect, response) = show_texture(ui, &texture, frame.zoom);
        let hovered = hovered_pixel(rect, &response, frame.zoom)
            .map(|(x, y)| (y / TILE_PIXELS) * TILES_PER_ROW + x / TILE_PIXELS)
            .filter(|&index| index < TILE_COUNT);
        if let Some(index) = hovered {
            response.on_hover_text_at_pointer(hover_text(index));
        }
    });
}
