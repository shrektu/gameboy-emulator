use gb_core::PALETTE_RAM_BYTES;
use gb_core::video::{Pixel, to_rgba8888};

use super::decode::{
    COLORS_PER_PALETTE, CellInfo, Colors, Flip, Layer, Registers, RgbaImage, Shades, TileRef,
    map_cell, map_image, read, tile_sheet, vram_offset,
};
use crate::debugger::VideoSnapshot;

pub(super) const PALETTE_COUNT: usize = 8;
const COLOR_BYTES: usize = 2;
const PALETTE_BYTES: usize = COLOR_BYTES * COLORS_PER_PALETTE;
const TILE_ID_BANK: usize = 0;
const ATTRIBUTE_BANK: usize = 1;
const ATTR_PALETTE_MASK: u8 = 0x07;
const ATTR_BANK: u8 = 0x08;
const ATTR_X_FLIP: u8 = 0x20;
const ATTR_Y_FLIP: u8 = 0x40;
const ATTR_PRIORITY: u8 = 0x80;

#[derive(Clone, Copy)]
pub(super) struct TileAttributes {
    pub(super) palette: usize,
    pub(super) bank: usize,
    pub(super) flip: Flip,
    pub(super) priority: bool,
}

impl TileAttributes {
    pub(super) fn from_byte(attr: u8) -> Self {
        Self {
            palette: usize::from(attr & ATTR_PALETTE_MASK),
            bank: usize::from(attr & ATTR_BANK != 0),
            flip: Flip {
                x: attr & ATTR_X_FLIP != 0,
                y: attr & ATTR_Y_FLIP != 0,
            },
            priority: attr & ATTR_PRIORITY != 0,
        }
    }
}

pub(super) fn raw_color(ram: &[u8; PALETTE_RAM_BYTES], palette: usize, color: usize) -> Pixel {
    let at = (palette % PALETTE_COUNT) * PALETTE_BYTES + (color % COLORS_PER_PALETTE) * COLOR_BYTES;
    Pixel::from_le_bytes([ram[at], ram[at + 1]])
}

pub(super) fn palette_colors(ram: &[u8; PALETTE_RAM_BYTES], palette: usize) -> Colors {
    std::array::from_fn(|color| to_rgba8888(raw_color(ram, palette, color)))
}

pub(super) fn compatibility_shades(video: &VideoSnapshot) -> Shades {
    Shades {
        background: palette_colors(&video.bg_palette, 0),
        objects: std::array::from_fn(|palette| palette_colors(&video.obj_palette, palette)),
    }
}

pub(super) fn tiles_image_cgb(video: &VideoSnapshot, colors: &Colors) -> RgbaImage {
    tile_sheet(&video.vram.each_ref().map(Vec::as_slice), colors)
}

pub(super) struct CgbCellInfo {
    pub(super) cell: CellInfo,
    pub(super) attributes: TileAttributes,
}

pub(super) fn cell_info_cgb(
    video: &VideoSnapshot,
    regs: &Registers,
    layer: Layer,
    cell: (usize, usize),
) -> CgbCellInfo {
    let cell = map_cell(&video.vram[TILE_ID_BANK], regs, layer, cell);
    let attr = read(&video.vram[ATTRIBUTE_BANK], vram_offset(cell.map_address));
    CgbCellInfo {
        cell,
        attributes: TileAttributes::from_byte(attr),
    }
}

pub(super) fn layer_image_cgb(video: &VideoSnapshot, regs: &Registers, layer: Layer) -> RgbaImage {
    let palettes: &[Colors; PALETTE_COUNT] =
        &std::array::from_fn(|palette| palette_colors(&video.bg_palette, palette));
    map_image(move |cell| {
        let CgbCellInfo { cell, attributes } = cell_info_cgb(video, regs, layer, cell);
        let tile = TileRef {
            data: &video.vram[attributes.bank],
            offset: vram_offset(cell.tile_address),
            flip: attributes.flip,
        };
        (tile, &palettes[attributes.palette])
    })
}
