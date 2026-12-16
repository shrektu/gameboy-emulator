---
tags: [hardware, cartridge, mapper, mbc2]
updated: 2026-12-16
---

# MBC2

Part of [[Home]]. Reference for the MBC2 mapper as implemented (milestone M7). Code: [[cartridge module]]
(`cartridge/mbc2.rs`) on the shared `Mbc` trait. Sources: Pan Docs and the gbdev wiki; behaviour tests from the
mooneye `emulator-only/mbc2` ROMs (GPL emulators are behaviour references only, [[Licence hygiene]]).

## Cartridge types and limits

Types 0x05 (MBC2) and 0x06 (MBC2 + battery) ([[Cartridge header]]). ROM size code at most 3 (256 KiB, 16
banks). The header RAM size code must be 0: MBC2 has built-in RAM of 512 half-bytes, so the core always sets the
RAM size to 512 bytes whatever the header says (any other RAM code is `UnsupportedRamSize`).

## Registers

All register writes use addresses 0x0000-0x3FFF; bit 8 of the address (`0x0100`) selects the register:

| Address bit 8 | Register | Effect |
| --- | --- | --- |
| 0 | RAM enable | enabled when the low nibble of the value is 0xA |
| 1 | ROM bank | `value & 0x0F`, 0 becomes 1 |

Writes above 0x3FFF are ignored. Initial state: RAM disabled, bank 1.

## ROM banking

0x0000-0x3FFF is bank 0; 0x4000-0x7FFF is the selected bank masked with the header's ROM bank mask (banks beyond
the ROM wrap).

## RAM

512 entries of 4 bits at 0xA000-0xA1FF, echoed through 0xBFFF (`address & 0x01FF`). Reads return the stored
nibble with the upper four bits set to 1 (`| 0xF0`); writes store only the low nibble. With RAM disabled reads
return 0xFF and writes are ignored.

## Tests

Seven mooneye ROMs `bits_ramg`, `bits_romb`, `bits_unused`, `ram`, `rom_512kb`, `rom_1Mb`, `rom_2Mb` pass
([[Test suites]], [[Test results]]).
