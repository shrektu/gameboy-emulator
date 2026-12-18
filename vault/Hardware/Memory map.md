---
tags: [hardware, memory, bus]
updated: 2026-12-18
---

# Memory map

Part of [[Home]]. Reference for the 16-bit address space as the core models it. Code: [[bus module]]
(`crates/gb-core/src/bus.rs`). Regions and constants below come from that file.

| Range | Region | Handled by in the core | Notes |
| --- | --- | --- | --- |
| 0x0000-0x7FFF | Cartridge ROM | `Cartridge` ([[cartridge module]]) | Reads return ROM; writes go to the mapper registers ([[MBC1]]) |
| 0x8000-0x9FFF | VRAM, 8 KiB (two banks on a CGB) | `Ppu::read_vram`, `write_vram` | Bank selected by FF4F on a CGB. Blocked (reads 0xFF, writes ignored) in PPU mode 3; accessible otherwise ([[PPU timing]]) |
| 0xA000-0xBFFF | Cartridge RAM | `Cartridge` | Open bus (0xFF) when absent or disabled |
| 0xC000-0xDFFF | WRAM, 8 KiB (32 KiB on a CGB) | array in `SystemBus` | 0xC000-0xCFFF is bank 0; 0xD000-0xDFFF is the bank selected by SVBK (FF70) on a CGB |
| 0xE000-0xFDFF | Echo RAM | same array as WRAM, offset from 0xE000 | Mirror of WRAM |
| 0xFE00-0xFE9F | OAM, 160 bytes | `Ppu::read_oam`, `write_oam` | Reads 0xFF and writes ignored while an OAM DMA transfer is active ([[OAM DMA]]); otherwise blocked by the PPU in modes 2 and 3 ([[PPU timing]]) |
| 0xFEA0-0xFEFF | Unusable | reads 0x00, writes ignored | Constant `UNUSABLE_OAM_VALUE`; hardware behaviour here is model dependent, see open questions |
| 0xFF00 | P1 (joypad) | `Joypad` ([[joypad module]]) | [[Joypad]] |
| 0xFF01 | SB | `Serial` | [[Serial port]] |
| 0xFF02 | SC | `Serial` | |
| 0xFF04-0xFF07 | DIV, TIMA, TMA, TAC | `Timer` | [[Timer]] |
| 0xFF0F | IF | `InterruptController` | [[Interrupts]] |
| 0xFF40-0xFF45, 0xFF47-0xFF4B | LCDC, STAT, SCY, SCX, LY, LYC, BGP, OBP0, OBP1, WY, WX | `Ppu::read_register`, `write_register` | Plain registers, except LY (read-only) |
| 0xFF46 | DMA | `Dma` ([[dma module]]) | Starts an OAM DMA transfer; reads back the last write, 0xFF after boot ([[OAM DMA]]) |
| 0xFF4D, 0xFF4F, 0xFF56, 0xFF70, 0xFF72-0xFF75 | KEY1, VBK, RP, SVBK and the plain registers (CGB model only) | `CgbRegisters`, `Ppu` ([[cgb module]]) | [[CGB registers]]; open bus (0xFF) on a Dmg model |
| 0xFF51-0xFF55 | HDMA1-HDMA5 (CGB model only) | `Hdma` ([[hdma module]]) | [[CGB DMA]] |
| 0xFF68-0xFF6C | BCPS, BCPD, OCPS, OCPD, OPRI (CGB model only) | `Ppu::read_cgb_register`, `write_cgb_register` | [[CGB palettes]] |
| 0xFF80-0xFFFE | HRAM, 127 bytes | array in `SystemBus` | |
| 0xFFFF | IE | `InterruptController` | |
| 0xFF10-0xFF3F | sound registers and wave RAM | `Apu` ([[apu module]]) | [[APU]]; unused addresses in the range read 0xFF |
| everything else | not mapped | reads 0xFF, writes ignored | Includes 0xFF03, 0xFF08-0xFF0E, 0xFF4C (reads 0xFF on both models), and the rest of 0xFF4C-0xFF7F |
| 0xFF76-0xFF77 | PCM12, PCM34 (CGB model only) | `Apu::peek` through the bus model-register dispatch | [[CGB registers]]; read only, writes ignored; open bus on the Dmg model |

## Behaviour in the core

- Every `read`, `write` and `idle` first advances the whole system by one M-cycle (4 T-cycles; 2 fixed-clock units for the PPU, APU and cartridge in CGB double speed, see [[CGB speed switch]]), then performs
  the access. The access therefore sees the state after the tick ([[bus module]]).
- Open bus is 0xFF (`OPEN_BUS`).
- Registers with unused bits return those bits as 1: IF reads `| 0xE0`, TAC reads `| 0xF8`, SC reads
  `| 0x7E`, STAT reads `| 0x80`.
- Sizes: WRAM 8 KiB (`WRAM_SIZE`, 32 KiB with the `cgb` feature), HRAM 127 bytes (`HRAM_SIZE`), VRAM 8 KiB (16 KiB with the feature), OAM 160 bytes.

## Not yet modelled

- Bus conflicts during OAM DMA: only OAM is blocked ([[OAM DMA]]).
- On a CGB: an OAM DMA from pages 0xE0-0xFF reads the WRAM mirror. (The DMG compatibility mode exists since the change after M11, [[CGB registers]].)
- Boot ROM mapping: not planned ([[ADR-0007 Post-boot state instead of a boot ROM]]).

## Open questions

- The value read from 0xFEA0-0xFEFF on a real DMG depends on PPU state; the core returns a constant 0x00.
  Whether a test ROM in the pinned suite checks this is unknown.
