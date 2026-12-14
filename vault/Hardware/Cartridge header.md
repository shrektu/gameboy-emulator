---
tags: [hardware, cartridge, header]
updated: 2026-12-14
---

# Cartridge header

Part of [[Home]]. Reference for the cartridge header fields the core reads. Code:
[[cartridge module]] (`cartridge/header.rs`).

## Fields used

| Address | Field | Handling |
| --- | --- | --- |
| 0x0134-0x014C | Title, manufacturer, flags and others | Summed into the header checksum; not otherwise parsed after M1 |
| 0x0147 | Cartridge type | Selects the mapper; unsupported types are rejected |
| 0x0148 | ROM size code | `32 KiB << code`, valid codes 0 to 8 |
| 0x0149 | RAM size code | See below |
| 0x014D | Header checksum | Verified; the byte is also kept and `GameBoy::new` uses it to choose the post-boot F register (0x80 when it is 0x00, else 0xB0) |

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

Applied in `CartridgeHeader::parse` after the type is known (added in M1 review):

| Cartridge types | Largest ROM size code | RAM size code |
| --- | --- | --- |
| ROM only 0x00 | 0 (32 KiB) | ignored, RAM size is 0 |
| MBC1 0x01 (no RAM) | 6 (2 MiB) | ignored, RAM size is 0 |
| ROM + RAM 0x08, 0x09 | 0 (32 KiB) | up to 2 (8 KiB) |
| MBC1 + RAM 0x02, 0x03 | 6 (2 MiB) | up to 3 (32 KiB) |

Types 0x00 and 0x01 have no RAM chip, so whatever the header RAM size code says is ignored and the RAM size is
0. This is lenient on purpose (round 5 of the review): such ROMs are not rejected; reads of 0xA000-0xBFFF give
0xFF and writes are lost. For the other types a code above the limit gives `UnsupportedRomSize(code)` or
`UnsupportedRamSize(code)`. Consequently ROM size codes 7 and 8 and RAM size codes 4 (128 KiB) and 5 (64 KiB)
are rejected for every type accepted today and become reachable only with later mappers (M7). The file may be
longer than the declared size; the extra bytes are ignored (open question: whether longer files should be
rejected).

## Cartridge types accepted

| Code | Type | Mapper in the core |
| --- | --- | --- |
| 0x00 | ROM only | RomOnly |
| 0x01 | MBC1 | Mbc1 |
| 0x02 | MBC1 + RAM | Mbc1 |
| 0x03 | MBC1 + RAM + battery | Mbc1 |
| 0x08 | ROM + RAM | RomOnly (RAM mapped at 0xA000, mirrored by size) |
| 0x09 | ROM + RAM + battery | RomOnly |

Every other code is `UnsupportedMapper(code)`; MBC2, MBC3, MBC5 follow at M7 ([[Roadmap]]). `has_battery` is
true for types 0x03 and 0x09; the host decides how to persist `cartridge_ram()`.

## Not parsed

CGB flag (0x0143), SGB flag, title text, destination and licensee codes, global checksum. Open question: how
the CGB flag is read when M11 starts.
