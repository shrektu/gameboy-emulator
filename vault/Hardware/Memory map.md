---
tags: [hardware, memory, bus]
updated: 2026-12-16
---

# Memory map

Part of [[Home]]. Reference for the 16-bit address space as the core models it. Code: [[bus module]]
(`crates/gb-core/src/bus.rs`). Regions and constants below come from that file.

| Range | Region | Handled by in the core | Notes |
| --- | --- | --- | --- |
| 0x0000-0x7FFF | Cartridge ROM | `Cartridge` ([[cartridge module]]) | Reads return ROM; writes go to the mapper registers ([[MBC1]]) |
| 0x8000-0x9FFF | VRAM, 8 KiB | `Ppu::read_vram`, `write_vram` | Blocked (reads 0xFF, writes ignored) in PPU mode 3; accessible otherwise ([[PPU timing]]) |
| 0xA000-0xBFFF | Cartridge RAM | `Cartridge` | Open bus (0xFF) when absent or disabled |
| 0xC000-0xDFFF | WRAM, 8 KiB | array in `SystemBus` | |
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
| 0xFF80-0xFFFE | HRAM, 127 bytes | array in `SystemBus` | |
| 0xFFFF | IE | `InterruptController` | |
| 0xFF10-0xFF3F | sound registers and wave RAM | `Apu` ([[apu module]]) | [[APU]]; unused addresses in the range read 0xFF |
| everything else | not mapped | reads 0xFF, writes ignored | Includes 0xFF03, 0xFF08-0xFF0E, 0xFF4C-0xFF7F |

## Behaviour in the core

- Every `read`, `write` and `idle` first advances the whole system by one M-cycle (4 T-cycles), then performs
  the access. The access therefore sees the state after the tick ([[bus module]]).
- Open bus is 0xFF (`OPEN_BUS`).
- Registers with unused bits return those bits as 1: IF reads `| 0xE0`, TAC reads `| 0xF8`, SC reads
  `| 0x7E`, STAT reads `| 0x80`.
- Sizes: WRAM 8 KiB (`WRAM_SIZE`), HRAM 127 bytes (`HRAM_SIZE`), VRAM 8 KiB, OAM 160 bytes.

## Not yet modelled

- Bus conflicts during OAM DMA: only OAM is blocked ([[OAM DMA]]).
- CGB registers and banked VRAM and WRAM (M11).
- Boot ROM mapping: not planned ([[ADR-0007 Post-boot state instead of a boot ROM]]).

## Open questions

- The value read from 0xFEA0-0xFEFF on a real DMG depends on PPU state; the core returns a constant 0x00.
  Whether a test ROM in the pinned suite checks this is unknown.
