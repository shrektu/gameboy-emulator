use super::decode::{
    Registers, RgbaImage, SPRITE_SHORT_HEIGHT, SPRITE_TALL_HEIGHT, TILE_BYTES, TILE_DATA_BASE,
    TILE_PIXELS, read, shade_rgba, tile_color,
};

pub(super) const SPRITE_COUNT: usize = 40;
pub(super) const SPRITE_WIDTH: usize = TILE_PIXELS;
const SPRITE_ATLAS_COLUMNS: usize = 8;

const OAM_BASE: usize = 0xFE00;
const OAM_ENTRY_BYTES: usize = 4;
const TALL_TILE_MASK: u8 = 0xFE;
const TALL_TILE_BOTTOM: u8 = 0x01;
const OBJ_Y_OFFSET: usize = 16;
const OBJ_MAX_Y: usize = 160;
const OBJ_MAX_X: usize = 168;

const ATTR_BEHIND_BG: u8 = 0x80;
const ATTR_Y_FLIP: u8 = 0x40;
const ATTR_X_FLIP: u8 = 0x20;
const ATTR_PALETTE_1: u8 = 0x10;

#[derive(Clone, Copy)]
pub(super) struct Sprite {
    pub(super) index: usize,
    pub(super) y: u8,
    pub(super) x: u8,
    pub(super) tile: u8,
    pub(super) attr: u8,
}

impl Sprite {
    pub(super) fn behind_background(&self) -> bool {
        self.attr & ATTR_BEHIND_BG != 0
    }

    pub(super) fn y_flip(&self) -> bool {
        self.attr & ATTR_Y_FLIP != 0
    }

    pub(super) fn x_flip(&self) -> bool {
        self.attr & ATTR_X_FLIP != 0
    }

    pub(super) fn uses_obp1(&self) -> bool {
        self.attr & ATTR_PALETTE_1 != 0
    }

    pub(super) fn on_screen(&self, regs: &Registers) -> bool {
        if !regs.lcd_on() || !regs.objects_enabled() {
            return false;
        }
        let height = regs.sprite_height();
        let y = usize::from(self.y);
        let x = usize::from(self.x);
        y + height > OBJ_Y_OFFSET && y < OBJ_MAX_Y && x > 0 && x < OBJ_MAX_X
    }
}

pub(super) fn sprites(memory: &[u8]) -> Vec<Sprite> {
    (0..SPRITE_COUNT)
        .map(|index| {
            let base = OAM_BASE + index * OAM_ENTRY_BYTES;
            Sprite {
                index,
                y: read(memory, base),
                x: read(memory, base + 1),
                tile: read(memory, base + 2),
                attr: read(memory, base + 3),
            }
        })
        .collect()
}

fn sprite_tile_row(sprite: &Sprite, height: usize, image_row: usize) -> (usize, usize) {
    let row = if sprite.y_flip() {
        height - 1 - image_row
    } else {
        image_row
    };
    let (tile, tile_row) = if height == SPRITE_SHORT_HEIGHT {
        (sprite.tile, row)
    } else if row < TILE_PIXELS {
        (sprite.tile & TALL_TILE_MASK, row)
    } else {
        (sprite.tile | TALL_TILE_BOTTOM, row - TILE_PIXELS)
    };
    (TILE_DATA_BASE + usize::from(tile) * TILE_BYTES, tile_row)
}

pub(super) fn sprite_image(memory: &[u8], regs: &Registers, sprite: &Sprite) -> RgbaImage {
    let height = regs.sprite_height();
    let palette = if sprite.uses_obp1() {
        regs.obp1
    } else {
        regs.obp0
    };
    let mut image = RgbaImage::new(SPRITE_WIDTH, height);
    for image_row in 0..height {
        let (tile_addr, tile_row) = sprite_tile_row(sprite, height, image_row);
        for image_col in 0..SPRITE_WIDTH {
            let col = if sprite.x_flip() {
                SPRITE_WIDTH - 1 - image_col
            } else {
                image_col
            };
            let color = tile_color(memory, tile_addr, tile_row, col);
            if color != 0 {
                image.put(image_col, image_row, shade_rgba(palette, color));
            }
        }
    }
    image
}

pub(super) fn sprite_atlas_origin(index: usize) -> (usize, usize) {
    (
        (index % SPRITE_ATLAS_COLUMNS) * SPRITE_WIDTH,
        (index / SPRITE_ATLAS_COLUMNS) * SPRITE_TALL_HEIGHT,
    )
}

pub(super) fn sprite_atlas(memory: &[u8], regs: &Registers) -> RgbaImage {
    let rows = SPRITE_COUNT.div_ceil(SPRITE_ATLAS_COLUMNS);
    let mut atlas = RgbaImage::new(
        SPRITE_ATLAS_COLUMNS * SPRITE_WIDTH,
        rows * SPRITE_TALL_HEIGHT,
    );
    for sprite in sprites(memory) {
        let image = sprite_image(memory, regs, &sprite);
        let (left, top) = sprite_atlas_origin(sprite.index);
        for y in 0..image.height {
            for x in 0..image.width {
                atlas.put(left + x, top + y, image.pixel(x, y));
            }
        }
    }
    atlas
}
