---
tags: [code, ppu, video]
updated: 2026-12-15
---

# ppu module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/ppu.rs` (138 lines). Hardware:
[[PPU timing]].

## Responsibility after M2

A stub: it owns VRAM and OAM, stores the PPU registers, counts lines and raises the VBLANK request. It draws
nothing.

## Type

```rust
pub(crate) struct Ppu {
    vram: [u8; 8 * 1024], oam: [u8; 160],
    lcdc, stat, scy, scx, ly, lyc, bgp, obp0, obp1, wy, wx: u8,
    line_clock: u16,
}
```

Methods: `new_dmg()` (LCDC 0x91, BGP 0xFC), `tick(t_cycles: u8) -> bool`, `read_vram`, `write_vram`, `read_oam`,
`write_oam` (all take an offset and ignore out-of-range writes, reads return 0xFF), `read_register`,
`write_register` (addresses 0xFF40-0xFF4B; the DMA register 0xFF46 moved to [[dma module]] in M2, the bus
routes it before the PPU range). The bus calls `write_oam` for each byte an OAM DMA transfer copies, and blocks
CPU access to OAM while a transfer is active ([[OAM DMA]]).

## Behaviour

- `tick`: LCD off (LCDC bit 7 clear) resets LY and `line_clock` to 0 and returns false. Otherwise the line clock
  advances; at 456 it wraps, LY increments modulo 154, and the return value is true when LY becomes 144.
- `write_register` for LY is ignored; STAT stores the full value and reads back with bit 7 set.

## Planned (see [[Roadmap]] M3)

Mode state machine, LYC compare, STAT interrupts, scanline renderer, `VideoSink`, VRAM and OAM
lockout, CGB extensions (M11).

## Tests

None of its own.

## Known gaps

- The line counter requests VBLANK at the wrong time relative to hardware; exact VBlank timing is an M3 task.
All of the planned list. Also the design says the PPU must not import other modules; it requests interrupts via
the bus return value only.
