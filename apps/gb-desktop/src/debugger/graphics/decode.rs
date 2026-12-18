use std::ops::RangeInclusive;

use gb_core::video::{DMG_SHADES, SCREEN_HEIGHT, SCREEN_WIDTH, to_rgba8888};

use super::decode_cgb::compatibility_shades;
use crate::debugger::VideoSnapshot;

pub(super) const TILE_PIXELS: usize = 8;
pub(super) const TILE_COUNT: usize = 384;
pub(super) const TILES_PER_ROW: usize = 16;
pub(super) const MAP_CELLS: usize = 32;
pub(super) const MAP_PIXELS: usize = MAP_CELLS * TILE_PIXELS;
pub(super) const SPRITE_SHORT_HEIGHT: usize = 8;
pub(super) const SPRITE_TALL_HEIGHT: usize = 16;
pub(super) const RGBA_BYTES: usize = 4;
pub(super) const COLORS_PER_PALETTE: usize = 4;
pub(super) const OBJECT_PALETTES: usize = 2;

pub(super) const TILE_BYTES: usize = 16;
const TILE_ROW_BYTES: usize = 2;
pub(super) const TILE_DATA_BASE: usize = 0x8000;
const SIGNED_DATA_BASE: usize = 0x8800;
const SIGNED_ID_BIAS: u8 = 0x80;
const SIGNED_FIRST_TILE: usize = 128;
const MAP_LOW: u16 = 0x9800;
const MAP_HIGH: u16 = 0x9C00;
const OPEN_BUS: u8 = 0xFF;
const PALETTE_BITS: u8 = 2;
const PALETTE_MASK: u8 = 0x03;
const WINDOW_X_OFFSET: usize = 7;
const MAX_WX: u8 = 166;

const REG_LCDC: usize = 0xFF40;
const REG_SCY: usize = 0xFF42;
const REG_SCX: usize = 0xFF43;
const REG_BGP: usize = 0xFF47;
const REG_OBP0: usize = 0xFF48;
const REG_OBP1: usize = 0xFF49;
const REG_WY: usize = 0xFF4A;
const REG_WX: usize = 0xFF4B;

const LCDC_LCD_ENABLE: u8 = 0x80;
const LCDC_OBJ_ENABLE: u8 = 0x02;
const LCDC_BG_ENABLE: u8 = 0x01;
const LCDC_TALL_SPRITES: u8 = 0x04;
const LCDC_BG_MAP: u8 = 0x08;
const LCDC_TILE_DATA: u8 = 0x10;
const LCDC_WINDOW_ENABLE: u8 = 0x20;
const LCDC_WINDOW_MAP: u8 = 0x40;

pub(super) type Colors = [[u8; RGBA_BYTES]; COLORS_PER_PALETTE];

#[derive(Clone, Copy)]
pub(super) struct Shades {
    pub(super) background: Colors,
    pub(super) objects: [Colors; OBJECT_PALETTES],
}

impl Shades {
    pub(super) fn grey() -> Self {
        let grey = DMG_SHADES.map(to_rgba8888);
        Self {
            background: grey,
            objects: [grey; OBJECT_PALETTES],
        }
    }
}

pub(super) struct RgbaImage {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) pixels: Vec<u8>,
}

