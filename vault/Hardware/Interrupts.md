---
tags: [hardware, interrupts]
updated: 2026-12-15
---

# Interrupts

Part of [[Home]]. Reference for the five interrupt sources, as modelled. Code: [[interrupts module]]
(`interrupts.rs`), dispatch in [[cpu module]] and [[SM83 CPU]].

## Registers

- **IF** at 0xFF0F: interrupt flags. Only bits 0-4 exist; reads return bits 5-7 as 1. Post-boot value 0xE1
  (VBLANK flag set).
- **IE** at 0xFFFF: interrupt enable. The core stores all 8 bits written; only bits 0-4 take part in the
  pending calculation.
- **IME**: master enable inside the CPU, not memory mapped ([[SM83 CPU]]).

Pending set = `IE & IF & 0x1F`.

## Sources, bits and vectors

Priority runs from bit 0 (highest) to bit 4 (lowest); the vector is `0x0040 + 8 * bit`.

| Bit | Mask | Source | Vector | Raised by |
| --- | --- | --- | --- | --- |
| 0 | 0x01 | VBLANK | 0x0040 | `Ppu::tick` when LY becomes 144 |
| 1 | 0x02 | STAT | 0x0048 | nothing yet |
| 2 | 0x04 | TIMER | 0x0050 | `Timer::tick` in the reload cycle after a TIMA overflow ([[Timer]]) |
| 3 | 0x08 | SERIAL | 0x0058 | `Serial::tick` when a transfer ends |
| 4 | 0x10 | JOYPAD | 0x0060 | `Joypad::set_pressed` and `Joypad::write_p1` on a falling input line ([[Joypad]]) |

## Flow in the core

1. After each M-cycle tick, `SystemBus::tick_m_cycle` asks the timer, serial port and PPU whether they raised an
   interrupt and calls `InterruptController::request` ([[bus module]]). The joypad requests its interrupt from
   `set_buttons` and from P1 writes.
2. The CPU samples the pending set during the opcode fetch cycle, after that cycle's tick: if IME is set and the
   set is non-zero, the step becomes a dispatch ([[SM83 CPU]]). Sampling before the fetch (the M1 order) entered
   handlers one instruction late.
3. Dispatch samples the pending set again between the two stack pushes, so a write to IE by the high-byte push
   cancels the dispatch (jump to 0x0000), a write by the low-byte push is too late, and with two interrupts
   pending the other one is taken (the `ie_push` ROM). It then calls `acknowledge_interrupt(mask)` on the bus,
   which clears that IF bit.
4. `HALT` wakes on a non-zero pending set even when IME is off.

## Known gaps

- The STAT source does not exist yet ([[PPU timing]], M3).
- VBLANK is requested by the M1 line counter, too early relative to hardware; `di_timing-GS` and
  `halt_ime1_timing2-GS` need exact VBlank timing and moved to M3 ([[Roadmap]]).
- No unit test of the controller; covered by the mooneye interrupt ROMs ([[Test results]]).
