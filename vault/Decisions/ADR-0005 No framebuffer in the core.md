---
tags: [adr, decision, api, video]
updated: 2026-12-16
---

# ADR-0005 No framebuffer in the core

Status: accepted (planning session 2026-12-14); the API is planned, not yet in code (M1 has no video). Part of
[[Home]]. Related: [[machine module]], [[ppu module]], [[PPU timing]].

## Context

A full DMG frame of 160 x 144 pixels at 16 bits per pixel is a buffer the handheld would rather not hold, and
the handheld streams lines to the LCD by DMA. Desktop and browser hosts do want a full frame.

## Options considered

- The core owns a framebuffer and hosts read it.
- The core hands each finished scanline to a sink supplied by the host.

## Decision

No framebuffer in the core. `run_frame` emulates until the next VBlank and hands each finished scanline to a
`VideoSink` (`line(y, &[u16; 160])`), and batches of stereo `i16` samples to an `AudioSink`
(`docs/ARCHITECTURE.md`). A host that needs a frame builds it in its sink; the handheld streams lines straight
to the LCD. The pixel type is `u16` (RGB555) in a planned `video` module with DMG palettes and conversions to
RGBA8888 and RGB565.

A frame can also be run without rendering: timing and interrupts stay exact and no pixel work is done. This is
how a slow host skips frames.

## Consequences

- `GameBoy` after M6 exposes `new(rom, ram, sample_rate)`, `step`, `run_frame`, `skip_frame`, `take_serial_output`, `cartridge_ram` and `set_buttons` (input arrived in
  M2); `run_frame`, `skip_frame` and `VideoSink` arrived with M3 ([[video module]], [[machine module]]); the
  `AudioSink` arrived with M6 ([[audio module]]).
- The scanline sink fits the scanline renderer ([[ADR-0003 M-cycle CPU and scanline PPU]]): a line is complete
  when mode 3 ends and can be pushed immediately.
- Tests for picture output (`dmg-acid2`, `cgb-acid2`) must build their own frame from the sink
  ([[Test suites]]).
- Open question: the exact trait signatures (`VideoSink`, `AudioSink`) and error handling are not fixed.
