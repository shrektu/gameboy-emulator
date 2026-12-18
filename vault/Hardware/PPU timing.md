---
tags: [hardware, ppu, video]
updated: 2026-12-15
---

# PPU timing

Part of [[Home]]. Reference for the video timing the core models (milestone M3) and what is missing. Code:
[[ppu module]] (`ppu/mod.rs`). Drawing rules are in [[PPU rendering]]. Design: [[ADR-0003 M-cycle CPU and scanline PPU]],
[[ADR-0005 No framebuffer in the core]]. Specification sources: Pan Docs and the comments of the MIT-licensed
mooneye-test-suite sources; mooneye-gb was not used ([[Licence hygiene]]). Each calibration below is backed by a
test ([[Test results]]).

## Frame and line structure

One dot per T-cycle; the bus ticks the PPU 4 dots per M-cycle. A line is 456 dots (`CYCLES_PER_LINE`), a frame
154 lines (`TOTAL_LINES`), so 70,224 dots (about 59.7 frames per second, derived).

| Part of a line (lines 0-143) | Dots | Mode (STAT bits 1-0) |
| --- | --- | --- |
| OAM scan | 0-79 (`OAM_SCAN_DOTS` 80) | 2 |
| Drawing | from dot 80, length `mode3_len` | 3 |
| Rest of the line | until dot 455 | 0 (HBlank) |

Lines 144-153 are mode 1 (VBlank). Entering line 144 raises the VBLANK event and marks the frame finished.

## OAM scan

At dot 80 the scan selects the first 10 OAM entries, in OAM order, whose vertical range covers the line (object
height 8 or 16 from LCDC bit 2). The selection is made once per line; objects beyond the tenth are not drawn.

## Mode 3 length

`mode3_len` is computed at dot 80 as 172 plus:

- `SCX mod 8`;
- 6 when the window is visible on the line (LCDC bit 0 and bit 5 set, WY reached, WX at most 166);
- per selected object (only when LCDC bit 1 is set): 6, plus `5 - min(5, (X + SCX) mod 8)` for the leftmost object
  in each background tile; objects are evaluated in X order, an object with X = 0 always costs 11, an object
  with X of 168 or more costs nothing.

When LCDC bit 0 is clear the window penalty does not apply. The mode-0 interrupt and the mode bits change at
`80 + mode3_len`, which is also when the line is drawn ([[PPU rendering]]).

## STAT line and interrupt

- The STAT line is the OR of the enabled sources: mode 0 (bit 3), mode 1 (bit 4), mode 2 (bit 5) and LY == LYC
  (bit 6). The STAT interrupt is requested only on a rising edge of that line, so a source that becomes true
  while the line is already high is blocked (`ppu/stat_irq_blocking`).
- The mode-2 source also counts at the start of line 144 (dot 0), even though the mode there is 1.
- The LYC flag (STAT bit 2) is `LY == LYC`, re-evaluated after every dot and on LYC writes; writes to STAT and
  LYC can raise the interrupt immediately through the same edge rule.
- STAT bit 7 reads as 1; bits 3-6 are writable; bits 0-2 are read-only.

## LY quirks

- Line 153: LY reads 0 from dot 4 of the line (`LINE_153_LY_RESET_DOT`), and the LYC comparison uses that value.
- On lines 0-152 the CPU-visible LY reads the next line from dot 452 (`LY_EARLY_INCREMENT_DOT`, 456 - 4). Evidence:
  `hblank_ly_scx_timing-GS` measures LY incrementing 51, 50 or 49 M-cycles after the mode-0 interrupt for
  SCX mod 8 equal to 0, 1-4 or 5-7.

## LCD off and on

- Writing LCDC bit 7 to 0: LY becomes 0, the dot counter 0, the mode 0; the window state, the frame flag and
  any pending line are cleared. While the LCD is off the STAT line and the LYC flag are frozen (evidence:
  `ppu/stat_lyc_onoff`, round 2), `tick` does nothing and LY reads 0.
- Writing bit 7 to 1: the PPU starts at line 0, dot 0 in mode 2, and the STAT line is re-evaluated. On this first
  line the reported mode is 0 during the OAM-scan period (dots 0-79) and the internal timing otherwise follows
  the normal line.

## CPU access blocking

| Reported mode | OAM | VRAM |
| --- | --- | --- |
| 0, 1 | accessible | accessible |
| 2 | blocked | accessible |
| 3 | blocked | blocked |
| LCD off | accessible | accessible |

Blocked reads return 0xFF and blocked writes are ignored. OAM DMA is never blocked by the PPU, its OAM writes
bypass the check and its VRAM reads are raw ([[OAM DMA]]); a Codex finding was DMA from VRAM during mode 3. While
a DMA transfer runs the CPU's OAM access is additionally blocked by the DMA unit.

## What is still missing

- OAM DMA overlapping mode 2 uses an end-of-scan OAM snapshot, not the live OAM.
- The DMG STAT-write spurious interrupt quirk.
- Mid-line register writes (SCX, BGP and others take effect only in the next line drawn; by design, the whole
  line is drawn at once).
- WX = 0 with fine scroll shortening mode 3 by one dot; object penalties are computed on the window tile grid;
  the WX = 166 full-width window glitch.
- Not passing and not required: `ppu/intr_2_mode0_timing_sprites`, `ppu/lcdon_timing-GS`,
  `ppu/lcdon_write_timing-GS`.
- CGB features are described in [[CGB palettes]] and [[CGB DMA]]; the PPU timing is the same on the Cgb model.
- A pixel-FIFO renderer is not planned ([[Goals]]).

## Open questions

- The exact post-boot LY and dot phase is not verified by a boot ROM comparison (`boot_div-*` and `boot_hwio-*` are
  not targeted).
- Whether the mode-3 length model needs the sprite-timing ROM `intr_2_mode0_timing_sprites` for a real game.
