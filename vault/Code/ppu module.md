---
tags: [code, ppu, video]
updated: 2026-12-18
---

# ppu module

Part of [[Home]]; see [[gb-core overview]]. Files: `crates/gb-core/src/ppu/mod.rs` (598 lines, timing state
machine, registers, access blocking) and `crates/gb-core/src/ppu/render.rs` (253 lines, scanline renderer). The
M1 and M2 `ppu.rs` stub was replaced in M3 (the code-simplifier split the module in two). Hardware:
[[PPU timing]], [[PPU rendering]].

## Responsibility

Own VRAM and OAM and the PPU registers; run the mode state machine one dot per T-cycle; produce the STAT and
VBLANK events; block CPU access to VRAM and OAM by mode; draw one scanline when mode 3 ends and hand it to the
machine as a ready line. The module imports only `video`; it does not import `interrupts` or other peripherals.

## Types (mod.rs)

- `PpuEvents { vblank: bool, stat: bool }` (`Default`): returned by `tick`; the bus turns each flag into an
  interrupt request ([[bus module]]).
- `OamObject { y, x, tile, attr }`: a copy of an OAM entry selected by the scan.
- `Ppu`: VRAM (8 KiB), OAM (160 bytes), `lcdc`, `stat_enable`, `scy`, `scx`, `ly`, `lyc`, `bgp`, `obp0`,
  `obp1`, `wy`, `wx`, the dot counter `line_clock`, `mode`, `mode3_len`, `stat_line`, `lyc_eq`, `wy_triggered`,
  `first_line_after_enable`, the selected objects (`line_objects`, `line_object_count`, at most 10),
  `window_line`, `render_enabled`, `frame_finished`, `ready_line` and the 160-pixel `line_buffer`.

## Public surface of the module (crate-private)

`new_dmg()` (LCDC 0x91, BGP 0xFC, mode 2, LYC flag set), `tick(t_cycles) -> PpuEvents`,
`set_render_enabled`, `is_lcd_on`, `take_frame_finished`, `take_ready_line() -> Option<(u8, &[Pixel; 160])>`,
`read_vram`, `write_vram`, `read_oam`, `write_oam` (all four blocked by mode, see below), `write_oam_dma` and
`read_vram_dma` (raw access for [[dma module]] copies), `read_register`, and `write_register(address, value) ->
bool` (true when the write raised a STAT interrupt).

## Behaviour (mod.rs)

- `tick` returns immediately when the LCD is off. Otherwise `step_dot` runs once per T-cycle: it advances
  `line_clock`; at 456 it starts the next line, wraps LY after line 153 (resetting `wy_triggered` and
  `window_line`), enters mode 1 at line 144 (`vblank` event, `frame_finished` set, pending line cleared) or
  mode 2 on lines 0-143 (and latches `wy_triggered` when LY equals WY). At dot 80 it runs `scan_oam`, computes
  `mode3_len` and enters mode 3; at dot `80 + mode3_len` it enters mode 0, calls `render_scanline` and sets
  `ready_line` when rendering is enabled, and advances `window_line` when the window was visible on the line
  (also when rendering is skipped).
- `scan_oam` takes the first 10 OAM entries, in OAM order, whose Y range covers the line (height from LCDC
  bit 2). `compute_mode3_len` applies the SCX, window and object penalties in [[PPU timing]].
- `update_stat_line` recomputes the LYC flag (`effective_ly() == lyc`) and the STAT line (enabled mode source OR
  enabled LYC source) and returns true on a rising edge only; mode 2 also counts as a source at dot 0 of line 144.
  It runs after every dot and on STAT, LYC and LCDC-on writes.
- `effective_ly` is 0 from dot 4 of line 153; `read_register(LY)` returns the next line from dot 452 of lines
  below 153 and 0 with the LCD off; `reported_mode` is 0 with the LCD off and during the OAM-scan period of the
  first line after enabling the LCD.
