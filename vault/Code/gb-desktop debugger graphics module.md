---
tags: [code, gb-desktop, debugger, ui, ppu]
updated: 2026-12-18
---

# gb-desktop debugger graphics module

Part of [[Home]]; see [[gb-desktop debugger overview]]. Directory: `apps/gb-desktop/src/debugger/graphics/`. Added in
M9, PR 3 of 3 ([[Roadmap]]). How to use it: [[Using the debugger]].

## Files

| File | Lines | Note |
| --- | --- | --- |
| `decode.rs` | 350 | pure decoding: registers, tiles, background and window maps, visible regions |
| `decode_cgb.rs` | 176 | pure decoding on the Color model: tile attributes, palettes from palette RAM, tiles of both banks, maps with attributes |
| `sprite_decode.rs` | 177 | pure decoding: the 40 OAM entries, a sprite image, the sprite atlas, each also for the Color |
| `texture.rs` | 62 | `TextureSlot`: one texture per sub-view, rebuilt only when needed |
| `paint.rs` | 50 | the `Frame` handed to the views, texture painting, hover position |
| `tiles_view.rs`, `layer_view.rs`, `sprites_view.rs` | 220, 136, 134 | the egui painting of the sub-views |
| `view.rs` | 84 | `GraphicsView`: sub-view and zoom selectors, the note about the snapshot |
| `mod.rs` | 13 | module list |
| `tests.rs` | 513 | six tests ([[Test suites]]) |

## Decoding

`decode.rs` and `sprite_decode.rs` take the 64 KiB slice of a `DebugSnapshot` ([[gb-desktop debugger overview]]) and
return `RgbaImage` values and plain structs; they use no egui. Every read goes through a function that returns 0xFF
outside the slice, so any memory content, even a short slice, gives images of the right size and no panic.

- Registers: LCDC, SCX, SCY, BGP, OBP0, OBP1, WX and WY are read from 0xFF40 and up in the snapshot, so they are the
  values at the moment of the snapshot.
- Tiles: 384 tiles from 0x8000, 16 per row, coloured with a palette byte (Plain is 0xE4, colours 0 to 3 as the four
  shades). `tile_info` gives the address and the tile id in both addressing modes where one exists.
- Background and window: the 32 x 32 map selected by LCDC bit 3 or 6, tile data by bit 4 (0x8000 unsigned, 0x8800 with
  signed ids), always coloured with BGP. `layer_info` gives map address, data area, position and whether the layer is
  enabled (background: bit 0; window: bits 0 and 5). `visible_regions` gives the outline: the 160 x 144 area from
  SCX/SCY split where it wraps, or the part of the window map that can show given WX and WY, or nothing when the
  window is off screen, the layer is disabled or the LCD is off (LCDC bit 7); the info line then says "LCD off". `cell_info` gives map address, tile id and tile address of a cell.
- Sprites: 40 entries from 0xFE00, 8 x 8 or 8 x 16 by LCDC bit 2 (the tall tile pair uses the id with bit 0 cleared
  and set), flips, OBP0 or OBP1, colour 0 transparent. `on_screen` is false for an entry with no pixel on screen, and for every entry when objects are disabled (bit 1) or the LCD is off.

The PPU rules used here (2bpp rows, signed addressing, OAM attributes, the window origin) are repeated on purpose, with
named constants: the PPU internals stay private in `gb-core` ([[ppu module]], [[video module]]). The tests compare the
decoded images with a real rendered frame so the copies cannot drift. Colours come from `gb_core::video`.

## The Color model

`DebugSnapshot` also holds a `VideoSnapshot` (model, VRAM bank 0 and bank 1, both 64-byte palette RAMs) read with the debug API of `gb-core` ([[machine module]]); the 64 KiB slice would show only the bank VBK selects and no palette. Each view branches once per picture on `VideoSnapshot::is_color` and calls the Dmg or the `_cgb` builder; the Dmg code is untouched. `Registers::with_color` marks the model so that the background counts as always enabled (on the Color LCDC bit 0 is the object priority; the window still needs bit 5).

