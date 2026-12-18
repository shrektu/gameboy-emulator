---
tags: [code, cgb]
updated: 2026-12-17
---

# cgb module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/cgb.rs` (114 lines). Hardware: [[CGB registers]],
[[CGB speed switch]].

## Responsibility

Hold the CGB registers that need no other peripheral: KEY1 and the speed state, SVBK, RP and FF72 to FF75.

## Type

`CgbRegisters { locked, double_speed, switch_armed, wram_bank, rp, undocumented_72..75 }` (`Default`; `new(locked)` is what the bus calls). The bus creates it for every
model but reaches it only when `Model::is_cgb()`.

- `read(address)` and `write(address, value)` dispatch the seven registers; any other address reads 0xFF and ignores writes.
- KEY1 (FF4D) reads 0x7E, bit 7 for double speed and bit 0 for armed; only bit 0 is writable. SVBK (FF70) stores bits 0-2 and
  reads 0xF8 or the value; the bus maps 0 to 1. RP (FF56) stores bits 7, 6 and 0 and reads bits 5-1 as 1 (no infrared signal
  is ever received). FF72 and FF73 are 8-bit registers, FF74 too, FF75 stores bits 4-6 and reads the rest as 1.
- `is_switch_armed()` reports the arm bit; `complete_speed_switch()` clears it and toggles the speed (the bus checks the arm bit first).
- `units_per_m_cycle()` is 4 in normal speed and 2 in double speed, the number of fixed-clock units one M-cycle takes ([[bus module]]).
- `locked` is true in the DMG compatibility mode: KEY1, RP, SVBK and FF74 then read 0xFF and ignore writes (as `boot_hwio-C` and `unused_hwio-C` require), so the speed switch is never armed and WRAM stays on bank 1. FF72, FF73 and FF75 stay readable and writable.
- VBK (FF4F) is in the PPU, not here ([[ppu module]]). FF4C is not stored and reads 0xFF.

## Tests

Through `GameBoy` in `tests/cgb.rs` ([[Test suites]]): register masks, bank contents and the speed switch.