- Blocking: OAM is blocked (reads 0xFF, writes ignored) in reported modes 2 and 3, VRAM in mode 3, nothing with
  the LCD off. `write_oam_dma` and `read_vram_dma` bypass the blocking.
- `write_register`: STAT keeps bits 3-6 (`STAT_WRITABLE_MASK` 0x78); STAT reads back bit 7 set, the enables, the
  LYC flag and the reported mode. LCDC off clears LY, the dot counter, the mode (0), `wy_triggered`,
  `window_line`, the frame flag and the pending line; LCDC on sets mode 2, LY 0, `first_line_after_enable` and
  re-evaluates the STAT line. The STAT line and the LYC flag are frozen while the LCD is off.

## Debug reads (M9)

`read_vram_unblocked` (the former `read_vram_dma`, also used by [[dma module]] copies) and the new
`read_oam_unblocked` return the memory whatever the mode is. `SystemBus::peek` uses them so that the debugger sees
VRAM and OAM while the PPU blocks them ([[bus module]]).

## Renderer (render.rs)

`impl Ppu` continued: `render_scanline` clears the line to shade 0, draws background and window when LCDC bit 0
is set, then objects when LCDC bit 1 is set. Helpers: `render_bg`, `render_window`, `render_tile_map_span`,
`tile_map_color`, `render_objects`, `object_tile_and_row`, `bg_win_tile_addr`, `read_tile_color(bank, ...)`, the
span helpers `bg_span` and `window_span`, and the free `object_columns` (screen column and tile column of an object, shared by
both paths), `flip_if` and `apply_palette`. The `ATTR_*` flip and priority bit constants (the same bits in the tile and the OAM
attribute) and `TRANSPARENT_COLOR` live here and are shared with `render_cgb.rs`, which holds the colour path:
`render_scanline_cgb`, `render_tile_map_span_cgb`, `tile_map_color_cgb`, `render_objects_cgb`, `keeps_winner`,
`bg_covers_object` and `tile_bank`, plus its own palette and bank bit constants. Rules in [[PPU rendering]]. It reads `self.vram` directly (no blocking) with the register
values at the moment mode 3 ends.

## Tests

No unit tests of its own. Covered by `tests/screenshots.rs` (dmg-acid2, blargg halt_bug, blargg mem_timing-2,
`skip_frame`) and the mooneye `ppu` suite of 9 ROMs plus `di_timing-GS` and `halt_ime1_timing2-GS`
([[Test suites]], [[Test results]]).

## Known gaps

Decided out of scope in review:

- OAM DMA overlapping mode 2 uses an end-of-scan OAM snapshot instead of the live OAM.
- The DMG STAT-write spurious interrupt quirk is not modelled.
- Mid-line register writes have no effect on the current line: the whole line is drawn when mode 3 ends
  ([[ADR-0003 M-cycle CPU and scanline PPU]]).
- WX = 0 with fine scroll should shorten mode 3 by one dot; it does not.
- Object penalties are computed on the window tile grid.
- The WX = 166 full-width window glitch is not modelled.

Still failing and not required: `ppu/intr_2_mode0_timing_sprites`, `ppu/lcdon_timing-GS`,
`ppu/lcdon_write_timing-GS`. CGB features (M11) are absent.

## M11, PR 1

`vram` is an array of `VRAM_BANKS` banks of 8 KiB, with `VRAM_BANKS` 1 without the `cgb` feature and 2 with it, plus a `vram_bank` selector behind FF4F (`read_vram_bank` ORs 0xFE, `write_vram_bank` masks to the bank count). CPU and OAM DMA VRAM accesses and `peek` use the selected bank. The DMG renderer reads bank 0 only (`RENDER_VRAM_BANK`). The PPU is ticked in 4.194304 MHz units: 4 per M-cycle in normal speed and 2 in double speed, and it keeps running in a stall ([[bus module]]).

## M11, PR 2

