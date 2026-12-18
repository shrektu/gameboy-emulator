use eframe::egui::{self, Color32, Sense, Ui, vec2};

use super::decode::{
    COLORS_PER_PALETTE, Colors, PLAIN_PALETTE, Registers, RgbaImage, TILE_COUNT, TILE_PIXELS,
    TILES_PER_ROW, shade_colors, tile_info, tiles_image,
};
use super::decode_cgb::{PALETTE_COUNT, palette_colors, raw_color, tiles_image_cgb};
use super::paint::{Frame, hovered_pixel, show_texture};
use super::texture::TextureSlot;

const SWATCH_SIZE: f32 = 14.0;
const COLOR_KEY_BASE: u8 = 4;
const PALETTES_PER_KIND: u8 = 8;
const OBJECT_KEY_BASE: u8 = COLOR_KEY_BASE + PALETTES_PER_KIND;
const CHANNEL_BITS: u32 = 5;
const CHANNEL_MASK: u16 = 0x1F;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PaletteChoice {
    Plain,
    Bgp,
    Obp0,
    Obp1,
    Background(usize),
    Object(usize),
}

const MONOCHROME_CHOICES: [PaletteChoice; 4] = [
    PaletteChoice::Plain,
    PaletteChoice::Bgp,
    PaletteChoice::Obp0,
    PaletteChoice::Obp1,
];

impl PaletteChoice {
    fn byte(self, regs: &Registers) -> u8 {
        match self {
            Self::Bgp => regs.bgp,
            Self::Obp0 => regs.obp0,
            Self::Obp1 => regs.obp1,
            Self::Plain | Self::Background(_) | Self::Object(_) => PLAIN_PALETTE,
        }
    }

    fn key(self) -> u8 {
        match self {
            Self::Plain => 0,
            Self::Bgp => 1,
            Self::Obp0 => 2,
            Self::Obp1 => 3,
            Self::Background(palette) => COLOR_KEY_BASE + u8::try_from(palette).unwrap_or(0),
            Self::Object(palette) => OBJECT_KEY_BASE + u8::try_from(palette).unwrap_or(0),
        }
    }

    fn is_color(self) -> bool {
        matches!(self, Self::Background(_) | Self::Object(_))
    }

    fn label(self) -> String {
        match self {
            Self::Plain => "Plain".to_owned(),
            Self::Bgp => "BGP".to_owned(),
            Self::Obp0 => "OBP0".to_owned(),
            Self::Obp1 => "OBP1".to_owned(),
            Self::Background(palette) => format!("BG{palette}"),
            Self::Object(palette) => format!("OBJ{palette}"),
        }
    }

    fn colors(self, frame: &Frame) -> Colors {
        match self {
            Self::Background(palette) => palette_colors(&frame.video().bg_palette, palette),
            Self::Object(palette) => palette_colors(&frame.video().obj_palette, palette),
            _ => shade_colors(PLAIN_PALETTE),
        }
    }
}

fn hover_text(index: usize, bank: Option<usize>) -> String {
    let info = tile_info(index);
    let unsigned = info
        .unsigned_id
        .map_or_else(|| "none".to_owned(), |id| format!("${id:02X}"));
    let signed = info
        .signed_id
        .map_or_else(|| "none".to_owned(), |id| format!("{id}"));
    let bank_text = bank.map_or_else(String::new, |bank| format!(" bank {bank}"));
    format!(
        "Tile {index}{bank_text} at ${:04X}\nid in $8000 mode: {unsigned}\nid in $8800 mode: {signed}",
        info.address
    )
}

fn tiles_picture(frame: &Frame, choice: PaletteChoice) -> RgbaImage {
    if frame.is_color() {
        tiles_image_cgb(frame.video(), &choice.colors(frame))
    } else {
        tiles_image(frame.memory(), choice.byte(&frame.regs))
    }
}

