---
tags: [hardware, dma, oam]
updated: 2026-12-17
---

# OAM DMA

Part of [[Home]]. Reference for the OAM DMA transfer as the core models it (milestone M2). Code:
[[dma module]] (`dma.rs`) driven by [[bus module]]. Behaviour checked with the six mooneye OAM DMA ROMs (five since M2 plus `oam_dma/sources-GS` since M7)
([[Test results]]), the primary source; cross-checked against mooneye-gb as a behaviour reference only, no code
taken ([[Licence hygiene]]).

## Register

Register 0xFF46 (DMA). A write starts a transfer of 160 bytes from source address `value * 0x100` to OAM
(0xFE00-0xFE9F). A read returns the last value written; after boot it reads 0xFF (`DMA_BOOT_VALUE`).

## Timeline as modelled

The bus calls `Dma::next_transfer()` at the start of every M-cycle, before the timer and the other peripherals
tick and before the access of that cycle. State machine: write to 0xFF46 -> *requested* -> *starting* ->
*active*, one state per M-cycle, which gives two M-cycles of start delay. While *active* one byte is copied
per M-cycle: byte `index` from `source_page * 0x100 + index` into OAM offset `index`, for indices 0 to 159. A
write made while a transfer runs replaces it when the new transfer reaches the active state (the old one stops
at that point); this is what `oam_dma_restart` checks. Derived from the code: a write in M-cycle N copies
byte 0 in the tick of M-cycle N+3 and byte 159 in N+162, and OAM is blocked for accesses in cycles N+2 to N+161
(the `active` flag is set after the tick of N+2 and cleared by the tick that copies byte 159).

## Effects while a transfer is active

- Reads of 0xFE00-0xFE9F return 0xFF (open bus); writes to it are ignored.
- Only OAM is blocked. The CPU can still read ROM, WRAM and HRAM; the bus conflict a real DMG has on the
  external bus is not modelled. The six mooneye OAM DMA ROMs pass with this model.

## Sources

`read_dma_source` in the bus maps the source address:

| Source address | Read from |
| --- | --- |
| 0x0000-0x7FFF and 0xA000-0xBFFF | cartridge (ROM, mapper, RAM) |
| 0x8000-0x9FFF | VRAM |
| 0xC000-0xDFFF | WRAM |
| 0xE000 and above | WRAM, offset from 0xE000 (the echo mirror; this includes pages 0xFE and 0xFF, which therefore read WRAM instead of OAM or I/O) |

## Not modelled

- Bus conflicts and CPU access restrictions outside OAM during the transfer.
- `oam_dma/sources-GS` needs MBC5; it moved to M7, is in the `oam_dma` test since then and passes ([[Roadmap]]).
- Interaction with the PPU: the transfer's OAM writes and VRAM reads bypass the PPU's mode blocking (`write_oam_dma`,
  `read_vram_dma`), and a transfer overlapping mode 2 uses an end-of-scan OAM snapshot ([[PPU timing]], [[ppu module]]).
- Open question: behaviour of DMA from source pages 0xFE and 0xFF on real hardware; the core uses the WRAM mirror.

## M11, PR 1

OAM DMA runs on the CPU clock: one byte per M-cycle, twice as fast in real time in CGB double speed, and it stands still during a speed-switch stall. The source reads WRAM through the selected SVBK bank and VRAM through the selected VBK bank. A source page in 0xE0-0xFF reads the WRAM mirror (known gap on the CGB).
