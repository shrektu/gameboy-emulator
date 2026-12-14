---
tags: [hardware, interrupts]
updated: 2026-12-14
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

| Bit | Mask | Source | Vector | Raised in M1 by |
| --- | --- | --- | --- | --- |
| 0 | 0x01 | VBLANK | 0x0040 | `Ppu::tick` when LY becomes 144 |
| 1 | 0x02 | STAT | 0x0048 | nothing yet |
| 2 | 0x04 | TIMER | 0x0050 | `Timer::tick` on a TIMA overflow |
| 3 | 0x08 | SERIAL | 0x0058 | `Serial::tick` when a transfer ends |
| 4 | 0x10 | JOYPAD | 0x0060 | nothing yet |

## Flow in the core

1. After each M-cycle, `SystemBus::tick_m_cycle` asks the timer, serial port and PPU whether they raised an
   interrupt and calls `InterruptController::request` ([[bus module]]).
2. At the start of each CPU step, if IME is set and the pending set is non-zero, the CPU dispatches
   ([[SM83 CPU]]).
3. Dispatch calls `acknowledge_interrupt(mask)` on the bus, which clears that IF bit.
4. `HALT` wakes on a non-zero pending set even when IME is off.

## Known gaps

- When the PC push overwrites IE, the pending set is read again after the push. If it is then empty the CPU
  jumps to 0x0000 without acknowledging anything (`CANCELLED_DISPATCH_VECTOR`), as hardware does ([[SM83 CPU]]).
  No test covers it.
- STAT and JOYPAD sources do not exist yet ([[PPU timing]], M2 joypad).
- A TIMA overflow caused by a DIV or TAC write raises TIMER on the next timer tick, one M-cycle later than
  an overflow from counting ([[Timer]]).
