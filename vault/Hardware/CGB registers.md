---
tags: [hardware, cgb]
updated: 2026-12-17
---

# CGB registers

Part of [[Home]]. Reference for the Game Boy Color registers the core has after M11 PR 1. Source: Pan Docs (CGB registers,
power-up sequence). Code: [[cgb module]], [[ppu module]], [[bus module]]. They exist only on the `Cgb` model; on a Dmg model every
address reads 0xFF and ignores writes.

| Address | Name | Behaviour in the core |
| --- | --- | --- |
| 0xFF4C | SYS | Reads 0xFF; writes ignored |
| 0xFF4D | KEY1 | Bit 7 current speed (read only), bit 0 switch armed (read/write), other bits read 1; see [[CGB speed switch]] |
| 0xFF4F | VBK | Bit 0 selects the VRAM bank for CPU access and OAM DMA source reads; other bits read 1. The renderer uses bank 0 |
| 0xFF56 | RP | Bits 7, 6 and 0 writable; bits 5-1 read 1; no signal is ever received |
| 0xFF70 | SVBK | Bits 0-2 select the WRAM bank for 0xD000-0xDFFF; 0 selects 1; unused bits read 1 |
| 0xFF72, 0xFF73 | undocumented | Plain 8-bit registers, initial value 0 |
| 0xFF74 | undocumented | Plain 8-bit register in CGB mode, initial value 0 |
| 0xFF75 | undocumented | Bits 4-6 read/write, others read 1 |

Open bus until later PRs: HDMA FF51-FF55, palettes FF68-FF6B, OPRI FF6C, PCM FF76-FF77.

## Not modelled

- No DMG compatibility mode and no boot-ROM-written SYS value.
- Post-boot values of the PPU and APU registers are the DMG ones.
