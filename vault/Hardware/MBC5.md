---
tags: [hardware, cartridge, mapper, mbc5]
updated: 2026-12-16
---

# MBC5

Part of [[Home]]. Reference for the MBC5 mapper as implemented in M7. Code: [[cartridge module]]
(`cartridge/mbc5.rs`). Sources: Pan Docs and the gbdev wiki; tests are the mooneye `emulator-only/mbc5` ROMs
([[Test suites]]). GPL emulators are behaviour references only ([[Licence hygiene]]).

## Cartridge types and limits

| Code | Type |
| --- | --- |
| 0x19 | MBC5 |
| 0x1A | MBC5 + RAM |
| 0x1B | MBC5 + RAM + battery |
| 0x1C | MBC5 + rumble |
| 0x1D | MBC5 + rumble + RAM |
| 0x1E | MBC5 + rumble + RAM + battery |

ROM size code at most 8 (8 MiB). Types without RAM in the name ignore the RAM code. MBC5 + RAM types accept RAM
size codes 0 to 5 (up to 128 KiB). Rumble + RAM types accept every code except 4 (128 KiB), so RAM is at most 64
KiB ([[Cartridge header]]).

## Registers

| Address range | Register | Effect |
| --- | --- | --- |
| 0x0000-0x1FFF | RAM enable | enabled only when the value is exactly 0x0A |
| 0x2000-0x2FFF | ROM bank, low 8 bits | stored as written |
| 0x3000-0x3FFF | ROM bank, bit 8 | `value & 1` |
| 0x4000-0x5FFF | RAM bank | `value & 0x0F`; on rumble cartridges `value & 0x07` (bit 3 drives the motor and does not select a bank) |

The ROM bank is 9 bits wide (0 to 511) and bank 0 can be selected for 0x4000-0x7FFF (there is no 0-to-1
promotion). The bank is masked to the number of banks the ROM has.

## RAM

Up to 16 banks of 8 KiB via the shared banked-RAM helper; disabled RAM reads 0xFF and ignores writes. The
rumble motor itself is not modelled (bit 3 is masked away).

## Tests

Eight mooneye ROMs `rom_512kb`, `rom_1Mb`, `rom_2Mb`, `rom_4Mb`, `rom_8Mb`, `rom_16Mb`, `rom_32Mb`, `rom_64Mb` pass
([[Test results]]).

## Not modelled

- Rumble output (no host API for it).
