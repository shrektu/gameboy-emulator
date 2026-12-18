use gb_core::audio::NullAudio;
use gb_core::video::{DMG_SHADES, SCREEN_HEIGHT, SCREEN_WIDTH, to_rgba8888};
use gb_core::{GameBoy, Model};
use gb_host::frame::RgbaVideoSink;
use gb_host::test_rom::{
    CGB_FLAG_NONE, CGB_FLAG_ONLY, RAM_SIZE_NONE, TYPE_ROM_ONLY, build_rom_with_cgb_flag,
};

use super::decode::{
    Layer, Registers, RgbaImage, cell_info, layer_image, tile_info, tiles_image, visible_regions,
};
use super::decode_cgb::{layer_image_cgb, tiles_image_cgb};
use super::sprite_decode::{
    SPRITE_COUNT, sprite_atlas, sprite_atlas_cgb, sprite_image, sprite_image_cgb, sprites,
};
use crate::debugger::DebugSnapshot;
use crate::session::Machine;

const ENTRY: usize = 0x0100;
const PROGRAM: usize = 0x0150;
const JP: u8 = 0xC3;
const LD_A: u8 = 0x3E;
const LD_ABS_A: u8 = 0xEA;
const JR: u8 = 0x18;
const SELF_LOOP: u8 = 0xFE;
const SAMPLE_RATE: u32 = 44_100;
const SETTLE_FRAMES: usize = 5;
const RGBA: usize = 4;
const MAP_LOW: u16 = 0x9800;
const MAP_HIGH: u16 = 0x9C00;
const MAP_CELLS: u16 = 32;
const OAM: u16 = 0xFE00;
const ADDR_LCDC: u16 = 0xFF40;
const ADDR_SCY: u16 = 0xFF42;
const ADDR_SCX: u16 = 0xFF43;
const ADDR_BGP: u16 = 0xFF47;
const ADDR_OBP0: u16 = 0xFF48;
const ADDR_OBP1: u16 = 0xFF49;
const ADDR_WY: u16 = 0xFF4A;
const ADDR_WX: u16 = 0xFF4B;
const TILE_ADDRS: [u16; 11] = [
    0x8010, 0x8020, 0x8030, 0x8040, 0x8050, 0x87F0, 0x8800, 0x8810, 0x8FF0, 0x9000, 0x97F0,
];
const MAP_IDS: [u8; 8] = [0x00, 0x01, 0x02, 0x03, 0x80, 0x81, 0xFF, 0x7F];
const WINDOW_LCDC: u8 = 0x80 | 0x20 | 0x01;
const MAP_BG_HIGH: u8 = 0x08;
const MAP_WINDOW_HIGH: u8 = 0x40;
const UNSIGNED_DATA: u8 = 0x10;
const OBJECTS_ON: u8 = 0x02;
const TALL_OBJECTS: u8 = 0x04;
const SCREEN_ON: u8 = 0x80;
const BGP_VALUE: u8 = 0x1B;
const OBP0_VALUE: u8 = 0xD2;
const OBP1_VALUE: u8 = 0xB4;
const OBJECT_TILE: u8 = 0x05;
const ATTR_X_FLIP: u8 = 0x20;
const ATTR_Y_FLIP: u8 = 0x40;
const ATTR_OBP1: u8 = 0x10;
const OBJECT_SPACING: u8 = 20;
const OBJECT_FIRST_X: u8 = 16;
const OBJECT_Y: u8 = 48;

struct Scene {
    lcdc: u8,
    scx: u8,
    scy: u8,
    wx: u8,
    wy: u8,
}

fn store(code: &mut Vec<u8>, addr: u16, value: u8) {
    let [low, high] = addr.to_le_bytes();
    code.extend([LD_A, value, LD_ABS_A, low, high]);
}

fn tile_byte(addr: u16, offset: u16) -> u8 {
    u8::try_from((u32::from(addr) * 37 + u32::from(offset) * 11 + 5) % 251).unwrap_or(0)
}