impl RgbaImage {
    pub(super) fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width * height * RGBA_BYTES],
        }
    }

    pub(super) fn pixel(&self, x: usize, y: usize) -> [u8; RGBA_BYTES] {
        let start = (y * self.width + x) * RGBA_BYTES;
        let mut rgba = [0; RGBA_BYTES];
        if let Some(bytes) = self.pixels.get(start..start + RGBA_BYTES) {
            rgba.copy_from_slice(bytes);
        }
        rgba
    }

    pub(super) fn put(&mut self, x: usize, y: usize, rgba: [u8; RGBA_BYTES]) {
        let start = (y * self.width + x) * RGBA_BYTES;
        if let Some(bytes) = self.pixels.get_mut(start..start + RGBA_BYTES) {
            bytes.copy_from_slice(&rgba);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layer {
    Background,
    Window,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TileDataArea {
    Unsigned,
    Signed,
}

impl TileDataArea {
    pub(super) fn range(self) -> RangeInclusive<u16> {
        match self {
            Self::Unsigned => 0x8000..=0x8FFF,
            Self::Signed => 0x8800..=0x97FF,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Registers {
    pub(super) lcdc: u8,
    pub(super) scy: u8,
    pub(super) scx: u8,
    pub(super) bgp: u8,
    pub(super) obp0: u8,
    pub(super) obp1: u8,
    pub(super) wy: u8,
    pub(super) wx: u8,
    pub(super) color: bool,
    pub(super) shades: Shades,
}

pub(super) fn read(memory: &[u8], addr: usize) -> u8 {
    memory.get(addr).copied().unwrap_or(OPEN_BUS)
}

impl Registers {
    pub(super) fn read(memory: &[u8]) -> Self {
        Self {
            lcdc: read(memory, REG_LCDC),
            scy: read(memory, REG_SCY),
            scx: read(memory, REG_SCX),
            bgp: read(memory, REG_BGP),
            obp0: read(memory, REG_OBP0),
            obp1: read(memory, REG_OBP1),
            wy: read(memory, REG_WY),
            wx: read(memory, REG_WX),
            color: false,
            shades: Shades::grey(),
        }
    }

    pub(super) fn with_video(self, video: &VideoSnapshot) -> Self {
        let shades = if video.is_compatibility() {
            compatibility_shades(video)
        } else {
            Shades::grey()
        };
        Self {
            color: video.is_color(),
            shades,
            ..self
        }
    }

    fn flag(&self, bit: u8) -> bool {
        self.lcdc & bit != 0
    }

    pub(super) fn lcd_on(&self) -> bool {
        self.flag(LCDC_LCD_ENABLE)
    }

    pub(super) fn objects_enabled(&self) -> bool {
        self.flag(LCDC_OBJ_ENABLE)
    }

    pub(super) fn sprite_height(&self) -> usize {
        if self.flag(LCDC_TALL_SPRITES) {
            SPRITE_TALL_HEIGHT
        } else {
            SPRITE_SHORT_HEIGHT
        }
    }

    fn data_area(&self) -> TileDataArea {
        if self.flag(LCDC_TILE_DATA) {
            TileDataArea::Unsigned
        } else {
            TileDataArea::Signed
        }
    }
}

pub(super) struct LayerInfo {
    pub(super) map_base: u16,
    pub(super) data_area: TileDataArea,
    pub(super) enabled: bool,
}

pub(super) fn layer_info(regs: &Registers, layer: Layer) -> LayerInfo {
    let background_on = regs.color || regs.flag(LCDC_BG_ENABLE);
    let (map_bit, enabled) = match layer {
        Layer::Background => (LCDC_BG_MAP, background_on),
        Layer::Window => (
            LCDC_WINDOW_MAP,
            background_on && regs.flag(LCDC_WINDOW_ENABLE),
        ),
    };
    LayerInfo {
        map_base: if regs.flag(map_bit) {
            MAP_HIGH
        } else {
            MAP_LOW
        },
        data_area: regs.data_area(),
        enabled,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Region {
    pub(super) x: usize,
    pub(super) y: usize,
    pub(super) width: usize,
    pub(super) height: usize,
}

fn wrapped_spans(start: usize, length: usize) -> Vec<(usize, usize)> {
    let first = length.min(MAP_PIXELS - start);
    let mut spans = vec![(start, first)];
    if first < length {
        spans.push((0, length - first));
    }
    spans
}

pub(super) fn visible_regions(regs: &Registers, layer: Layer) -> Vec<Region> {
    if !regs.lcd_on() || !layer_info(regs, layer).enabled {
        return Vec::new();
    }
    match layer {
        Layer::Background => background_regions(regs),
        Layer::Window => window_region(regs).into_iter().collect(),
    }
}

fn background_regions(regs: &Registers) -> Vec<Region> {
    let columns = wrapped_spans(usize::from(regs.scx), SCREEN_WIDTH);
    let rows = wrapped_spans(usize::from(regs.scy), SCREEN_HEIGHT);
    rows.iter()
        .flat_map(|&(y, height)| {
            columns.iter().map(move |&(x, width)| Region {
                x,
                y,
                width,
                height,
            })
        })
        .collect()
}

fn window_region(regs: &Registers) -> Option<Region> {
    let wy = usize::from(regs.wy);
    if regs.wx > MAX_WX || wy >= SCREEN_HEIGHT {
        return None;
    }
    let wx = usize::from(regs.wx);
    Some(Region {
        x: WINDOW_X_OFFSET.saturating_sub(wx),
        y: 0,
        width: SCREEN_WIDTH - wx.saturating_sub(WINDOW_X_OFFSET),
        height: SCREEN_HEIGHT - wy,
    })
}

pub(super) fn map_shades(palette: u8, shades: &Colors) -> Colors {
    std::array::from_fn(|color| {
        let shift = color * usize::from(PALETTE_BITS);
        shades[usize::from((palette >> shift) & PALETTE_MASK)]
    })
}

pub(super) fn vram(memory: &[u8]) -> &[u8] {
    memory.get(TILE_DATA_BASE..).unwrap_or_default()
}

pub(super) fn vram_offset(address: u16) -> usize {
    usize::from(address).saturating_sub(TILE_DATA_BASE)
}

pub(super) fn tile_color(data: &[u8], tile_offset: usize, row: usize, col: usize) -> u8 {
    let offset = tile_offset + row * TILE_ROW_BYTES;
    let low = read(data, offset);
    let high = read(data, offset + 1);
    let bit = TILE_PIXELS - 1 - col;
    (((high >> bit) & 1) << 1) | ((low >> bit) & 1)
}

#[derive(Clone, Copy, Default)]
pub(super) struct Flip {
    pub(super) x: bool,
    pub(super) y: bool,
}

pub(super) fn mirror(index: usize, size: usize, flip: bool) -> usize {
    if flip { size - 1 - index } else { index }
}

pub(super) struct TileRef<'a> {
    pub(super) data: &'a [u8],
    pub(super) offset: usize,
    pub(super) flip: Flip,
}

fn draw_tile(image: &mut RgbaImage, (left, top): (usize, usize), tile: &TileRef, colors: &Colors) {
    for row in 0..TILE_PIXELS {
        let source_row = mirror(row, TILE_PIXELS, tile.flip.y);
        for col in 0..TILE_PIXELS {
            let source_col = mirror(col, TILE_PIXELS, tile.flip.x);
            let color = tile_color(tile.data, tile.offset, source_row, source_col);
            image.put(left + col, top + row, colors[usize::from(color)]);
        }
    }
}

pub(super) fn tile_sheet(banks: &[&[u8]], colors: &Colors) -> RgbaImage {
    let rows = TILE_COUNT / TILES_PER_ROW;
    let columns = banks.len() * TILES_PER_ROW;
    let mut image = RgbaImage::new(columns * TILE_PIXELS, rows * TILE_PIXELS);
    for (bank, data) in banks.iter().enumerate() {
        for index in 0..TILE_COUNT {
            let origin = (
                (bank * TILES_PER_ROW + index % TILES_PER_ROW) * TILE_PIXELS,
                (index / TILES_PER_ROW) * TILE_PIXELS,
            );
            let tile = TileRef {
                data,
                offset: index * TILE_BYTES,
                flip: Flip::default(),
            };
            draw_tile(&mut image, origin, &tile, colors);
        }
    }
    image
}

pub(super) fn tiles_image(memory: &[u8], colors: &Colors) -> RgbaImage {
    tile_sheet(&[vram(memory)], colors)
}

pub(super) struct TileInfo {
    pub(super) address: u16,
    pub(super) unsigned_id: Option<u8>,
    pub(super) signed_id: Option<i8>,
}

pub(super) fn tile_info(index: usize) -> TileInfo {
    let signed_id = index
        .checked_sub(SIGNED_FIRST_TILE)
        .and_then(|offset| u8::try_from(offset).ok())
        .map(|biased| biased.wrapping_sub(SIGNED_ID_BIAS).cast_signed());
    TileInfo {
        address: u16::try_from(TILE_DATA_BASE + index * TILE_BYTES).unwrap_or(u16::MAX),
        unsigned_id: u8::try_from(index).ok(),
        signed_id,
    }
}

fn tile_address(area: TileDataArea, id: u8) -> usize {
    match area {
        TileDataArea::Unsigned => TILE_DATA_BASE + usize::from(id) * TILE_BYTES,
        TileDataArea::Signed => {
            let biased = usize::from(id.wrapping_add(SIGNED_ID_BIAS));
            SIGNED_DATA_BASE + biased * TILE_BYTES
        }
    }
}

pub(super) struct CellInfo {
    pub(super) map_address: u16,
    pub(super) tile_id: u8,
    pub(super) tile_address: u16,
}

pub(super) fn map_cell(
    map: &[u8],
    regs: &Registers,
    layer: Layer,
    (column, row): (usize, usize),
) -> CellInfo {
    let info = layer_info(regs, layer);
    let map_addr = usize::from(info.map_base) + (row % MAP_CELLS) * MAP_CELLS + column % MAP_CELLS;
    let tile_id = read(map, map_addr - TILE_DATA_BASE);
    CellInfo {
        map_address: u16::try_from(map_addr).unwrap_or(u16::MAX),
        tile_id,
        tile_address: u16::try_from(tile_address(info.data_area, tile_id)).unwrap_or(u16::MAX),
    }
}

pub(super) fn cell_info(
    memory: &[u8],
    regs: &Registers,
    layer: Layer,
    cell: (usize, usize),
) -> CellInfo {
    map_cell(vram(memory), regs, layer, cell)
}

pub(super) fn map_image<'a>(
    tile_at: impl Fn((usize, usize)) -> (TileRef<'a>, &'a Colors),
) -> RgbaImage {
    let mut image = RgbaImage::new(MAP_PIXELS, MAP_PIXELS);
    for cell_y in 0..MAP_CELLS {
        for cell_x in 0..MAP_CELLS {
            let (tile, colors) = tile_at((cell_x, cell_y));
            let origin = (cell_x * TILE_PIXELS, cell_y * TILE_PIXELS);
            draw_tile(&mut image, origin, &tile, colors);
        }
    }
    image
}

pub(super) fn layer_image(memory: &[u8], regs: &Registers, layer: Layer) -> RgbaImage {
    let tiles = vram(memory);
    let colors = &map_shades(regs.bgp, &regs.shades.background);
    map_image(move |cell| {
        let cell = map_cell(tiles, regs, layer, cell);
        let tile = TileRef {
            data: tiles,
            offset: vram_offset(cell.tile_address),
            flip: Flip::default(),
        };
        (tile, colors)
    })
}