- `Ppu::new(cgb_mode)` replaces `new_dmg`; `cgb_mode` comes from `ModelSpec` and is the only model switch inside the PPU. New fields: two `ColorPalette` (`ppu/palette.rs`: 64 data bytes, index, auto-increment, `color(palette, index)` returns a `Pixel`), and `object_priority_by_x` (OPRI bit 0, fixed by the model, false on the Cgb model; FF6C writes are ignored). The palette arrays are `CRAM_BYTES` long (64 with the feature, 1 without) and are indexed through a mask, so no index can panic.
- `render_scanline` returns into `render_scanline_cgb` (`ppu/render_cgb.rs`) when `cgb_mode` is set, once per line; the DMG code is the earlier path with its background, window and tile spans described by a `TileMapSpan` (`bg_span`, `window_span`) that both paths share. The colour path keeps a per-pixel `BgSample` (colour index, priority), reads tile id from bank 0 and the attribute from bank 1 at the same map offset, applies the flips, takes the tile row from the attribute's bank, and picks winners among the objects by OAM index (or by X when OPRI says so) before the background decides. Rules in [[CGB palettes]].
- `is_window_visible_on_line` no longer requires LCDC bit 0 on the Cgb model (on a CGB that bit only controls priority).
- Register access: `read_cgb_register` and `write_cgb_register` serve FF68-FF6C; the data registers are blocked while `is_vram_blocked()` (mode 3).
- `PpuEvents.hblank` is set at the dot where mode 3 ends on a visible line; the bus passes it to [[hdma module]]. `is_hblank()` reports mode 0 including the LCD-off state.

## DMG compatibility mode (follow-up to M11)

- Files: `ppu/compat_palettes.rs` (26 lines) holds the default compatibility palettes as data, `DEFAULT_COMPAT_PALETTES: CompatPalettes { background, object0, object1 }`, four RGB555 colours each (lightest to darkest: background white, light green, blue, black; both object palettes white, light red, dark red, black). It is the one place that chooses the palettes; a per-title table would replace this constant, no other code reads the colours.
- `Ppu::new(mode: ColorMode)` replaces `new(cgb_mode)`. `cgb_mode` is true only for `ColorMode::Color`; the new field `compat_mode` is true for `Compatibility`. In the compatibility mode the two `ColorPalette`s start as `ColorPalette::preloaded(...)`: the defaults at the front, white after them, auto-increment on and the index after the last written byte, which is BCPS 0xC8 and OCPS 0xD0 as `boot_hwio-C` reads.
- `render_scanline` still branches once per line on `cgb_mode`. The monochrome path now builds a `MonochromePalettes` per line: a four-entry `ShadeTable` for the background (BGP) and one for each object palette (OBP0, OBP1), each shade mapped through `DMG_SHADES` on the Dmg model or through the palette memory (background palette 0, object palette 0 or 1, the shade as colour index) in the compatibility mode. `apply_palette` is gone. The blank line (LCDC bit 0 clear) is `DMG_SHADES[0]` or colour 0 of background palette 0. Tile attributes, VRAM bank 1 and the OAM CGB bits are never read in this path; `is_window_visible_on_line` and `object_priority_by_x` keep their DMG meaning because `cgb_mode` is false.
- Access: `write_vram_bank` changes the bank only when `cgb_mode` is set (so VBK reads 0xFE in the compatibility mode); BCPD and OCPD reads return 0xFF and writes are ignored in the compatibility mode (`is_palette_data_blocked`), and the index registers still work and auto-increment. `debug_bg_palette` and `debug_obj_palette` return the real bytes in both Color modes.

## Save states (feature `save-state`)

`Ppu` is `{ vram, state: PpuState }`: the VRAM banks stay outside the part that `serde` decodes, so a load never builds a 16 KiB
temporary. `PpuState` holds every other field (registers, OAM, the two palette memories, the line in progress with its objects,
the window line counter, the pending line and the line buffer); `render_enabled` is not saved. `PpuState::is_valid` (in
`ppu/state.rs`) checks LY, the dot, the mode, the mode 3 length, the object count, the VRAM bank, the palette indexes and the pending
line, and compares the colour-mode flags with the machine's. See [[state module]].