fn store_tiles(code: &mut Vec<u8>) {
    for addr in TILE_ADDRS {
        for offset in 0..16 {
            store(code, addr + offset, tile_byte(addr, offset));
        }
    }
}

fn store_maps(code: &mut Vec<u8>) {
    for (base, shift) in [(MAP_LOW, 0), (MAP_HIGH, 3)] {
        for row in 0..MAP_CELLS {
            for col in 0..MAP_CELLS {
                let pick = usize::from(col * 3 + row * 5 + shift) % MAP_IDS.len();
                store(code, base + row * MAP_CELLS + col, MAP_IDS[pick]);
            }
        }
    }
}

fn finish(code: Vec<u8>, cgb_flag: u8) -> Vec<u8> {
    let mut rom = build_rom_with_cgb_flag(TYPE_ROM_ONLY, RAM_SIZE_NONE, cgb_flag);
    let [low, high] = u16::try_from(PROGRAM).unwrap_or(0).to_le_bytes();
    rom[ENTRY..ENTRY + 3].copy_from_slice(&[JP, low, high]);
    rom[PROGRAM..PROGRAM + code.len()].copy_from_slice(&code);
    rom
}

fn run(rom: Vec<u8>) -> (Vec<u8>, Vec<u8>) {
    let mut gb: Machine = GameBoy::new(rom, vec![], SAMPLE_RATE).expect("valid rom");
    let mut sink = RgbaVideoSink::new();
    for _ in 0..SETTLE_FRAMES {
        sink.render_frame(&mut gb, &mut NullAudio);
    }
    (DebugSnapshot::capture(&gb).memory, sink.pixels().to_vec())
}

fn background_rom(scene: &Scene) -> Vec<u8> {
    let mut code = Vec::new();
    store(&mut code, ADDR_LCDC, 0);
    store_tiles(&mut code);
    store_maps(&mut code);
    store(&mut code, ADDR_BGP, BGP_VALUE);
    store(&mut code, ADDR_SCX, scene.scx);
    store(&mut code, ADDR_SCY, scene.scy);
    store(&mut code, ADDR_WX, scene.wx);
    store(&mut code, ADDR_WY, scene.wy);
    store(&mut code, ADDR_LCDC, scene.lcdc);
    code.extend([JR, SELF_LOOP]);
    finish(code, CGB_FLAG_NONE)
}

fn rendered(pixels: &[u8], x: usize, y: usize) -> [u8; RGBA] {
    let start = (y * SCREEN_WIDTH + x) * RGBA;
    pixels[start..start + RGBA].try_into().expect("four bytes")
}

fn has_variety(pixels: &[u8]) -> bool {
    pixels.chunks(RGBA).any(|pixel| pixel != &pixels[..RGBA])
}

fn composed(layers: (&RgbaImage, &RgbaImage), regs: &Registers, x: usize, y: usize) -> [u8; RGBA] {
    let (background, window) = layers;
    let (wx, wy) = (usize::from(regs.wx), usize::from(regs.wy));
    if wx <= 166 && y >= wy && x + 7 >= wx {
        window.pixel(x + 7 - wx, y - wy)
    } else {
        background.pixel(
            (x + usize::from(regs.scx)) % 256,
            (y + usize::from(regs.scy)) % 256,
        )
    }
}

#[test]
fn background_and_window_match_the_rendered_frame() {
    let both_maps = MAP_BG_HIGH | MAP_WINDOW_HIGH;
    let scenes = [
        Scene {
            lcdc: WINDOW_LCDC | UNSIGNED_DATA | MAP_WINDOW_HIGH,
            scx: 13,
            scy: 21,
            wx: 47,
            wy: 30,
        },
        Scene {
            lcdc: WINDOW_LCDC | MAP_BG_HIGH,
            scx: 250,
            scy: 240,
            wx: 7,
            wy: 0,
        },
        Scene {
            lcdc: WINDOW_LCDC | UNSIGNED_DATA | both_maps,
            scx: 0,
            scy: 7,
            wx: 3,
            wy: 100,
        },
    ];
    for scene in scenes {
        let (memory, pixels) = run(background_rom(&scene));
        assert!(has_variety(&pixels));
        let regs = Registers::read(&memory);
        assert_layers_match(&memory, &regs, &pixels, scene.lcdc);
    }
}

