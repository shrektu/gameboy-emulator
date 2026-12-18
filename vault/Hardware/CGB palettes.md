---
tags: [hardware, cgb, ppu]
updated: 2026-12-18
---

# CGB palettes

Part of [[Home]]. Reference for the Game Boy Color colour picture as modelled in M11 PR 2. Source: Pan Docs (LCD color
palettes, BG map attributes, OBJ priority, OPRI) and the `cgb-acid2` ROM. Code: [[ppu module]], [[bus module]]. All of it
exists only on the `Cgb` model.

## Palette memory

Two memories of 64 bytes (8 palettes, 4 colours, 2 bytes each): background behind BCPS/BCPD (FF68/FF69) and objects behind
OCPS/OCPD (FF6A/FF6B). A colour is little-endian RGB555 (red bits 0-4, green 5-9, blue 10-14, bit 15 ignored), which is the
`Pixel` layout of [[video module]], so the renderer copies it with no conversion and no colour correction.

- Index register: bits 5-0 the byte index, bit 7 auto-increment, bit 6 reads 1, bit 7 of the written value is kept.
- Data register: reads and writes the indexed byte. While the PPU is in mode 3 reads return 0xFF and writes are ignored; the index
  still increments after a blocked write when auto-increment is on. Reads never increment (checked by same-suite
  `ppu/blocking_bgpi_increase`).
- After boot the background palettes are white and the object palettes are zero (hardware leaves them undefined).

## Tile and object attributes

A background or window tile has an attribute byte in VRAM bank 1 at the address of its tile number in bank 0: bits 2-0 palette,
bit 3 tile data bank, bit 5 X flip, bit 6 Y flip, bit 7 priority (bit 4 unused). An object takes palette from OAM bits 2-0 and
the tile bank from bit 3; the DMG palette bit 4 is ignored. Tall objects and flips work as on the DMG.

## Priority

1. Among objects on a pixel the one with the lowest OAM index wins when OPRI bit 0 is 0 (the value after boot on a CGB
   cartridge; writes to OPRI are ignored); with OPRI bit 0 set the lowest X wins, then the lowest index, as on the DMG. A transparent object pixel (colour 0)
   never wins.
2. The winner is hidden when the background colour index is not 0, LCDC bit 0 is set and either the tile attribute bit 7 or the OAM
   attribute bit 7 is set. Background colour 0 is always behind objects.
3. LCDC bit 0 clear on a CGB does not blank the picture: background and window are drawn and objects are always on top.
   The window stays enabled by LCDC bit 5 alone.

## Not modelled

- Mid-scanline palette, attribute and OPRI changes (the line is drawn when mode 3 ends, [[PPU rendering]]).
- Colour correction; the DMG compatibility palettes for monochrome games on the Color model.
