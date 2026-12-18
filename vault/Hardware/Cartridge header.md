---
tags: [hardware, cartridge, header]
updated: 2026-12-17
---

# Cartridge header

Part of [[Home]]. Reference for the cartridge header fields the core reads. Code:
[[cartridge module]] (`cartridge/header.rs`).

## Fields used

| Address | Field | Handling |
| --- | --- | --- |
| 0x0134-0x014C | Title, manufacturer, flags and others | Summed into the header checksum; not otherwise parsed after M1 |
| 0x0143 | CGB flag | Bit 7 is kept as `supports_cgb()` (public); `GameBoy::new` picks the CGB model from it when the `cgb` feature is on ([[model module]]) |
| 0x0147 | Cartridge type | Selects the mapper; unsupported types are rejected |
| 0x0148 | ROM size code | `32 KiB << code`, valid codes 0 to 8 |
| 0x0149 | RAM size code | See below |
| 0x014D | Header checksum | Verified; the byte is also kept and `GameBoy` uses it on the Dmg model to choose the post-boot F register (0x80 when it is 0x00, else 0xB0); the CGB model ignores it |

The minimum ROM length is 0x0150 bytes (`MIN_ROM_LEN`); shorter input is `CartridgeError::Truncated`. The
Nintendo logo bytes (0x0104-0x0133) and the global checksum (0x014E-0x014F) are not checked.

## Header checksum

Starting from 0, for each byte from 0x0134 to 0x014C inclusive: `checksum = checksum - byte - 1` (wrapping).
The result must equal the byte at 0x014D, otherwise `CartridgeError::HeaderChecksum`.

## ROM size codes

`rom_size = 32 KiB << code`. Codes above 8 give `UnsupportedRomSize(code)`. If the file is shorter than the
declared size the error is `Truncated`. The parsed size is used by the mapper: MBC1 derives its bank mask from
it, not from the file length ([[MBC1]]). Further limits depend on the cartridge type (see "Limits per cartridge
type").

| Code | ROM size |
| --- | --- |
| 0 | 32 KiB |
| 1 | 64 KiB |
| 2 | 128 KiB |
| 3 | 256 KiB |
| 4 | 512 KiB |
| 5 | 1 MiB |
| 6 | 2 MiB |
| 7 | 4 MiB |
| 8 | 8 MiB |

## RAM size codes

| Code | RAM size |
| --- | --- |
| 0 | none |
| 1 | 2 KiB |
| 2 | 8 KiB |
| 3 | 32 KiB |
| 4 | 128 KiB |
| 5 | 64 KiB |

For types with RAM, any other code is `UnsupportedRamSize(code)`; for types 0x00 and 0x01 the code is ignored (see below). The caller must provide a RAM buffer of at least that size
(`CartridgeError::RamTooSmall`); only the first `ram_size` bytes are used.

## Limits per cartridge type

Applied in `CartridgeHeader::parse` after the type is known, through the `MapperLimits::for_type` table (a maximum
ROM size code and a `RamRule` per type; M7 turned the earlier per-type `match` into this table):

| Cartridge types | Largest ROM size code | RAM size |
| --- | --- | --- |
| ROM only 0x00 | 0 (32 KiB) | none; the RAM code is ignored |
| MBC1 0x01 | 6 (2 MiB) | none; the RAM code is ignored |
| ROM + RAM 0x08, 0x09 | 0 (32 KiB) | codes 0 to 2 (up to 8 KiB) |
| MBC1 + RAM 0x02, 0x03 | 6 (2 MiB) | codes 0 to 3 (up to 32 KiB) |
| MBC2 0x05, 0x06 | 3 (256 KiB) | code must be 0; RAM is always 512 bytes (built in) |
| MBC3 0x0F (timer), 0x11 | 7 (4 MiB) | none; the RAM code is ignored |
| MBC3 + RAM 0x10, 0x12, 0x13 | 7 (4 MiB) | codes 0 to 3 and 5 (up to 64 KiB); code 4 rejected |
| MBC5 0x19, MBC5 rumble 0x1C | 8 (8 MiB) | none; the RAM code is ignored |
| MBC5 + RAM 0x1A, 0x1B | 8 (8 MiB) | codes 0 to 5 (up to 128 KiB) |
| MBC5 rumble + RAM 0x1D, 0x1E | 8 (8 MiB) | every code except 4 (so up to 64 KiB) |

Types whose name has no RAM have no RAM chip, so whatever the header RAM size code says is ignored and the RAM
size is 0 (lenient on purpose: such ROMs are not rejected; reads of 0xA000-0xBFFF give 0xFF and writes are lost).
For the other types a code above the limit gives `UnsupportedRomSize(code)` or `UnsupportedRamSize(code)`. The
file may be longer than the declared size; the extra bytes are ignored (open question: whether longer files should
be rejected).

## Cartridge types accepted

| Code | Type | Mapper in the core | Note |
| --- | --- | --- | --- |
| 0x00 | ROM only | `RomOnly` | |
| 0x01 | MBC1 | `Mbc1` ([[MBC1]]) | |
| 0x02 | MBC1 + RAM | `Mbc1` | |
| 0x03 | MBC1 + RAM + battery | `Mbc1` | battery |
| 0x05 | MBC2 | `Mbc2` ([[MBC2]]) | |
| 0x06 | MBC2 + battery | `Mbc2` | battery |
| 0x08 | ROM + RAM | `RomOnly` (RAM mapped at 0xA000, mirrored by size) | |
| 0x09 | ROM + RAM + battery | `RomOnly` | battery |
| 0x0F | MBC3 + timer + battery | `Mbc3` ([[MBC3]]) | battery, RTC |
| 0x10 | MBC3 + timer + RAM + battery | `Mbc3` | battery, RTC |
| 0x11 | MBC3 | `Mbc3` | |
| 0x12 | MBC3 + RAM | `Mbc3` | |
| 0x13 | MBC3 + RAM + battery | `Mbc3` | battery |
| 0x19 | MBC5 | `Mbc5` ([[MBC5]]) | |
| 0x1A | MBC5 + RAM | `Mbc5` | |
| 0x1B | MBC5 + RAM + battery | `Mbc5` | battery |
| 0x1C | MBC5 + rumble | `Mbc5` (rumble masks) | |
| 0x1D | MBC5 + rumble + RAM | `Mbc5` | |
| 0x1E | MBC5 + rumble + RAM + battery | `Mbc5` | battery |

Every other code is `UnsupportedMapper(code)`. `has_battery` is true for types 0x03, 0x06, 0x09, 0x0F, 0x10, 0x13,
0x1B and 0x1E; `has_rtc` (public, new in M7) for 0x0F and 0x10. The host decides how to persist `cartridge_ram()` and
the clock ([[ADR-0011 RTC on emulated time and BGB footer saves]]). MBC6, MBC7, HuC and other special mappers are not
supported.

## Not parsed

SGB flag, the other bits of the CGB flag, title text, destination and licensee codes, global checksum. The CGB flag is read since M11 PR 1 as bit 7 only (0x80 and 0xC0 are equivalent).
