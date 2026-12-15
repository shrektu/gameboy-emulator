---
tags: [hardware, ppu, video]
updated: 2026-12-15
---

# PPU timing

Part of [[Home]]. Reference for the video timing the core models after M1 and what is missing. Code:
[[ppu module]] (`ppu.rs`). Design: [[ADR-0003 M-cycle CPU and scanline PPU]],
[[ADR-0005 No framebuffer in the core]].

## What M1 models

- 456 T-cycles per line (`CYCLES_PER_LINE`), 154 lines (`TOTAL_LINES`), VBlank starting at line 144
  (`VBLANK_LINE`).
- `Ppu::tick(t_cycles)` adds to an internal line clock. When it reaches 456 it subtracts 456 and increments
  LY modulo 154. When LY becomes 144, `tick` returns true and the bus raises the VBLANK interrupt
  ([[Interrupts]]).
- Frame length (derived): 154 x 456 = 70,224 T-cycles, about 59.7 frames per second at 4,194,304 Hz.
- When LCDC bit 7 is clear (LCD off), LY and the line clock are held at 0 and nothing is raised.
- Registers at 0xFF40-0xFF45 and 0xFF47-0xFF4B are plain storage, LY is read-only (writes ignored), STAT reads with bit 7 set. Register 0xFF46 belongs to the DMA unit ([[OAM DMA]]), not to the PPU.
- VRAM (8 KiB) and OAM (160 bytes) exist. VRAM is always accessible; OAM is blocked only while an OAM DMA transfer runs, and the DMA unit writes into it through the PPU's `write_oam`.
- Post-boot: LCDC = 0x91, BGP = 0xFC, others 0, LY = 0.

## What is still missing

- Correct VBlank timing: the line counter requests VBLANK too early relative to hardware (`di_timing-GS` and `halt_ime1_timing2-GS` depend on it; M3, see [[Roadmap]]).
- Mode state machine and STAT mode bits (modes 0 to 3) and STAT interrupt sources.
- LYC compare (LY == LYC flag and interrupt).
- Scanline rendering: background, window, sprites, palettes; `dmg-acid2` is the M3 criterion ([[Roadmap]]).
- VRAM and OAM lockout while the PPU reads them (the DMA block is the only restriction today).
- Exact LCD-on and LCD-off behaviour (first line after enabling, STAT quirks).
- CGB features: banked VRAM, palettes, HDMA (M11).

## Plan from `docs/ARCHITECTURE.md`

Mode timing, LY and STAT interrupts exact to the dot; a whole scanline drawn at once when mode 3 ends and
handed to a `VideoSink`; a pixel-FIFO renderer can later replace it inside `ppu`. The rendering cost goal is
set by the handheld ([[MCU performance]]).

## Open questions

- The mode 3 length: the plan says "when mode 3 ends"; whether mode 3 is a fixed length or varies with sprites
  and scroll is undecided.
- The post-boot value of LY and the line clock phase are not verified against hardware.