fn hovered_tile(frame: &Frame, x: usize, y: usize) -> Option<(usize, Option<usize>)> {
    let column = x / TILE_PIXELS;
    let row = y / TILE_PIXELS;
    let (bank, column) = if frame.is_color() {
        (Some(column / TILES_PER_ROW), column % TILES_PER_ROW)
    } else {
        (None, column)
    };
    let index = row * TILES_PER_ROW + column;
    (index < TILE_COUNT).then_some((index, bank))
}

fn choose_monochrome(ui: &mut Ui, choice: &mut PaletteChoice) {
    for value in MONOCHROME_CHOICES {
        ui.selectable_value(choice, value, value.label());
    }
}

fn choose_color(ui: &mut Ui, choice: &mut PaletteChoice) {
    ui.selectable_value(choice, PaletteChoice::Plain, "Plain");
    egui::ComboBox::from_id_salt("tiles_color_palette")
        .selected_text(if choice.is_color() {
            choice.label()
        } else {
            "CGB palette".to_owned()
        })
        .show_ui(ui, |ui| {
            let backgrounds = (0..PALETTE_COUNT).map(PaletteChoice::Background);
            let objects = (0..PALETTE_COUNT).map(PaletteChoice::Object);
            for value in backgrounds.chain(objects) {
                ui.selectable_value(choice, value, value.label());
            }
        });
}

type PaletteRam = [u8; gb_core::PALETTE_RAM_BYTES];

fn swatch_hover(name: &str, palette: usize, color: usize, raw: u16) -> String {
    let red = raw & CHANNEL_MASK;
    let green = (raw >> CHANNEL_BITS) & CHANNEL_MASK;
    let blue = (raw >> (2 * CHANNEL_BITS)) & CHANNEL_MASK;
    format!("{name}{palette} colour {color}\n${raw:04X} R {red} G {green} B {blue}")
}

fn palette_swatch(ui: &mut Ui, ram: &PaletteRam, name: &str, palette: usize) {
    let size = vec2(SWATCH_SIZE * COLORS_PER_PALETTE as f32, SWATCH_SIZE);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    for (color, rgba) in palette_colors(ram, palette).iter().enumerate() {
        let left = rect.min + vec2(SWATCH_SIZE * color as f32, 0.0);
        let [red, green, blue, alpha] = *rgba;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(left, vec2(SWATCH_SIZE, SWATCH_SIZE)),
            0.0,
            Color32::from_rgba_unmultiplied(red, green, blue, alpha),
        );
    }
    if let Some(position) = response.hover_pos() {
        let color = ((position.x - rect.min.x) / SWATCH_SIZE) as usize;
        let color = color.min(COLORS_PER_PALETTE - 1);
        let raw = raw_color(ram, palette, color);
        response.on_hover_text(swatch_hover(name, palette, color, raw));
    }
}

fn palette_row(ui: &mut Ui, name: &str, ram: &PaletteRam) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        for palette in 0..PALETTE_COUNT {
            palette_swatch(ui, ram, name, palette);
        }
    });
}

fn palette_strip(ui: &mut Ui, frame: &Frame) {
    palette_row(ui, "BG", &frame.video().bg_palette);
    palette_row(ui, "OBJ", &frame.video().obj_palette);
}

pub(super) fn show(ui: &mut Ui, frame: &Frame, slot: &mut TextureSlot, choice: &mut PaletteChoice) {
    let color = frame.is_color();
    if choice.is_color() != color && *choice != PaletteChoice::Plain {
        *choice = PaletteChoice::Plain;
    }
    ui.horizontal(|ui| {
        ui.label("Palette");
        if color {
            choose_color(ui, choice);
        } else {
            choose_monochrome(ui, choice);
        }
    });
    if color {
        palette_strip(ui, frame);
    }
    let texture = slot.texture(ui.ctx(), frame.snapshot, choice.key(), || {
        tiles_picture(frame, *choice)
    });
    egui::ScrollArea::both().show(ui, |ui| {
        let (rect, response) = show_texture(ui, &texture, frame.zoom);
        let hovered =
            hovered_pixel(rect, &response, frame.zoom).and_then(|(x, y)| hovered_tile(frame, x, y));
        if let Some((index, bank)) = hovered {
            response.on_hover_text_at_pointer(hover_text(index, bank));
        }
    });
}
