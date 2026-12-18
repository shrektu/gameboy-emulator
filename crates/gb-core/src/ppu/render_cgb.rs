use super::render::{
    ATTR_PRIORITY_BIT, ATTR_X_FLIP_BIT, ATTR_Y_FLIP_BIT, ObjectPixel, TILE_MAP_WIDTH,
    TRANSPARENT_COLOR, TileMapSpan, flip_if, object_columns,
};
use super::{LCDC_BG_ENABLE_BIT, LCDC_OBJ_ENABLE_BIT, Ppu, TILE_SIZE};
use crate::video::SCREEN_WIDTH;

const ATTR_PALETTE_MASK: u8 = 0x07;
const ATTR_BANK_BIT: u8 = 0x08;
const TILE_MAP_ID_BANK: usize = 0;
const TILE_MAP_ATTR_BANK: usize = 1;

#[derive(Copy, Clone, Default)]
struct BgSample {
    color: u8,
    priority: bool,
}

impl Ppu {
    pub(super) fn render_scanline_cgb(&mut self) {
        let mut bg = [BgSample::default(); SCREEN_WIDTH];
        let bg_span = self.bg_span();
        self.render_tile_map_span_cgb(&mut bg, bg_span);
        if let Some(window_span) = self.window_span() {
            self.render_tile_map_span_cgb(&mut bg, window_span);
        }
        if self.lcdc_flag(LCDC_OBJ_ENABLE_BIT) {
            self.render_objects_cgb(&bg);
        }
    }

    fn render_tile_map_span_cgb(&mut self, bg: &mut [BgSample; SCREEN_WIDTH], span: TileMapSpan) {
        let mut map_x = span.first_map_x;
        for (screen_x, sample) in bg.iter_mut().enumerate().skip(span.start_x) {
            let (color, attr) = self.tile_map_color_cgb(span.map_base, map_x, span.map_y);
            *sample = BgSample {
                color,
                priority: (attr & ATTR_PRIORITY_BIT) != 0,
            };
            self.state.line_buffer[screen_x] =
                self.state.bg_palette.color(attr & ATTR_PALETTE_MASK, color);
            map_x = map_x.wrapping_add(1);
        }
    }

    fn tile_map_color_cgb(&self, map_base: usize, map_x: u8, map_y: u8) -> (u8, u8) {
        let tile_row = usize::from(map_y / TILE_SIZE) * TILE_MAP_WIDTH;
        let index = map_base + tile_row + usize::from(map_x / TILE_SIZE);
        let tile_id = self.vram_bank_data(TILE_MAP_ID_BANK)[index];
        let attr = self.vram_bank_data(TILE_MAP_ATTR_BANK)[index];
        let row = flip_if(map_y % TILE_SIZE, (attr & ATTR_Y_FLIP_BIT) != 0);
        let col = flip_if(map_x % TILE_SIZE, (attr & ATTR_X_FLIP_BIT) != 0);
        let tile_addr = self.bg_win_tile_addr(tile_id);
        (
            self.read_tile_color(tile_bank(attr), tile_addr, row, col),
            attr,
        )
    }

    fn render_objects_cgb(&mut self, bg: &[BgSample; SCREEN_WIDTH]) {
        let height = self.obj_height();
        let master_priority = self.lcdc_flag(LCDC_BG_ENABLE_BIT);
        let mut winners: [Option<ObjectPixel>; SCREEN_WIDTH] = [None; SCREEN_WIDTH];

        for &obj in self.visible_objects() {
            let (tile_addr, row) = self.object_tile_and_row(obj, height);
            let bank = tile_bank(obj.attr);
            let palette = obj.attr & ATTR_PALETTE_MASK;
            let behind_bg = (obj.attr & ATTR_PRIORITY_BIT) != 0;

            for (screen_x, tile_col) in object_columns(obj) {
                let color = self.read_tile_color(bank, tile_addr, row, tile_col);
                if color == TRANSPARENT_COLOR
                    || winners[screen_x].is_some_and(|winner| self.keeps_winner(winner, obj.x))
                {
                    continue;
                }
                winners[screen_x] = Some(ObjectPixel {
                    x: obj.x,
                    pixel: self.state.obj_palette.color(palette, color),
                    behind_bg,
                });
            }
        }

        for (screen_x, winner) in winners.iter().enumerate() {
            if let Some(winner) = winner
                && !bg_covers_object(bg[screen_x], master_priority, winner)
            {
                self.state.line_buffer[screen_x] = winner.pixel;
            }
        }
    }

    fn keeps_winner(&self, winner: ObjectPixel, x: u8) -> bool {
        !self.state.object_priority_by_x || x >= winner.x
    }
}

fn bg_covers_object(bg: BgSample, master_priority: bool, object: &ObjectPixel) -> bool {
    bg.color != TRANSPARENT_COLOR && master_priority && (bg.priority || object.behind_bg)
}

fn tile_bank(attr: u8) -> usize {
    usize::from((attr & ATTR_BANK_BIT) != 0)
}