fn assert_layers_match(memory: &[u8], regs: &Registers, pixels: &[u8], lcdc: u8) {
    let background = layer_image(memory, regs, Layer::Background);
    let window = layer_image(memory, regs, Layer::Window);
    for y in 0..SCREEN_HEIGHT {
        for x in 0..SCREEN_WIDTH {
            let expected = composed((&background, &window), regs, x, y);
            assert_eq!(
                rendered(pixels, x, y),
                expected,
                "lcdc {lcdc:#x} at {x},{y}"
            );
        }
    }
}

fn sprite_rom(tall: bool) -> Vec<u8> {
    let attrs = [0, ATTR_X_FLIP, ATTR_Y_FLIP, ATTR_X_FLIP | ATTR_Y_FLIP];
    let mut code = Vec::new();
    store(&mut code, ADDR_LCDC, 0);
    store_tiles(&mut code);
    store(&mut code, ADDR_OBP0, OBP0_VALUE);
    store(&mut code, ADDR_OBP1, OBP1_VALUE);
    for (index, attr) in (0u8..).zip(attrs) {
        let base = OAM + u16::from(index) * 4;
        let x = OBJECT_FIRST_X + index * OBJECT_SPACING;
        for (addr, value) in (base..).zip([OBJECT_Y, x, OBJECT_TILE, attr | ATTR_OBP1]) {
            store(&mut code, addr, value);
        }
    }
    let size = if tall { TALL_OBJECTS } else { 0 };
    store(
        &mut code,
        ADDR_LCDC,
        SCREEN_ON | UNSIGNED_DATA | OBJECTS_ON | 0x01 | size,
    );
    code.extend([JR, SELF_LOOP]);
    finish(code, CGB_FLAG_NONE)
}

fn assert_sprites_match(memory: &[u8], regs: &Registers, pixels: &[u8], tall: bool) {
    let white = to_rgba8888(DMG_SHADES[0]);
    let mut expected = vec![white; SCREEN_WIDTH * SCREEN_HEIGHT];
    for sprite in sprites(memory).iter().take(4) {
        let image = sprite_image(memory, regs, sprite);
        assert_eq!(image.height, if tall { 16 } else { 8 });
        for y in 0..image.height {
            for x in 0..image.width {
                let pixel = image.pixel(x, y);
                let screen_x = usize::from(sprite.x) - 8 + x;
                let screen_y = usize::from(sprite.y) - 16 + y;
                if pixel[3] != 0 {
                    expected[screen_y * SCREEN_WIDTH + screen_x] = pixel;
                }
            }
        }
    }
    for y in 0..SCREEN_HEIGHT {
        for x in 0..SCREEN_WIDTH {
            assert_eq!(
                rendered(pixels, x, y),
                expected[y * SCREEN_WIDTH + x],
                "tall {tall} at {x},{y}"
            );
        }
    }
}

#[test]
fn sprites_match_the_rendered_frame() {
    for tall in [false, true] {
        let (memory, pixels) = run(sprite_rom(tall));
        assert!(has_variety(&pixels));
        let regs = Registers::read(&memory);
        assert_sprites_match(&memory, &regs, &pixels, tall);
        assert!(sprites(&memory)[0].on_screen(&regs));
        assert_follows_lcdc(memory, &regs);
    }
}

