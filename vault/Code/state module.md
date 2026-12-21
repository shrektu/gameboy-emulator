---
tags: [code, state, save-state, m12]
updated: 2026-12-21
---

# state module

Part of [[Home]]; see [[gb-core overview]]. Files: `crates/gb-core/src/state/` (`mod.rs`, `header.rs`, `parts.rs`,
`bits.rs`, `error.rs`), the glue in `machine/state.rs` and `bus/state.rs`, and one `state.rs` or `is_valid` per module that
holds run-time state. Decision: [[ADR-0014 Save state format and loading rules]]. Compiled only with the `save-state`
cargo feature.

## Responsibility

Write the whole machine into a caller's byte buffer and read it back so that the run continues as if it had never stopped.
No I/O, no clock, no allocation. The apps use it through `gb_host::slot` (four slots per game, PR 2 of 3; [[gb-host overview]], [[gb-desktop slots module]], [[gb-web main module]]); the link cable is PR 3.

## Public API

```rust
pub const MAX_STATE_BYTES: usize;
pub enum StateError {
    BufferTooSmall { required: usize, provided: usize }, NotASaveState, UnsupportedVersion(u16),
    OtherModel, OtherBuild, OtherGame, WrongRamSize { expected: usize, found: usize }, Damaged,
}
impl GameBoy<R, S> {
    pub fn save_state(&self, out: &mut [u8]) -> Result<usize, StateError>;
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), StateError>;
    pub fn check_state(&self, data: &[u8]) -> Result<(), StateError>;
}
```

`MAX_STATE_BYTES` is the header, the payload limit (1 536 bytes), HRAM, WRAM, VRAM, the largest cartridge RAM (128 KiB) and the
checksum: 181 915 bytes with the `cgb` feature. `StateError` has a `Display` text for every variant, like `CartridgeError`.

## How it is built

- `parts.rs`: one `macro_rules!` declares the owned `BusParts` (`Deserialize`) and its borrowed twin `BusPartsRef`
  (`Serialize`) from a single field list, so the two cannot drift; `Parts` and `PartsRef` add the CPU and `frame_cycles`. The
  fields are the existing structs (`Cpu`, `Timer`, `Serial`, `PpuState`, `Apu`, `Dma`, `Joypad`, `CgbRegisters`, `Hdma`,
  `InterruptController`, the `Mapper` enum with its `Rtc`), which derive `Serialize` and `Deserialize` where they are
  declared. Nothing is mirrored in a second set of structs.
- `PpuState` is the PPU without its VRAM: `Ppu { vram, state }`. The renderer reads `self.state.lcdc` and so on; the split
  exists so that decoding never builds a 16 KiB array.
- Large arrays inside the derived structs (OAM, the line buffer, the palette memories) use `serde_big_array::BigArray`. The
  three big memories (HRAM, WRAM, VRAM) and the cartridge RAM are plain byte runs after the payload, copied by
  `SystemBus::restore_bulk`.
- Fields that belong to the host or the machine, not to the state, are `#[serde(skip)]`: the mixer's sample rate and filter
  coefficient, the APU's sample buffer and `render_enabled`. `Apu::restore` keeps the live rate and drops the buffer.
- `bits.rs` serializes `bitflags` types as their byte and refuses unknown bits (`Registers::f`, `Buttons`).
- `mod.rs` holds `checksum`, the `crc` crate's CRC-32/ISO-HDLC with its default one-KiB table: the ROM identifier and the file checksum use it. The crate's `Table<16>` variant is 4 to 5 times faster (8 MiB in 3.4 ms against 17 ms) for 16 KiB of flash instead of 1 KiB; not used.
- `GameBoy::check_state` is the whole first pass of `load_state` (`decode_state`: it returns the decoded parts and the byte runs, which `load_state` then commits) and changes nothing. `GameBoy::load_state` order: header (`Header::decode`), header against the machine (`check_header`), checksum, payload
  decode, `is_valid_parts`, length of the byte runs, then the infallible commit (`restore_parts`, `restore_bulk`).

## Validation (one `is_valid` per module)

`Cpu` (EI delay), `Timer` (TAC, DIV-APU mask equal to the speed), `Serial`, `Joypad`, `Dma`, `Hdma`, `CgbRegisters`,
`PpuState`, `Apu` with `SquareChannel`, `WaveChannel`, `NoiseChannel`, `Envelope`, `LengthCounter` and `Mixer`, the `Mapper`
variants and `Rtc`, and the bus-level rules (`bus/state.rs`). The list of fields is in `docs/ARCHITECTURE.md`. A function
that takes `live` compares the values fixed by the model or the ROM with the running machine instead of trusting the file.

## Tests

`crates/gb-core/tests/save_state.rs` ([[Test suites]], [[Test results]]). The hostile-data campaigns run outside the repository
and are described in [[Test results]].

## Known gaps

- The load recomputes the ROM checksum every time (a pass over the ROM); a host that loads often could keep it.
- Older format versions are rejected, not migrated, because only version 1 exists.
- A state saved with the `cgb` feature does not load into a build without it, and the other way round (`OtherBuild`).

## M12, PR 3

`Serial` gained an unsaved `LinkPort` (`serde(skip)`), so the format and `FORMAT_VERSION` 1 are unchanged. The bus restores the serial port through `Serial::restore`, which keeps the host's link flag and gives a started internal-clock transfer at least one cycle, so a saved waiting master ends with 0xFF ([[serial module]], [[ADR-0015 Link cable over TCP]]). `tests/data/v1-serial-transfer.state` is a state written by the serializer of master `1de92fc` in the middle of a transfer; a test loads it.
