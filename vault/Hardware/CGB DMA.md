---
tags: [hardware, cgb, dma]
updated: 2026-12-18
---

# CGB DMA

Part of [[Home]]. Reference for the CGB VRAM DMA (FF51-FF55) as modelled in M11 PR 2; not the OAM DMA ([[OAM DMA]]). Source: Pan
Docs (VRAM DMA transfers) and the same-suite and mealybug ROMs listed in [[Test results]]. Code: [[hdma module]], [[bus module]].

## Registers

- FF51/FF52 source (high, low with the low 4 bits ignored), FF53/FF54 destination (high with bits 4-0 only, low with the low 4 bits
  ignored), so the destination is always inside 0x8000-0x9FF0. All four are write only (read 0xFF) and the internal addresses
  advance while copying and keep their value afterwards.
- FF55: bit 7 mode (0 general purpose, 1 HBlank), bits 6-0 the length in blocks of 16 bytes minus one. Reads 0xFF when idle (also
  after boot and after a finished transfer); while a HBlank transfer runs, bit 7 is 0 and bits 6-0 the blocks left minus one; after
  a stop, bit 7 is 1 and bits 6-0 hold what the stopping write carried.

## Behaviour

- General purpose: all blocks are copied at once; the CPU waits.
- HBlank: one block per HBlank on lines 0-143, none in VBlank. Started while the PPU is in mode 0 or with the LCD off, one block
  is copied at once; with the LCD off no further block comes until the LCD is on again. A HBlank that happens while the CPU is
  halted is lost; the next block comes at the next HBlank after the CPU wakes (`hdma_during_halt-C`).
- Stop: writing FF55 with bit 7 clear during a HBlank transfer ends it (the written length bits are what FF55 reads back with bit 7
  set, `hdma_lcd_off`, `hdma_mode0`). With no HBlank transfer running the same write starts a general-purpose copy.
- Sources: ROM, cartridge RAM and WRAM with the banks active at that moment; any other source (VRAM, echo, OAM, I/O) reads 0xFF.
  Destination bytes go through the normal VRAM access rules into the bank selected by VBK when each byte is copied. A transfer that
  runs past 0x9FFF stops (`gdma_addr_mask`).
- Timing: the copy moves 16 bytes per 8 M-cycles at normal speed and per 16 M-cycles in double speed (Pan Docs: 8 microseconds);
  every HBlank block pays one more M-cycle, which the hardware-verified ROMs require and Pan Docs does not state. During the copy
  only the CPU stops: timer, serial port, OAM DMA, PPU and APU run ([[bus module]]).

## Not modelled

- A CGB DMA byte written to VRAM during mode 3 is dropped (hardware writes it with revision-specific bus conflicts); OAM DMA and CGB DMA running together do not interfere; turning the LCD off while an HBlank DMA is armed outside HBlank does not copy a block at that moment.
- The CPU stops after the instruction that is running when the HBlank starts, not in the middle of it.
- A phase of about two dots between the HBlank that STAT and FF55 reads see and the one the transfer reacts to (`hdma_timing-C`,
  [[Test results]]).
