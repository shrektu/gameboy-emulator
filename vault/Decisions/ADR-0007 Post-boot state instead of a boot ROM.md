---
tags: [adr, decision, boot]
updated: 2026-12-14
---

# ADR-0007 Post-boot state instead of a boot ROM

Status: accepted (README: no Nintendo boot ROM will be added). Part of [[Home]]. Related: [[SM83 CPU]],
[[cpu module]], [[bus module]], [[Memory map]].

## Context

The DMG boot ROM is Nintendo's code and cannot be shipped in a public repository. Emulators without it start
from the register and I/O values the boot ROM leaves behind.

## Options considered

- Require the user to supply a boot ROM.
- Start in the post-boot state with no boot ROM.

## Decision

The core starts in the post-boot state ("DMG model", the `new_dmg` constructors). No boot ROM is supported or
shipped. Values in code:

| Part | Values | Where |
| --- | --- | --- |
| CPU registers | A=0x01, F=0xB0, B=0x00, C=0x13, D=0x00, E=0xD8, H=0x01, L=0x4D, SP=0xFFFE, PC=0x0100, IME off | `cpu/mod.rs` |
| CPU flags | F = 0xB0 when the header checksum byte 0x014D is non-zero, F = 0x80 when it is 0x00; applied in `GameBoy::new` so the CPU stays unaware of cartridges | `machine.rs` |
| Timer | internal counter 0xABCC (DIV reads 0xAB), TIMA, TMA, TAC = 0 | `timer.rs` |
| Interrupts | IF = 0xE1, IE = 0x00 | `interrupts.rs` |
| PPU | LCDC = 0x91, BGP = 0xFC, other registers 0, LY = 0 | `ppu.rs` |
| Serial | SB = 0, SC = 0 | `serial.rs` |

## Consequences

- Execution begins at 0x0100, the cartridge entry point, so the Nintendo logo scroll is not shown.
- The header checksum is checked by the cartridge loader ([[Cartridge header]]), so a corrupt ROM is rejected at
  construction; the logo bytes are not compared.
- The names `new_dmg` allow a later `Model` variant for CGB, which has different post-boot values
  (`docs/ARCHITECTURE.md`: a new console model is one `Model` variant and one cargo feature).
- Open question: other I/O registers (sound, joypad, DMA) have no post-boot values yet because they do not
  exist in the core; they must be added with their modules. Whether the post-boot LY, STAT and DIV phase match
  hardware is not verified by any test yet (M2 timing tests will check).
