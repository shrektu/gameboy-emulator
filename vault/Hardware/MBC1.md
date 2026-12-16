---
tags: [hardware, cartridge, mapper, mbc1]
updated: 2026-12-16
---

# MBC1

Part of [[Home]]. Reference for the MBC1 mapper as implemented. Code: [[cartridge module]]
(`cartridge/mbc1.rs`). Test coverage: see the end of this note and [[Test results]].

## Registers (written through ROM addresses)

| Address range | Register | Effect in the core |
| --- | --- | --- |
| 0x0000-0x1FFF | RAM enable | RAM enabled when the low nibble of the value is 0xA |
| 0x2000-0x3FFF | ROM bank, low 5 bits | `value & 0x1F`; a result of 0 becomes 1 |
| 0x4000-0x5FFF | Upper bank bits | `value & 0x03` |
| 0x6000-0x7FFF | Mode select | bit 0: 0 = simple, 1 = advanced |

Initial state: RAM disabled, low bank 1, upper bits 0, simple mode.

## ROM banking

Banks are 16 KiB. The bank mask is fixed at construction from the **header** ROM size:
`rom_bank_mask = max(rom_size / 16 KiB, 1) - 1` (`Mbc1::new(rom_size)`). The header size code is a power of two,
so the mask is exact (changed in M1 review; it used the file length before).

- 0x4000-0x7FFF: bank = `(upper << 5) | low`.
- 0x0000-0x3FFF: bank 0 in simple mode; `upper << 5` in advanced mode.
- The bank is masked with `rom_bank_mask`, so numbers beyond the ROM wrap to the banks that exist (the
  behaviour on bad input promised by `docs/ARCHITECTURE.md`).
- Only a zero in the low five bits is promoted to 1, so selecting bank 0x20, 0x40 or 0x60 reads bank 0x21, 0x41
  or 0x61 as on real MBC1.
- Limit: headers declaring more than 2 MiB of ROM (size code above 6) are rejected for MBC1 ([[Cartridge header]]).

## RAM banking

Banks are 8 KiB. When RAM is disabled or absent, reads return 0xFF and writes are ignored.

- RAM of 8 KiB or less (2 KiB, 8 KiB): offset is `address & 0x1FFF` masked by `ram_len - 1` (2 KiB mirrors
  four times across the window).
- RAM larger than 8 KiB (32 KiB, the maximum): the bank is `upper` in advanced mode and 0 in simple mode,
  masked with the bank count (4).
- Headers declaring more than 32 KiB of RAM (size codes 4 and 5) are rejected for MBC1 ([[Cartridge header]]).

## Not modelled

- MBC1M multicart wiring (alternative bit routing) is not detected (a review finding rejected for M1, known gap).
- Battery persistence is the host's job: `GameBoy::cartridge_ram()` exposes the slice.
- Other mappers: [[MBC2]], [[MBC3]] (with [[RTC]]) and [[MBC5]] (M7).

## Coverage

All twelve blargg `cpu_instrs` ROMs use MBC1 without RAM. Since M7 the twelve mooneye `emulator-only/mbc1` ROMs (`bits_bank1`, `bits_bank2`, `bits_mode`, `bits_ramg`, `ram_64kb`, `ram_256kb`, `rom_512kb`, `rom_1Mb`, `rom_2Mb`, `rom_4Mb`, `rom_8Mb`, `rom_16Mb`) pass, so RAM banking and the mode bits are covered ([[Test results]]). M7 also moved MBC1 onto the shared `Mbc` trait ([[cartridge module]]); behaviour is unchanged.
