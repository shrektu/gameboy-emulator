---
tags: [code, cartridge, mapper]
updated: 2026-12-17
---

# cartridge module

Part of [[Home]]; see [[gb-core overview]]. Files under `crates/gb-core/src/cartridge/`: `mod.rs` (192 lines),
`header.rs` (215), `banking.rs` (88), `rom_only.rs` (22), `mbc1.rs` (83), `mbc2.rs` (64), `mbc3.rs` (113),
`mbc5.rs` (74), `rtc.rs` (267). Hardware: [[Cartridge header]], [[MBC1]], [[MBC2]], [[MBC3]], [[MBC5]], [[RTC]].

## Responsibility

Parse and validate the header, own the ROM and RAM storage, select a mapper and route reads and writes in
0x0000-0x7FFF and 0xA000-0xBFFF; tick and expose the real-time clock of MBC3 cartridges.

## Public items

`header` and the mapper modules are private; the public items are re-exported from `cartridge/mod.rs` and then
from `lib.rs`.

- `CartridgeError { Truncated, HeaderChecksum, UnsupportedMapper(u8), UnsupportedRomSize(u8),
  UnsupportedRamSize(u8), RamTooSmall { required, provided } }`, `Copy`, `Display` with one message each.
- `CartridgeHeader` (`header.rs`): `parse(rom: &[u8]) -> Result<CartridgeHeader, CartridgeError>`,
  `ram_size()`, `has_battery()` and (new in M7) `has_rtc()`; crate-private `rom_size()`, `cartridge_type()` and
  `header_checksum()` (the byte at 0x014D, used by `GameBoy::new` for the post-boot F register).
- `RtcState` and `RTC_REGISTER_COUNT` (5) from `rtc.rs`, re-exported by `lib.rs` ([[RTC]]).

## The Mbc trait and shared helpers (banking.rs)

Since M7 every mapper, including ROM-only and MBC1, implements one crate-private trait:

```rust
pub(crate) trait Mbc {
    fn write_register(&mut self, address: u16, value: u8);   // writes to 0x0000-0x7FFF
    fn read_rom(&self, rom: &[u8], address: u16) -> u8;
    fn read_ram(&self, ram: &[u8], address: u16) -> u8;
    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8);
    fn rtc(&self) -> Option<&Rtc> { None }
    fn rtc_mut(&mut self) -> Option<&mut Rtc> { None }
}
```

Shared helpers in `banking.rs`: constants `RAM_ENABLE_END`, `ROM_BANK_0_END`, `RAM_ENABLE_VALUE`;
`rom_bank_mask(rom_size)` (banks minus one, at least one bank); `ram_enable_requested(value)` (low nibble 0xA);
`non_zero_bank(bank)` (0 becomes 1); `read_rom_bank`, `read_switchable_rom(rom, bank, address)` (bank 0 below
0x4000, the given bank above); `read_byte` and `write_byte` (out of range reads 0xFF, writes ignored);
`read_banked_ram` and `write_banked_ram` (RAM of 8 KiB or less mirrors by size, larger RAM selects
`bank & (banks - 1)`).

## Mapper selection (mod.rs)

- `enum Mapper { RomOnly(RomOnly), Mbc1(Mbc1), Mbc2(Mbc2), Mbc3(Mbc3), Mbc5(Mbc5) }`.
- `Mapper::for_header(&CartridgeHeader)` maps the cartridge type to a mapper and its constructor arguments
  (ROM size, RAM size and RTC flag for MBC3, rumble flag for MBC5); `mbc()` and `mbc_mut()` return it as
  `&dyn Mbc` or `&mut dyn Mbc`.
- `Cartridge<R, S>`: `new(rom, ram)`, `read(address)`, `write(address, value)` (below 0x8000 goes to
  `write_register`, the RAM window to `write_ram` on the first `ram_size` bytes), `ram()`, `header()`.
- RTC wiring: `tick(t_cycles)` advances the clock when the mapper has one (called by the bus every M-cycle),
  `rtc_state()`, `set_rtc_state(state)` and `advance_rtc(seconds)` forward to `Rtc`.

## Header limits (header.rs)

`MapperLimits::for_type(cartridge_type)` returns `Option<MapperLimits { max_rom_code, ram: RamRule }>`; `None`
becomes `UnsupportedMapper`. `RamRule` is `Absent`, `UpTo(max_code)`, `Mbc2`, `Mbc3` or `Mbc5Rumble`, and
`RamRule::size(ram_code)` decodes the code or returns `UnsupportedRamSize`. Table in [[Cartridge header]].

## How to add a mapper

1. Add a module `cartridge/<name>.rs` with a struct implementing `Mbc` (use the helpers in `banking.rs`).
2. Add the cartridge type constants and a `MapperLimits::for_type` arm (ROM code limit, `RamRule`) in `header.rs`;
   add `has_battery` and, if needed, a header flag.
3. Add a variant to `Mapper` and arms in `for_header`, `mbc` and `mbc_mut`.
4. Write a hardware note under `Hardware/`, list the test ROMs in `tests/mooneye.rs` or another harness, and
   update [[Test suites]] and the [[Changelog]].

## Mappers

- `rom_only.rs`: `RomOnly` unit struct; ROM reads index the slice, register writes are ignored, RAM through the
  banked helper (bank 0).
- `mbc1.rs`: `Mbc1::new(rom_size)`; [[MBC1]].
- `mbc2.rs`: `Mbc2::new(rom_size)`; [[MBC2]].
- `mbc3.rs`: `Mbc3::new(rom_size, ram_size, has_rtc)`; MBC30 sizing by ROM and RAM size; [[MBC3]].
- `mbc5.rs`: `Mbc5::new(rom_size, has_rumble)`; [[MBC5]].
- `rtc.rs`: `Rtc` (`new`, `tick`, `write_latch`, `read_register`, `write_register`, `state`, `set_state`,
  `advance_seconds`), `RtcState` (`registers()`, `from_registers`), helper `selects_rtc_register`; [[RTC]].

## Tests

No unit tests of its own. Covered through the mooneye `emulator-only` suites `mbc1` (12 ROMs), `mbc2` (7) and
`mbc5` (8), the `mbc3-tester` screenshot, the three `rtc3test` screens and an `advance_rtc` API test
([[Test suites]], [[Test results]]); the blargg ROMs use MBC1 without RAM. The `RomOnly` path with RAM has no
dedicated test.

## Known gaps

- MBC1M multicarts are not detected; MBC6, MBC7, HuC1 and HuC3 are rejected as `UnsupportedMapper`.
- Rumble output is not modelled.
- The Nintendo logo and global checksum are not verified.
- A ROM file longer than the declared size is accepted and the extra bytes are ignored.

## M11, PR 1

`CartridgeHeader::supports_cgb()` is true when header byte 0x0143 has bit 7 set (0x80 or 0xC0). `Model::from_header` uses it ([[model module]]). `Cartridge::tick` is called with the fixed-clock units, so the RTC does not speed up in double speed.
