---
tags: [code, dma, cgb]
updated: 2026-12-18
---

# hdma module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/hdma.rs` (156 lines). Hardware: [[CGB DMA]].

## Responsibility

Hold FF51-FF55 and the state of a CGB VRAM DMA. Like [[dma module]] it owns no memory: it says which source and destination offset
to copy next. `bus` does the copying, the stall and the PPU access. The module imports no other module.

## Type

`Hdma` holds the source address, the destination offset in VRAM (0-0x1FFF), the length register (blocks left minus one, 0x7F when
idle, so FF55 reads 0xFF after boot), `hblank_active`, `block_pending`, the bytes left in the running block and a one-cycle
handshake counter. `Transfer { source, destination }` is one byte to copy.

## Interface

- `write(address, value, in_hblank)` for FF51-FF55 and `read(address)` (only FF55 returns data).
- `hblank_started()`: called by the bus on the PPU's HBlank event while the CPU runs; marks a block pending when a HBlank transfer
  is active.
- `start_pending_block()`: called at the start of every `GameBoy::step`; starts the pending block unless one runs, decrements the
  length register (0x7F and inactive after the last) and arms the handshake cycle.
- `is_busy()` (pending or copying; the bus reports it as a stall), `consume_handshake()` and `next_transfer()`: used by the bus stall (`is_copying()` is private); `next_transfer` advances both addresses and aborts
  the whole transfer when the destination leaves VRAM.

General-purpose DMA is a write with bit 7 clear when no HBlank transfer is active: it sets the bytes left to the whole length and the
length register to 0x7F at once.

## Known gaps

- A block starts after the running instruction, not at the M-cycle where the HBlank starts; mealybug `hdma_timing-C` does not
  pass ([[Test results]]). No unit tests of its own; `tests/cgb.rs` runs the DMA ROMs through `GameBoy` ([[Test suites]]).