- Tiles: `tiles_image_cgb` draws bank 0 and bank 1 side by side (256 x 192, the right half is bank 1). The palette choice on the Color is Plain or one of BG0 to BG7 and OBJ0 to OBJ7; the Dmg choices BGP, OBP0 and OBP1 are not offered. A strip under the choice shows the 16 palettes (4 colours each); hovering a swatch gives the raw RGB555 value and its channels.
- Background and Window: `cell_info_cgb` reads the tile id from bank 0 and the attribute byte from bank 1 at the same map address; `layer_image_cgb` takes tile data from the bank in attribute bit 3, flips by bits 5 and 6 and the colours from BG palette 0-7 (bits 0-2). The hover text adds palette, VRAM bank, flips and priority (bit 7).
- Sprites: `sprite_image_cgb` takes the tile bank from OAM bit 3 and the colours from OBJ palette 0-7 (bits 0-2); the entry text shows `OBJn Bm`.
- Colours go through `to_rgba8888`, the same function the emulator uses.

## Painting

- `TextureSlot` keeps the texture, the snapshot it was built from and a key (the palette choice for tiles). It builds an
  image only when the `Arc` is not the same snapshot or the key changed, and then updates the texture with
  `TextureHandle::set` instead of allocating one. Only the visible sub-view is built. Textures use nearest-neighbour.
- Tiles: palette choice Plain, BGP, OBP0 or OBP1; hovering a tile shows its address, its number and its ids in both
  modes.
- Background and Window: a line with map, tile data area, scroll or window position and the LCDC state; a red outline of
  the visible region; hovering a cell shows column, row, map address, tile id and tile address.
- Sprites: one atlas texture holds the 40 images; each entry is drawn on a grey backdrop with its index, X, Y, tile,
  priority, flips and palette in a scrollable grid. A line above the grid gives the sprite size and whether objects are enabled, or "LCD off". Entries that are not on screen, for any of those reasons, are dimmed; dimming goes by position and the enable bits, not by whether the image has transparent pixels.
- One zoom slider (1 to 6, default 2) serves Tiles, Background and Window; sprites are drawn at a fixed 4x.
- A note in the view says that the registers are those of the snapshot.

## Known limitations

- Registers as of the snapshot: effects changed in the middle of a frame (dmg-acid2 does this) are not visible.
- Read only. On the Color the pictures come from the snapshot: no model of the object priority rule between layers and sprites.
- No model of the ten-sprites-per-line limit, and no priority between sprites or between sprites and the background.
- The outline is drawn only for an enabled layer while the LCD is on.
- The scroll position of the Graphics tab survives a ROM change.
- The debugger window has a minimum size of 700 x 400 so that the side panel and a sprite entry stay reachable.

## DMG compatibility mode (follow-up to M11)

- `VideoSnapshot` has a private `compatibility` flag (from `GameBoy::is_compatibility_mode()`); `is_color()` is true only for the Color mode and `is_compatibility()` for the compatibility mode, so a monochrome game on the Color model takes the monochrome path: one bank, no attributes, LCDC bit 0 as on the DMG.
- The colours come from `Registers.shades` (type `Shades`, in `decode.rs`: `background` and `objects[2]`, each four RGBA colours for shades 0 to 3): grey on the Dmg model and in the Color mode, and in the compatibility mode background palette 0 and object palettes 0 and 1 of the snapshot's palette RAMs (`compatibility_shades` in `decode_cgb.rs`). `map_shades(register, shades)` applies BGP, OBP0 or OBP1; `Registers::with_video(video)` sets `color` and `shades` (it replaces `with_color`). `tiles_image` now takes the colour table; the Tiles tab keeps Plain, BGP, OBP0 and OBP1 and maps them through the same shades. The CGB palette strip is shown in the Color mode only.
- Test: `compatibility_mode_pictures_match_the_rendered_frame` ([[Test suites]]).
