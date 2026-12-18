use super::palette::{COLORS_PER_PALETTE, ColorPalette};
use super::{
    LCDC_BG_ENABLE_BIT, LCDC_BG_MAP_BIT, LCDC_OBJ_ENABLE_BIT, LCDC_TILE_DATA_BIT,
    LCDC_WINDOW_MAP_BIT, OBJ_HEIGHT_8, OBJ_Y_OFFSET, OamObject, Ppu, RENDER_VRAM_BANK, TILE_SIZE,
};
use crate::video::{DMG_SHADES, Pixel, SCREEN_WIDTH};

const VRAM_TILE_MAP_LOW: usize = 0x1800;
const VRAM_TILE_MAP_HIGH: usize = 0x1C00;
const VRAM_SIGNED_TILE_DATA_BASE: usize = 0x0800;
const SIGNED_TILE_ID_BIAS: u8 = 0x80;
pub(super) const TILE_MAP_WIDTH: usize = 32;
const TILE_BYTES: usize = 16;
const TILE_ROW_BYTES: usize = 2;
const WINDOW_X_OFFSET: u8 = 7;
const OBJ_X_OFFSET: usize = 8;
const TALL_OBJ_TOP_TILE_MASK: u8 = 0xFE;
const TALL_OBJ_BOTTOM_TILE_BIT: u8 = 0x01;

pub(super) const ATTR_PRIORITY_BIT: u8 = 0x80;
pub(super) const ATTR_Y_FLIP_BIT: u8 = 0x40;
pub(super) const ATTR_X_FLIP_BIT: u8 = 0x20;
const OAM_ATTR_PALETTE_BIT: u8 = 0x10;
const OBJ_PALETTE_COUNT: usize = 2;

pub(super) const TRANSPARENT_COLOR: u8 = 0;
const PALETTE_BITS_PER_COLOR: u8 = 2;
const PALETTE_SHADE_MASK: u8 = 0x03;

type ShadeTable = [Pixel; COLORS_PER_PALETTE];

#[derive(Copy, Clone)]
struct MonochromePalettes {
    background: ShadeTable,
    objects: [ShadeTable; OBJ_PALETTE_COUNT],
}

#[derive(Copy, Clone)]
pub(super) struct ObjectPixel {
    pub(super) x: u8,
    pub(super) pixel: Pixel,
    pub(super) behind_bg: bool,
}

#[derive(Copy, Clone)]
pub(super) struct TileMapSpan {
    pub(super) map_base: usize,
    pub(super) start_x: usize,
    pub(super) first_map_x: u8,
    pub(super) map_y: u8,
}

impl Ppu {
    pub(super) fn render_scanline(&mut self) {
        if self.state.cgb_mode {
            self.render_scanline_cgb();
            return;
        }
        let palettes = self.monochrome_palettes();
        let mut bg_colors = [TRANSPARENT_COLOR; SCREEN_WIDTH];
        let blank = self.shade_pixel(&self.state.bg_palette, 0, 0);
        self.state.line_buffer.fill(blank);
        if self.lcdc_flag(LCDC_BG_ENABLE_BIT) {
            self.render_bg(&mut bg_colors, &palettes.background);
            self.render_window(&mut bg_colors, &palettes.background);
        }
        if self.lcdc_flag(LCDC_OBJ_ENABLE_BIT) {
            self.render_objects(&bg_colors, &palettes.objects);
        }
    }

    fn monochrome_palettes(&self) -> MonochromePalettes {
        MonochromePalettes {
            background: self.shade_table(self.state.bgp, &self.state.bg_palette, 0),
            objects: [
                self.shade_table(self.state.obp0, &self.state.obj_palette, 0),
                self.shade_table(self.state.obp1, &self.state.obj_palette, 1),
            ],
        }
    }

    fn shade_table(&self, register: u8, source: &ColorPalette, palette: u8) -> ShadeTable {
        core::array::from_fn(|color| {
            let shift = color * usize::from(PALETTE_BITS_PER_COLOR);
            let shade = (register >> shift) & PALETTE_SHADE_MASK;
            self.shade_pixel(source, palette, shade)
        })
    }

    fn shade_pixel(&self, source: &ColorPalette, palette: u8, shade: u8) -> Pixel {
        if self.state.compat_mode {
            source.color(palette, shade)
        } else {
            DMG_SHADES[usize::from(shade)]
        }
    }

    fn render_bg(&mut self, bg_colors: &mut [u8; SCREEN_WIDTH], palette: &ShadeTable) {
        let span = self.bg_span();
        self.render_tile_map_span(bg_colors, span, palette);
    }

    pub(super) fn bg_span(&self) -> TileMapSpan {
        TileMapSpan {
            map_base: self.tile_map_base(LCDC_BG_MAP_BIT),
            start_x: 0,
            first_map_x: self.state.scx,
            map_y: self.state.ly.wrapping_add(self.state.scy),
        }
    }

    pub(super) fn window_span(&self) -> Option<TileMapSpan> {
        self.is_window_visible_on_line().then(|| TileMapSpan {
            map_base: self.tile_map_base(LCDC_WINDOW_MAP_BIT),
            start_x: usize::from(self.state.wx.saturating_sub(WINDOW_X_OFFSET)),
            first_map_x: WINDOW_X_OFFSET.saturating_sub(self.state.wx),
            map_y: self.state.window_line,
        })
    }

