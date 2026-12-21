---
tags: [adr, decision, save-state, m12]
updated: 2026-12-18
---

# ADR-0014 Save state format and loading rules

Status: accepted (M12, PR 1 of 3). Part of [[Home]]. Related: [[state module]], [[ADR-0001 Rust with one no_std core]],
[[ADR-0013 Console model as runtime data behind a cargo feature]], [[ADR-0011 RTC on emulated time and BGB footer saves]].

## Context

M12 needs the whole machine saved into a byte buffer and loaded back on three hosts, one of them a microcontroller with no
allocator and little RAM. A save file can be edited, so a state with a correct checksum is still untrusted input; the core
promises never to panic. The load must leave the machine untouched when it fails, and must not need a second copy of the
52 KiB machine on the stack.

## Options considered

- A hand-written binary codec per struct: no dependency, but about 150 fields to write twice and keep in step.
- `serde` with `postcard` (no allocation, no `std`) and `serde-big-array` for the arrays above 32 elements: the structs derive
  the code; `postcard` refuses bad enum variants, booleans and flags while decoding. Costs three optional dependencies.
- `postcard` with its own CRC feature: ties the checksum to the payload only; the file needs a checksum over header, payload and byte runs, and the ROM identifier needs one too, so the `crc` crate is used directly.
- Decoding the whole machine into a copy and swapping: simple, but a second machine on the stack of a handheld.
- Saving the audio frames that `step` has produced but nobody took: exact for a test that mixes `step` with frame calls, but
  a host would replay audio of the past into the new timeline.

## Decision

- Feature `save-state` (off by default) adds `serde` (derive, no default features), `postcard` 1.1.3 (no default features,
  so no `heapless` and no `alloc`) and `serde-big-array` 0.5.1 and `crc` 3 (CRC-32/ISO-HDLC, no default features, no allocation). Without it the core is unchanged and keeps `bitflags` only.
- Layout: a 24-byte header (magic `GBST`, version, colour mode, memory layout, CRC-32 and length of the ROM, RAM length,
  payload length), the `postcard` payload of the small state, the byte runs HRAM, WRAM, VRAM and cartridge RAM, and a CRC-32 of
  everything before it. The ROM is never in the file. The ROM identifier is a CRC-32 over the whole ROM plus its length (header
  bytes and the global checksum are weak for homebrew); it costs one pass over the ROM on save and on load, about 2 ms per
  MiB on a desktop.
- Header checks run before the payload is read, in the order magic, version, colour mode, memory layout, RAM length, ROM
  identifier, so each problem is reported as itself and not as `Damaged`.
- The load is a first pass that decodes and validates the small state (about 3 KiB) and checks the byte runs for length, and a
  second pass that assigns and copies and cannot fail. The first pass is also public as `GameBoy::check_state`, so a host can refuse a state before it does anything that cannot be undone (a battery backup). The big memories are never decoded into a temporary. Validation is one
  `is_valid` per module; values fixed by the model or the ROM are compared with the running machine.
- Not saved: the ROM, `ModelSpec` values, the sample rate and the filter coefficient derived from it, the APU's pending
  samples. Pending samples exist only after `step`; `run_frame`, `skip_frame` and `run_until` hand them over before they
  return.
- A state of the compatibility mode loads only into a machine in that mode (the colour mode is in the header). A state from a
  build with the `cgb` feature does not load into one without it, and the other way round: the memory sizes differ, a
  conversion for DMG machines would be a second code path for a rare case.
- `FORMAT_VERSION` is raised whenever a state struct changes; there is no migration while only version 1 exists.

## Consequences

- Every struct that holds run-time state derives `Serialize`/`Deserialize` and has an `is_valid`; a new field needs both and a
  version bump ([[state module]]).
- The PPU is split into `Ppu { vram, state }` so decoding never builds the VRAM.
- Hosts decide what a load means for the battery save and the clock: the state carries the cartridge RAM and the RTC of the
  moment of the save ([[RTC]]). Both hosts do it the same way through `gb_host::slot` (PR 2 of 3): the slot file adds the Unix
  time of saving, the clock is advanced by the time since then, and the battery save is kept as a backup before a load
  replaces the RAM, unless the RAM is the one the last load produced.
- The fuzz campaigns that back the "never panics" rule run outside the repository; the test suite keeps a small version.
