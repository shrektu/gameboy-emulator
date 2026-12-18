---
tags: [hardware, ppu, video, rendering]
updated: 2026-12-15
---

# PPU rendering

Part of [[Home]]. Reference for what the core draws on a DMG scanline. Code: `ppu/render.rs` in [[ppu module]];
timing in [[PPU timing]]; output type and sink in [[video module]]. Specification: Pan Docs and the MIT-licensed
test sources ([[Licence hygiene]]).

## When a line is drawn

The whole line is drawn at once when mode 3 ends, with the register values at that moment (this is by design,
[[ADR-0003 M-cycle CPU and scanline PPU]]). The line goes to a one-line buffer and is delivered through
`take_ready_line` to the [[machine module]], which hands it to the `VideoSink`. When the frame is run with
`skip_frame`, no pixels are drawn but the window line counter still advances.

## LCDC bits used

| Bit | Meaning |
| --- | --- |
| 7 | LCD on |
| 6 | window tile map: 0 = 0x9800, 1 = 0x9C00 |
| 5 | window enable |
| 4 | background and window tile data: 1 = unsigned from 0x8000, 0 = signed (tile id + 0x80 from 0x8800) |
| 3 | background tile map: 0 = 0x9800, 1 = 0x9C00 |
| 2 | object height: 0 = 8, 1 = 16 |
| 1 | objects enabled |
| 0 | background and window enabled; clear blanks both (the line is shade 0; objects can still draw) |

## Background

For each screen pixel the map coordinate is `(x + SCX, LY + SCY)` modulo 256; the tile id comes from the
selected 32 x 32 map, the 2-bit colour from the two bytes of the tile row (bit 7 is the leftmost pixel, the high
plane byte gives the high bit). The colour goes through BGP.

## Window

Visible on a line when LCDC bits 0 and 5 are set, WY has been reached (`wy_triggered`, latched when LY equals WY
at the start of a line, reset at the start of the frame and when the LCD is turned off) and WX is at most 166.
It starts at screen x = WX - 7 (with an offset into the window map when WX is below 7) and is drawn over the
background with the window map and BGP. It uses its own internal line counter (`window_line`): the counter
advances at the end of every line on which the window was visible, also when rendering is skipped, and resets at
the start of a frame.

## Objects

- Up to 10 per line, selected by the OAM scan in OAM order ([[PPU timing]]); object X is screen x + 8, so columns
  that fall left of screen x = 0 or at 160 and beyond are cut.
- 8 x 8 or 8 x 16 (the tile index loses bit 0 for the top half and gains it for the bottom half); X flip, Y flip,
  palette OBP0 or OBP1 (attribute bit 4), BG-over-OBJ (attribute bit 7).
- Colour 0 is transparent.
- DMG priority: among overlapping objects the one with the lowest X wins, ties go to the lowest OAM index; the
  winner is chosen first (per pixel, among non-transparent pixels) and only then composed against the
  background. A winner with BG-over-OBJ is hidden where the background colour (before the palette) is not 0, but
  only when LCDC bit 0 is set. (A Codex finding fixed the order.)

## Palettes and shades

BGP, OBP0 and OBP1 map the 2-bit colour to a shade index with two bits per colour (colour 0 in bits 1-0). The
shade index selects `DMG_SHADES`: 31, 21, 10 and 0 per channel in the `Pixel` layout of [[video module]]. The
tests compare frames as DMG shade indices.

## Not modelled

- Mid-line register changes, per-pixel FIFO effects, WX = 0 fine-scroll effects, the WX = 166 glitch.
- On the Cgb model: mid-scanline palette or attribute changes, colour correction and the per-title compatibility palettes; the colour picture itself and the DMG compatibility mode are in [[CGB palettes]].
- Open question: whether the shade values should be configurable (hosts convert through `to_rgba8888` or
  `to_rgb565` and can remap shades in their sink).