    fn render_window(&mut self, bg_colors: &mut [u8; SCREEN_WIDTH], palette: &ShadeTable) {
        if let Some(span) = self.window_span() {
            self.render_tile_map_span(bg_colors, span, palette);
        }
    }

    fn render_tile_map_span(
        &mut self,
        bg_colors: &mut [u8; SCREEN_WIDTH],
        span: TileMapSpan,
        palette: &ShadeTable,
    ) {
        let mut map_x = span.first_map_x;
        for (screen_x, bg_color) in bg_colors.iter_mut().enumerate().skip(span.start_x) {
            let color = self.tile_map_color(span.map_base, map_x, span.map_y);
            *bg_color = color;
            self.state.line_buffer[screen_x] = palette[usize::from(color)];
            map_x = map_x.wrapping_add(1);
        }
    }

    pub(super) fn tile_map_base(&self, map_bit: u8) -> usize {
        if self.lcdc_flag(map_bit) {
            VRAM_TILE_MAP_HIGH
        } else {
            VRAM_TILE_MAP_LOW
        }
    }

    fn tile_map_color(&self, map_base: usize, map_x: u8, map_y: u8) -> u8 {
        let tile_row = usize::from(map_y / TILE_SIZE) * TILE_MAP_WIDTH;
        let tile_col = usize::from(map_x / TILE_SIZE);
        let tile_id = self.vram[RENDER_VRAM_BANK][map_base + tile_row + tile_col];
        let tile_addr = self.bg_win_tile_addr(tile_id);
        self.read_tile_color(
            RENDER_VRAM_BANK,
            tile_addr,
            map_y % TILE_SIZE,
            map_x % TILE_SIZE,
        )
    }

    fn render_objects(
        &mut self,
        bg_colors: &[u8; SCREEN_WIDTH],
        palettes: &[ShadeTable; OBJ_PALETTE_COUNT],
    ) {
        let height = self.obj_height();
        let bg_enabled = self.lcdc_flag(LCDC_BG_ENABLE_BIT);
        let mut winners: [Option<ObjectPixel>; SCREEN_WIDTH] = [None; SCREEN_WIDTH];

        for &obj in self.visible_objects() {
            let (tile_addr, row) = self.object_tile_and_row(obj, height);
            let palette = &palettes[usize::from((obj.attr & OAM_ATTR_PALETTE_BIT) != 0)];
            let behind_bg = (obj.attr & ATTR_PRIORITY_BIT) != 0;

            for (screen_x, tile_col) in object_columns(obj) {
                let color = self.read_tile_color(RENDER_VRAM_BANK, tile_addr, row, tile_col);
                if color == TRANSPARENT_COLOR
                    || winners[screen_x].is_some_and(|winner| obj.x >= winner.x)
                {
                    continue;
                }
                winners[screen_x] = Some(ObjectPixel {
                    x: obj.x,
                    pixel: palette[usize::from(color)],
                    behind_bg,
                });
            }
        }

        for (screen_x, winner) in winners.iter().enumerate() {
            if let Some(winner) = winner
                && !(bg_enabled && winner.behind_bg && bg_colors[screen_x] != TRANSPARENT_COLOR)
            {
                self.state.line_buffer[screen_x] = winner.pixel;
            }
        }
    }

    pub(super) fn object_tile_and_row(&self, obj: OamObject, height: u8) -> (usize, u8) {
        let mut row = self.state.ly.wrapping_add(OBJ_Y_OFFSET).wrapping_sub(obj.y) & (height - 1);
        if (obj.attr & ATTR_Y_FLIP_BIT) != 0 {
            row = (height - 1) - row;
        }
        let tile = if height == OBJ_HEIGHT_8 {
            obj.tile
        } else if row < TILE_SIZE {
            obj.tile & TALL_OBJ_TOP_TILE_MASK
        } else {
            row -= TILE_SIZE;
            obj.tile | TALL_OBJ_BOTTOM_TILE_BIT
        };
        (usize::from(tile) * TILE_BYTES, row)
    }

    pub(super) fn bg_win_tile_addr(&self, tile_id: u8) -> usize {
        if self.lcdc_flag(LCDC_TILE_DATA_BIT) {
            usize::from(tile_id) * TILE_BYTES
        } else {
            VRAM_SIGNED_TILE_DATA_BASE
                + usize::from(tile_id.wrapping_add(SIGNED_TILE_ID_BIAS)) * TILE_BYTES
        }
    }

    pub(super) fn read_tile_color(&self, bank: usize, tile_addr: usize, row: u8, col: u8) -> u8 {
        let offset = tile_addr + usize::from(row) * TILE_ROW_BYTES;
        let vram = self.vram_bank_data(bank);
        let lo = vram[offset];
        let hi = vram[offset + 1];
        let bit = TILE_SIZE - 1 - col;
        (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1)
    }
}

pub(super) fn object_columns(obj: OamObject) -> impl Iterator<Item = (usize, u8)> {
    let x_flip = (obj.attr & ATTR_X_FLIP_BIT) != 0;
    (0..TILE_SIZE).filter_map(move |col| {
        let screen_x = (usize::from(obj.x) + usize::from(col))
            .checked_sub(OBJ_X_OFFSET)
            .filter(|&x| x < SCREEN_WIDTH)?;
        Some((screen_x, flip_if(col, x_flip)))
    })
}

pub(super) fn flip_if(value: u8, flip: bool) -> u8 {
    if flip { TILE_SIZE - 1 - value } else { value }
}
