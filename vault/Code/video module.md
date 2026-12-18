---
tags: [code, video, api]
updated: 2026-12-15
---

# video module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/video.rs` (51 lines; `rgb555` is `pub(crate)` for the compatibility palettes). Public module
(`pub mod video` in `lib.rs`). Design: [[ADR-0005 No framebuffer in the core]].

## Responsibility

The pixel type, the screen size, the DMG shades, two conversions for hosts and the sink trait that receives
finished scanlines. The core holds no framebuffer.

## Items

| Item | Definition |
| --- | --- |
| `Pixel` | `u16` in CGB layout: red bits 0-4, green bits 5-9, blue bits 10-14 |
| `SCREEN_WIDTH`, `SCREEN_HEIGHT` | 160 and 144 |
| `DMG_SHADES` | `[Pixel; 4]`: grey levels 31, 21, 10, 0 (each replicated into red, green, blue) for shade 0 to 3 |
| `to_rgba8888(pixel) -> [u8; 4]` | expands each 5-bit channel to 8 bits (`(v << 3) | (v >> 2)`), alpha 255 |
| `to_rgb565(pixel) -> u16` | red 5 bits at bit 11, green expanded to 6 bits at bit 5, blue 5 bits at bit 0 |
| `trait VideoSink` | `fn line(&mut self, y: u8, pixels: &[Pixel; SCREEN_WIDTH])` |

## Use

`GameBoy::run_frame(&mut sink)` calls `line` once per finished scanline ([[machine module]]). A host that needs
a frame builds it in its sink (the screenshot tests do exactly that, `FrameSink` in `tests/common/mod.rs`); the
handheld can stream lines to the LCD ([[MCU performance]]). `Pixel` uses the CGB layout so M11 does not change
the host API.

## Tests

Used by every screenshot test ([[Test suites]]); the conversions have no tests of their own.

## Known gaps

- On the Cgb model `Pixel` carries the palette entry unchanged (RGB555, bit 15 cleared), with no colour correction ([[CGB palettes]]). The sink has no way to signal back-pressure.