#[test]
fn compatibility_mode_pictures_match_the_rendered_frame() {
    let scene = Scene {
        lcdc: WINDOW_LCDC | UNSIGNED_DATA | MAP_WINDOW_HIGH,
        scx: 13,
        scy: 21,
        wx: 47,
        wy: 30,
    };
    let (snapshot, pixels) = run_color(background_rom(&scene), SETTLE_FRAMES);
    assert!(snapshot.video.is_compatibility() && !snapshot.video.is_color());
    let regs = Registers::read(&snapshot.memory).with_video(&snapshot.video);
    assert!(has_variety(&pixels));
    assert!(pixels.chunks(RGBA).any(|pixel| pixel[0] != pixel[2]));
    assert_layers_match(&snapshot.memory, &regs, &pixels, scene.lcdc);

    let (snapshot, pixels) = run_color(sprite_rom(false), SETTLE_FRAMES);
    let regs = Registers::read(&snapshot.memory).with_video(&snapshot.video);
    assert_sprites_match(&snapshot.memory, &regs, &pixels, false);
}

fn assert_follows_lcdc(mut memory: Vec<u8>, regs: &Registers) {
    assert!(!visible_regions(regs, Layer::Background).is_empty());
    for mask in [OBJECTS_ON, SCREEN_ON] {
        memory[usize::from(ADDR_LCDC)] &= !mask;
        let changed = Registers::read(&memory);
        assert!(!sprites(&memory)[0].on_screen(&changed));
    }
    let off = Registers::read(&memory);
    assert!(visible_regions(&off, Layer::Background).is_empty());
}

fn exercise(memory: &[u8]) {
    let regs = Registers::read(memory);
    let tiles = tiles_image(memory, &regs.shades.background);
    assert_eq!((tiles.width, tiles.height), (128, 192));
    assert_eq!(tiles.pixels.len(), 128 * 192 * RGBA);
    for layer in [Layer::Background, Layer::Window] {
        let image = layer_image(memory, &regs, layer);
        assert_eq!((image.width, image.height), (256, 256));
        assert_eq!(image.pixels.len(), 256 * 256 * RGBA);
        let _ = visible_regions(&regs, layer);
        let _ = cell_info(memory, &regs, layer, (31, 31));
    }
    assert_eq!(sprites(memory).len(), SPRITE_COUNT);
    let atlas = sprite_atlas(memory, &regs);
    assert_eq!((atlas.width, atlas.height), (64, 80));
    assert_eq!(atlas.pixels.len(), 64 * 80 * RGBA);
    assert_eq!(tile_info(383).signed_id, Some(127));
}

#[test]
fn arbitrary_memory_never_panics() {
    let zeros = vec![0x00; 0x1_0000];
    let ones = vec![0xFF; 0x1_0000];
    let pattern: Vec<u8> = (0..0x1_0000u32)
        .map(|n| u8::try_from((n * 7 + n / 251) % 256).unwrap_or(0))
        .collect();
    for memory in [zeros, ones, pattern] {
        exercise(&memory);
    }
    exercise(&[]);
    exercise(&[0x55; 0x9000]);
}

const ADDR_VBK: u16 = 0xFF4F;
const ADDR_BCPS: u16 = 0xFF68;
const ADDR_BCPD: u16 = 0xFF69;
const ADDR_OCPS: u16 = 0xFF6A;
const ADDR_OCPD: u16 = 0xFF6B;
const AUTO_INCREMENT: u8 = 0x80;
const PALETTE_RAM_BYTES: u16 = 64;
const ATTR_PICKS: [u8; 8] = [0x00, 0x09, 0x22, 0x43, 0x6C, 0x85, 0x17, 0xFE];
const BANK_BIT: u8 = 0x08;
const ACID_ROM: &str = "../../test-roms/game-boy-test-roms/cgb-acid2/cgb-acid2.gbc";
const ACID_FRAMES: usize = 120;
const ACID_STABLE_ROWS: std::ops::Range<usize> = 7..40;
const OBJECT_ATTRS: [u8; 4] = [
    0x01,
    ATTR_X_FLIP | BANK_BIT | 0x03,
    ATTR_Y_FLIP | 0x05,
    0x67 | BANK_BIT,
];

