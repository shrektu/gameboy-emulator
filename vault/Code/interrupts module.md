---
tags: [code, interrupts]
updated: 2026-12-14
---

# interrupts module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/interrupts.rs` (60 lines). Hardware:
[[Interrupts]].

## Responsibility

Hold IF and IE and compute the pending set.

## Types

- `Interrupt` (`bitflags`, `u8`): `VBLANK` 0x01, `STAT` 0x02, `TIMER` 0x04, `SERIAL` 0x08, `JOYPAD` 0x10.
- `InterruptController { if_reg: u8, ie_reg: u8 }`: `new_dmg()` (IF 0xE1, IE 0x00), `request(Interrupt)`,
  `pending() -> u8` (`IE & IF & 0x1F`), `acknowledge(mask)`, `read_if` (OR 0xE0), `write_if` (keeps bits 5-7
  set), `read_ie`, `write_ie` (stores all 8 bits).

## Behaviour

Peripherals never touch the controller; `bus` calls `request` after each tick. The CPU asks through
`Bus::pending_interrupts` and clears a bit through `Bus::acknowledge_interrupt` ([[bus module]],
[[cpu module]]).

## Tests

None of its own.

## Known gaps

- No module-level test yet. The cancelled-dispatch case (IE overwritten by the push) is handled in the CPU
  ([[SM83 CPU]]); the controller needs no special case.
