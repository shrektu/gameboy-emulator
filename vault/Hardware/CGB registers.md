---
tags: [hardware, cgb]
updated: 2026-12-18
---

# CGB registers

Part of [[Home]]. Reference for the Game Boy Color registers the core has after M11 PR 2. Source: Pan Docs (CGB registers,
power-up sequence). Code: [[cgb module]], [[ppu module]], [[bus module]]. They exist only on the `Cgb` model; on a Dmg model every
address reads 0xFF and ignores writes.

| Address | Name | Behaviour in the core |
| --- | --- | --- |
| 0xFF4C | SYS | Reads 0xFF; writes ignored |
| 0xFF4D | KEY1 | Bit 7 current speed (read only), bit 0 switch armed (read/write), other bits read 1; see [[CGB speed switch]] |
| 0xFF4F | VBK | Bit 0 selects the VRAM bank for CPU access and OAM DMA source reads; other bits read 1. The renderer reads tile maps and tile data of bank 0 and tile attributes and bank-1 tile data from bank 1 |
| 0xFF56 | RP | Bits 7, 6 and 0 writable; bits 5-1 read 1; no signal is ever received |
| 0xFF70 | SVBK | Bits 0-2 select the WRAM bank for 0xD000-0xDFFF; 0 selects 1; unused bits read 1 |
| 0xFF72, 0xFF73 | undocumented | Plain 8-bit registers, initial value 0 |
| 0xFF74 | undocumented | Plain 8-bit register in CGB mode, initial value 0 |
| 0xFF75 | undocumented | Bits 4-6 read/write, others read 1 |

| 0xFF51-0xFF54 | HDMA1-4 | Write only (read 0xFF): source high, source low (low 4 bits ignored), destination high (bits 4-0, forced into 0x8000-0x9FFF), destination low (low 4 bits ignored); see [[CGB DMA]] |
| 0xFF55 | HDMA5 | Starts or stops a CGB DMA; reads 0xFF when idle, else bit 7 and remaining blocks minus one; see [[CGB DMA]] |
| 0xFF68, 0xFF6A | BCPS, OCPS | Palette index: bits 5-0 index, bit 7 auto-increment, bit 6 reads 1; see [[CGB palettes]] |
| 0xFF69, 0xFF6B | BCPD, OCPD | Palette data; blocked in mode 3 (reads 0xFF, writes ignored); see [[CGB palettes]] |
| 0xFF6C | OPRI | Bit 0: 0 orders objects by OAM index, 1 by X; other bits read 1; 0 after boot on a CGB cartridge; writes are ignored |

| 0xFF76 | PCM12 | Read only, Cgb model only (open bus on the Dmg model): channel 1 output in bits 0-3, channel 2 in bits 4-7; see [[APU]] |
| 0xFF77 | PCM34 | Read only, Cgb model only: channel 3 output in bits 0-3, channel 4 in bits 4-7 |

## Not modelled

- No DMG compatibility mode and no boot-ROM-written SYS value.
- Post-boot values of the PPU and APU registers are the DMG ones.
