use super::decode::{
    Colors, Flip, Registers, RgbaImage, SPRITE_SHORT_HEIGHT, SPRITE_TALL_HEIGHT, TILE_BYTES,
    TILE_PIXELS, map_shades, mirror, read, tile_color, vram,
};
use super::decode_cgb::{TileAttributes, palette_colors};
use crate::debugger::VideoSnapshot;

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

    pub(super) fn flip(&self) -> Flip {
        Flip {
            x: self.attr & ATTR_X_FLIP != 0,
            y: self.attr & ATTR_Y_FLIP != 0,
        }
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
    let row = mirror(image_row, height, sprite.flip().y);
    let (tile, tile_row) = if height == SPRITE_SHORT_HEIGHT {
        (sprite.tile, row)
    } else if row < TILE_PIXELS {
        (sprite.tile & TALL_TILE_MASK, row)
    } else {
        (sprite.tile | TALL_TILE_BOTTOM, row - TILE_PIXELS)
    };
    (usize::from(tile) * TILE_BYTES, tile_row)
}

fn sprite_pixels(sprite: &Sprite, regs: &Registers, tiles: &[u8], colors: &Colors) -> RgbaImage {
    let height = regs.sprite_height();
    let flip_x = sprite.flip().x;
    let mut image = RgbaImage::new(SPRITE_WIDTH, height);
    for image_row in 0..height {
        let (tile_offset, tile_row) = sprite_tile_row(sprite, height, image_row);
        for image_col in 0..SPRITE_WIDTH {
            let col = mirror(image_col, SPRITE_WIDTH, flip_x);
            let color = tile_color(tiles, tile_offset, tile_row, col);
            if color != 0 {
                image.put(image_col, image_row, colors[usize::from(color)]);
            }
        }
    }
    image
}

pub(super) fn sprite_image(memory: &[u8], regs: &Registers, sprite: &Sprite) -> RgbaImage {
    let obp1 = sprite.uses_obp1();
    let palette = if obp1 { regs.obp1 } else { regs.obp0 };
    let colors = map_shades(palette, &regs.shades.objects[usize::from(obp1)]);
    sprite_pixels(sprite, regs, vram(memory), &colors)
}

pub(super) fn sprite_image_cgb(
    video: &VideoSnapshot,
    regs: &Registers,
    sprite: &Sprite,
) -> RgbaImage {
    let attributes = TileAttributes::from_byte(sprite.attr);
    let colors = palette_colors(&video.obj_palette, attributes.palette);
    sprite_pixels(sprite, regs, &video.vram[attributes.bank], &colors)
}

pub(super) fn sprite_atlas_origin(index: usize) -> (usize, usize) {
    (
        (index % SPRITE_ATLAS_COLUMNS) * SPRITE_WIDTH,
        (index / SPRITE_ATLAS_COLUMNS) * SPRITE_TALL_HEIGHT,
    )
}

fn atlas_of(image_of: impl Fn(&Sprite) -> RgbaImage, memory: &[u8]) -> RgbaImage {
    let rows = SPRITE_COUNT.div_ceil(SPRITE_ATLAS_COLUMNS);
    let mut atlas = RgbaImage::new(
        SPRITE_ATLAS_COLUMNS * SPRITE_WIDTH,
        rows * SPRITE_TALL_HEIGHT,
    );
    for sprite in sprites(memory) {
        let image = image_of(&sprite);
        let (left, top) = sprite_atlas_origin(sprite.index);
        for y in 0..image.height {
            for x in 0..image.width {
                atlas.put(left + x, top + y, image.pixel(x, y));
            }
        }
    }
    atlas
}

pub(super) fn sprite_atlas(memory: &[u8], regs: &Registers) -> RgbaImage {
    atlas_of(|sprite| sprite_image(memory, regs, sprite), memory)
}

pub(super) fn sprite_atlas_cgb(
    memory: &[u8],
    regs: &Registers,
    video: &VideoSnapshot,
) -> RgbaImage {
    atlas_of(|sprite| sprite_image_cgb(video, regs, sprite), memory)
}
