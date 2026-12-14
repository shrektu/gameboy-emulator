---
tags: [code, bus]
updated: 2026-12-14
---

# bus module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/bus.rs` (148 lines). Hardware:
[[Memory map]].

## Responsibility

`SystemBus<R, S>` owns the work RAM, high RAM, cartridge and every peripheral; implements `cpu::Bus`; advances
the peripherals by one M-cycle on every access; carries interrupt requests from peripherals to the controller.

## Type

```rust
pub(crate) struct SystemBus<R, S> {
    cartridge: Cartridge<R, S>,
    wram: [u8; 8 * 1024],
    hram: [u8; 127],
    interrupts: InterruptController,
    timer: Timer,
    serial: Serial,
    ppu: Ppu,
    t_cycles: u64,
}
```

Methods: `new(cartridge)`, `t_cycles() -> u64`, `take_serial_output() -> Option<u8>`,
`cartridge_ram() -> &[u8]`, and the private `tick_m_cycle`.

## Behaviour

- `ROM_END`, `RAM_START` and `RAM_END` are imported from `cartridge` (single definition); the other region
  constants are local to `bus.rs`.
- `tick_m_cycle` adds 4 to `t_cycles` (wrapping), then calls `timer.tick(4)` (TIMER interrupt on overflow),
  `serial.tick(4)` (SERIAL on transfer end), `ppu.tick(4)` (VBLANK when LY becomes 144) and requests the
  interrupts on the controller. The order is timer, serial, PPU.
- `read`, `write` and `idle` each call `tick_m_cycle` first, then do the access (`idle` does nothing more).
- Address dispatch is one `match` per direction; regions in [[Memory map]]. Unmapped reads return 0xFF
  (`OPEN_BUS`), unmapped writes are ignored. 0xFEA0-0xFEFF reads 0x00.
- `pending_interrupts` and `acknowledge_interrupt` delegate to `InterruptController`.

## Tests

No unit tests of its own; exercised through the blargg ROMs ([[Test suites]]).

## Known gaps

- No joypad (0xFF00), sound, OAM DMA or CGB registers; those addresses are open bus or plain PPU storage.
- No VRAM and OAM access restriction.
- The access happens after the tick; whether a peripheral register read should see the state before or after
  the M-cycle's own tick is not verified against mooneye (M2 criterion; open question).
