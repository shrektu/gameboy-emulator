---
tags: [adr, decision, boot]
updated: 2026-12-17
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
| Timer | internal counter 0xABCC (DIV reads 0xAB; 0x2674 on the Cgb model), TIMA, TMA, TAC = 0 | `timer.rs`, `model.rs` |
| Interrupts | IF = 0xE1, IE = 0x00 | `interrupts.rs` |
| PPU | LCDC = 0x91, BGP = 0xFC, other registers 0, LY = 0, mode 2 at dot 0, LYC flag set | `ppu/mod.rs` |
| Serial | SB = 0, SC = 0 | `serial.rs` |
| DMA | register 0xFF46 reads 0xFF, no transfer running | `dma.rs` |
| Joypad | P1 select bits 0x30 (nothing selected), no button pressed, so P1 reads 0xFF | `joypad.rs` |

## Consequences

- Execution begins at 0x0100, the cartridge entry point, so the Nintendo logo scroll is not shown.
- The header checksum is checked by the cartridge loader ([[Cartridge header]]), so a corrupt ROM is rejected at
  construction; the logo bytes are not compared.
- Since M11 the values are in `ModelSpec` constants, one per model ([[ADR-0013 Console model as runtime data behind a cargo feature]]): the table above is the Dmg one, and the CGB model has its own (AF 0x1180, BC 0x0000, DE 0xFF56, HL 0x000D).
- Open question: sound registers have no post-boot values yet because the APU does not exist; they must be
  added with it (M6). The mooneye `boot_regs-dmgABC` ROM passes, which checks the CPU registers. The post-boot
  LY and STAT phase is not verified by any test (M3), and `boot_div-*` and `boot_hwio-*` are not targeted
  ([[Roadmap]]). The core models the DMG ABC state only.
