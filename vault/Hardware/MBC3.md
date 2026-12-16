---
tags: [hardware, cartridge, mapper, mbc3, rtc]
updated: 2026-12-16
---

# MBC3

Part of [[Home]]. Reference for the MBC3 mapper (with optional real-time clock) as implemented in M7. Code:
[[cartridge module]] (`cartridge/mbc3.rs`, clock in `cartridge/rtc.rs`, see [[RTC]]). Sources: Pan Docs and the
gbdev wiki; tests `mbc3-tester` and `rtc3test` ([[Test suites]]). GPL emulators are behaviour references only
([[Licence hygiene]]).

## Cartridge types and limits

| Code | Type |
| --- | --- |
| 0x0F | MBC3 + timer + battery |
| 0x10 | MBC3 + timer + RAM + battery |
| 0x11 | MBC3 |
| 0x12 | MBC3 + RAM |
| 0x13 | MBC3 + RAM + battery |

Types 0x0F and 0x10 carry the RTC (`CartridgeHeader::has_rtc`). ROM size code at most 7 (4 MiB) for any MBC3
type. Types without RAM in the name (0x0F, 0x11) ignore the RAM code and have no RAM; the others accept RAM size
codes 0 to 3 (none, 2 KiB, 8 KiB, 32 KiB) and 5 (64 KiB); code 4 (128 KiB) is rejected ([[Cartridge header]]).

## Registers

| Address range | Register | Effect |
| --- | --- | --- |
| 0x0000-0x1FFF | RAM and RTC enable | enabled when the low nibble is 0xA |
| 0x2000-0x3FFF | ROM bank | masked, 0 becomes 1 |
| 0x4000-0x5FFF | RAM bank or RTC register select | stored as written |
| 0x6000-0x7FFF | latch | the RTC latch sequence ([[RTC]]); ignored without an RTC |

The select value 0x00-0x03 (0x00-0x07 on MBC30) chooses a RAM bank; 0x08-0x0C chooses an RTC register; any other
value selects nothing (reads return 0xFF, writes are ignored).

## MBC30 detection

The core treats a cartridge as MBC30 by its size, not by a header code: ROM larger than 2 MiB or RAM larger than
32 KiB (`is_mbc30`). When it is MBC30 both bank registers widen together:

- the ROM bank register is 8 bits (mask 0xFF) instead of 7 (mask 0x7F);
- the RAM bank select accepts 0x00-0x07 (3 bits) instead of 0x00-0x03.

A plain MBC3 header is limited to 4 MiB of ROM by the limits table; the 64 KiB RAM code is the other MBC30 trigger.

## ROM and RAM access

0x0000-0x3FFF is bank 0, 0x4000-0x7FFF the selected bank masked to the ROM size. RAM at 0xA000-0xBFFF uses the
shared banked-RAM helper; with the enable off, reads return 0xFF and writes are ignored. When an RTC register is
selected, reads return the latched value and writes go to the live clock.

## Not modelled

- Types 0x0F and 0x10 without a battery-backed save of the clock are the host's job: the host persists
  `RtcState` ([[ADR-0011 RTC on emulated time and BGB footer saves]]).
- Open question: behaviour of out-of-range RAM bank values on real hardware beyond the cases the tests cover.
