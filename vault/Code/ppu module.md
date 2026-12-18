---
tags: [code, ppu, video]
updated: 2026-12-17
---

# ppu module

Part of [[Home]]; see [[gb-core overview]]. Files: `crates/gb-core/src/ppu/mod.rs` (476 lines, timing state
machine, registers, access blocking) and `crates/gb-core/src/ppu/render.rs` (186 lines, scanline renderer). The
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
`tile_map_color`, `render_objects`, `object_tile_and_row`, `bg_win_tile_addr`, `read_tile_color`, and the free
`apply_palette`. Rules in [[PPU rendering]]. It reads `self.vram` directly (no blocking) with the register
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

`vram` is an array of `VRAM_BANKS` banks of 8 KiB, with `VRAM_BANKS` 1 without the `cgb` feature and 2 with it, plus a `vram_bank` selector behind FF4F (`read_vram_bank` ORs 0xFE, `write_vram_bank` masks to the bank count). CPU and OAM DMA VRAM accesses and `peek` use the selected bank. The renderer still reads bank 0 only (`RENDER_VRAM_BANK`); attributes, tile bank 1 and palettes come in PR 2. The PPU is ticked in 4.194304 MHz units: 4 per M-cycle in normal speed and 2 in double speed, and it keeps running in a stall ([[bus module]]).