fn color_byte(index: u16, salt: u16) -> u8 {
    u8::try_from((index * 37 + salt * 11 + 5) % 256).unwrap_or(0)
}

fn store_palettes(code: &mut Vec<u8>) {
    for (index_addr, data_addr, salt) in [(ADDR_BCPS, ADDR_BCPD, 1), (ADDR_OCPS, ADDR_OCPD, 2)] {
        store(code, index_addr, AUTO_INCREMENT);
        for index in 0..PALETTE_RAM_BYTES {
            store(code, data_addr, color_byte(index, salt));
        }
    }
}

fn store_color_tiles(code: &mut Vec<u8>) {
    for bank in 0..2u8 {
        store(code, ADDR_VBK, bank);
        for addr in TILE_ADDRS {
            for offset in 0..16 {
                store(
                    code,
                    addr + offset,
                    tile_byte(addr + u16::from(bank) * 0x111, offset),
                );
            }
        }
    }
}

fn store_color_maps(code: &mut Vec<u8>) {
    for bank in [1u8, 0] {
        store(code, ADDR_VBK, bank);
        for (base, shift) in [(MAP_LOW, 0), (MAP_HIGH, 3)] {
            for row in 0..MAP_CELLS {
                for col in 0..MAP_CELLS {
                    let pick = usize::from(col * 3 + row * 5 + shift);
                    let value = if bank == 0 {
                        MAP_IDS[pick % MAP_IDS.len()]
                    } else {
                        ATTR_PICKS[(pick / 2) % ATTR_PICKS.len()]
                    };
                    store(code, base + row * MAP_CELLS + col, value);
                }
            }
        }
    }
}

fn color_rom(scene: &Scene, objects: bool) -> Vec<u8> {
    let mut code = Vec::new();
    store(&mut code, ADDR_LCDC, 0);
    store_color_tiles(&mut code);
    store_color_maps(&mut code);
    store(&mut code, ADDR_VBK, 0);
    store_palettes(&mut code);
    store(&mut code, ADDR_SCX, scene.scx);
    store(&mut code, ADDR_SCY, scene.scy);
    store(&mut code, ADDR_WX, scene.wx);
    store(&mut code, ADDR_WY, scene.wy);
    if objects {
        for (index, attr) in (0u8..).zip(OBJECT_ATTRS) {
            let base = OAM + u16::from(index) * 4;
            let x = OBJECT_FIRST_X + index * OBJECT_SPACING;
            for (addr, value) in (base..).zip([OBJECT_Y, x, OBJECT_TILE, attr]) {
                store(&mut code, addr, value);
            }
        }
    }
    store(&mut code, ADDR_LCDC, scene.lcdc);
    code.extend([JR, SELF_LOOP]);
    finish(code, CGB_FLAG_ONLY)
}

fn run_color(rom: Vec<u8>, frames: usize) -> (DebugSnapshot, Vec<u8>) {
    let mut gb: Machine =
        GameBoy::with_model(rom, vec![], SAMPLE_RATE, Model::Cgb).expect("valid rom");
    let mut sink = RgbaVideoSink::new();
    for _ in 0..frames {
        sink.render_frame(&mut gb, &mut NullAudio);
    }
    (DebugSnapshot::capture(&gb), sink.pixels().to_vec())
}

#[test]
fn color_background_and_window_match_the_rendered_frame() {
    let scenes = [
        Scene {
            lcdc: WINDOW_LCDC | UNSIGNED_DATA | MAP_WINDOW_HIGH,
            scx: 13,
            scy: 21,
            wx: 47,
            wy: 30,
        },
        Scene {
            lcdc: WINDOW_LCDC | MAP_BG_HIGH,
            scx: 250,
            scy: 240,
            wx: 7,
            wy: 0,
        },
    ];
    for scene in scenes {
        let (snapshot, pixels) = run_color(color_rom(&scene, false), SETTLE_FRAMES);
        assert!(snapshot.video.is_color());
        assert!(has_variety(&pixels));
        let regs = Registers::read(&snapshot.memory).with_video(&snapshot.video);
        let background = layer_image_cgb(&snapshot.video, &regs, Layer::Background);
        let window = layer_image_cgb(&snapshot.video, &regs, Layer::Window);
        for y in 0..SCREEN_HEIGHT {
            for x in 0..SCREEN_WIDTH {
                let expected = composed((&background, &window), &regs, x, y);
                assert_eq!(
                    rendered(&pixels, x, y),
                    expected,
                    "lcdc {:#x} at {x},{y}",
                    scene.lcdc
                );
            }
        }
    }
}

