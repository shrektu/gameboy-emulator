---
tags: [code, cartridge, mapper]
updated: 2026-12-14
---

# cartridge module

Part of [[Home]]; see [[gb-core overview]]. Files under `crates/gb-core/src/cartridge/`: `mod.rs` (147 lines),
`header.rs` (142), `mbc1.rs` (100). Hardware: [[Cartridge header]], [[MBC1]].

## Responsibility

Parse and validate the header, own the ROM and RAM storage, select a mapper and route reads and writes in
0x0000-0x7FFF and 0xA000-0xBFFF.

## Public items

`header` is a private module; the two public items are re-exported from `cartridge/mod.rs` and then from `lib.rs`.

- `CartridgeError { Truncated, HeaderChecksum, UnsupportedMapper(u8), UnsupportedRomSize(u8),
  UnsupportedRamSize(u8), RamTooSmall { required, provided } }`, `Copy`, `Display` with one message each.
- `CartridgeHeader` (`header.rs`): `parse(rom: &[u8]) -> Result<CartridgeHeader, CartridgeError>`,
  `ram_size() -> usize`, `has_battery() -> bool`; crate-private `rom_size()`, `cartridge_type()` and
  `header_checksum()` (the byte at 0x014D, used by `GameBoy::new` for the post-boot F register).

## Crate-private items

- `ROM_END` (0x7FFF), `RAM_START` (0xA000) and `RAM_END` (0xBFFF) are `pub(crate)` here and imported by
  [[bus module]] instead of being defined twice.
- `Cartridge<R, S>` with `new(rom, ram) -> Result<Cartridge<R, S>, CartridgeError>`, `read(address)`,
  `write(address, value)`, `ram() -> &[u8]`, `header() -> CartridgeHeader`. `R: Deref<Target = [u8]>`,
  `S: DerefMut<Target = [u8]>`.
- `Mapper { RomOnly, Mbc1(Mbc1) }`. Types 0x01, 0x02, 0x03 select MBC1 (`Mbc1::new(header.rom_size())`);
  everything else the header accepted (0x00, 0x08, 0x09) selects `RomOnly`.
- `Mbc1` (`mbc1.rs`): `new(rom_size)`, `write_register`, `read_rom`, `read_ram`, `write_ram` and a private
  `ram_offset`.
- Type constants in `header.rs`; only the three MBC1 ones are `pub(crate)`.

## Behaviour

- Construction checks: header parse (length, checksum, size codes, type, per-type limits), then RAM buffer
  length against `header.ram_size()` (`RamTooSmall`). Limits: types 0x00, 0x08, 0x09 accept ROM size code 0 only;
  0x08 and 0x09 accept RAM size code up to 2 (8 KiB); types 0x01, 0x02, 0x03 accept ROM size code up to 6
  (2 MiB); 0x02 and 0x03 accept RAM size code up to 3 (32 KiB). Types 0x00 and 0x01 have no RAM chip: the RAM
  size code is ignored and `ram_size()` is 0, so reads of the RAM window give 0xFF and writes are lost
  ([[Cartridge header]]).
- RomOnly: ROM reads index the slice directly (out of range returns 0xFF); writes to ROM space are ignored; RAM,
  when the header declares some, is mapped at 0xA000 with an offset masked by the RAM length and is always
  enabled.
- MBC1: details in [[MBC1]]; the ROM bank mask comes from the header size, not from the file length.
- Anything outside the two windows returns 0xFF. `ram()` returns the first `ram_size` bytes of the buffer.

## Tests

No unit tests of its own; header parsing and MBC1 are exercised by the blargg ROMs. Read from the local copy of
the pinned release (2026-12-14): all eleven individual `cpu_instrs` ROMs and the combined `cpu_instrs.gb` carry
cartridge type 0x01 (MBC1), RAM size code 0; the individual ROMs have ROM size code 0 (32 KiB) and the combined
one code 1 (64 KiB). So the MBC1 path runs in every blargg test and the RomOnly path has no test yet.

## Known gaps

- No test covers `RomOnly` (types 0x00, 0x08, 0x09) or RAM access; MBC1 RAM is untested because the blargg ROMs
  have no RAM.
- MBC2, MBC3 with RTC and MBC5 are rejected as `UnsupportedMapper` (M7).
- MBC1M multicarts are not detected.
- The Nintendo logo and global checksum are not verified.
- A ROM file longer than the declared size is accepted and the extra bytes are ignored.