#[test]
fn color_sprites_match_the_rendered_frame() {
    for tall in [false, true] {
        let size = if tall { TALL_OBJECTS } else { 0 };
        let scene = Scene {
            lcdc: SCREEN_ON | UNSIGNED_DATA | OBJECTS_ON | size,
            scx: 0,
            scy: 0,
            wx: 0,
            wy: 0,
        };
        let (snapshot, pixels) = run_color(color_rom(&scene, true), SETTLE_FRAMES);
        let regs = Registers::read(&snapshot.memory).with_video(&snapshot.video);
        let backdrop = layer_image_cgb(&snapshot.video, &regs, Layer::Background);
        let mut expected: Vec<[u8; RGBA]> = (0..SCREEN_HEIGHT * SCREEN_WIDTH)
            .map(|at| backdrop.pixel(at % SCREEN_WIDTH, at / SCREEN_WIDTH))
            .collect();
        let backdrop_only = expected.clone();
        for sprite in sprites(&snapshot.memory).iter().take(OBJECT_ATTRS.len()) {
            let image = sprite_image_cgb(&snapshot.video, &regs, sprite);
            for y in 0..image.height {
                for x in 0..image.width {
                    let pixel = image.pixel(x, y);
                    if pixel[3] != 0 {
                        let at = (usize::from(sprite.y) - 16 + y) * SCREEN_WIDTH
                            + usize::from(sprite.x)
                            - 8
                            + x;
                        expected[at] = pixel;
                    }
                }
            }
        }
        assert_ne!(expected, backdrop_only);
        for y in 0..SCREEN_HEIGHT {
            for x in 0..SCREEN_WIDTH {
                assert_eq!(
                    rendered(&pixels, x, y),
                    expected[y * SCREEN_WIDTH + x],
                    "tall {tall} at {x},{y}"
                );
            }
        }
        let atlas = sprite_atlas_cgb(&snapshot.memory, &regs, &snapshot.video);
        assert_eq!((atlas.width, atlas.height), (64, 80));
    }
}

#[test]
fn cgb_acid2_tiles_show_bank_one_and_the_stable_rows_agree() {
    let rom = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(ACID_ROM))
        .expect("run scripts/fetch-test-roms.sh");
    let (snapshot, pixels) = run_color(rom, ACID_FRAMES);
    let regs = Registers::read(&snapshot.memory).with_video(&snapshot.video);
    let tiles = tiles_image_cgb(&snapshot.video, &regs.shades.background);
    assert_eq!((tiles.width, tiles.height), (256, 192));
    let bank_one_differs = (0..384).any(|index| {
        let (column, row) = ((index % 16) * 8, (index / 16) * 8);
        (0..8).any(|y| {
            (0..8)
                .any(|x| tiles.pixel(column + x, row + y) != tiles.pixel(128 + column + x, row + y))
        })
    });
    assert!(bank_one_differs);
    let background = layer_image_cgb(&snapshot.video, &regs, Layer::Background);
    let window = layer_image_cgb(&snapshot.video, &regs, Layer::Window);
    for y in ACID_STABLE_ROWS {
        for x in 0..SCREEN_WIDTH {
            let expected = composed((&background, &window), &regs, x, y);
            assert_eq!(rendered(&pixels, x, y), expected, "at {x},{y}");
        }
    }
}
