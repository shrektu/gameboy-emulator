---
tags: [code, gb-core, architecture]
updated: 2026-12-18
---

# gb-core overview

Part of [[Home]]. Crate: `crates/gb-core` (package `gb-core`, version 0.1.0, edition 2024, `publish = false`).
Design source: `docs/ARCHITECTURE.md`. State: M7; M8 did not change the core ([[Roadmap]]).

## Properties

- `#![cfg_attr(not(test), no_std)]` in `lib.rs`: `no_std` outside tests, `std` allowed in unit tests.
- No allocator use, no `unsafe` (`unsafe_code = "forbid"` via workspace lints), no floating point in the code
  read for this note.
- Only dependency: `bitflags` 2.13 without default features (resolved 2.13.2 in `Cargo.lock`); with the optional feature `save-state`
  also `serde` (derive, no default features), `postcard` 1.1.3, `serde-big-array` 0.5.1 and `crc` 3.4.0 ([[state module]],
  [[ADR-0014 Save state format and loading rules]]). Dev-dependencies:
  `serde` 1.0.230 (derive) and `serde_json` 1.0.157, used by the vector test only.
- Workspace lints: `unsafe_code = "forbid"`, clippy `all` at warn (CI turns warnings into errors).

## Module graph

Arrows point from the importing module to the one it uses (from the `use` lines in the sources).

```mermaid
graph TD
    lib[lib.rs public API]
    machine[machine GameBoy]
    bus[bus SystemBus]
    cpu[cpu Cpu and Bus trait]
    cartridge[cartridge]
    timer[timer]
    serial[serial]
    ppu[ppu]
    interrupts[interrupts]
    dma[dma]
    joypad[joypad]
    video[video]
    apu[apu]
    audio[audio]
    model[model]
    cgbm[cgb]
    lib --> machine
    bus --> model
    bus --> cgbm
    cpu --> model
    lib --> cartridge
    machine --> cpu
    machine --> bus
    machine --> cartridge
    bus --> cpu
    bus --> cartridge
    bus --> timer
    bus --> serial
    bus --> ppu
    bus --> interrupts
    bus --> dma
    bus --> joypad
    machine --> joypad
    lib --> joypad
    lib --> video
    machine --> video
    bus --> video
    bus --> apu
    apu --> audio
    machine --> audio
    lib --> audio
    ppu --> video
```

`bus` uses `cpu` only for the `Bus` trait it implements. The peripherals (`cartridge`, `timer`, `serial`, `ppu`,
`interrupts`, `dma`, `joypad`, `apu`) import none of the other peripherals; `bus` wires them and carries interrupt
requests between them (the PPU reports `PpuEvents` and the bus requests the interrupts). `video` is a leaf
module with only types and conversions; `ppu` imports it for `Pixel` and the shades.

## Dependency rules (from `docs/ARCHITECTURE.md`)

- Everything a real Game Boy does lives in `gb-core`; hosts do presentation, pacing, input and storage.
- `gb-core` depends on no crate of this repository; every new external dependency needs a reason in the PR.
- `cpu` imports nothing but its own `Bus` trait (plus `bitflags`). Peripherals do not import each other.
- Public: `GameBoy` and the cartridge header types `CartridgeHeader` and `CartridgeError`; everything else is `pub(crate)`.
- Hosts depend on `gb-core` and never on each other. `apps/gb-desktop` ([[gb-desktop overview]]) and
  `apps/gb-web` ([[gb-web overview]]) also depend on `crates/gb-host` ([[gb-host overview]]), which depends on `gb-core`
  only.

## Public API after M6 (`lib.rs`)

| Item | Kind | Defined in |
| --- | --- | --- |
| `GameBoy<R, S>` | struct | `machine.rs` ([[machine module]]) |
| `Model` | enum `Dmg` and, with the `cgb` feature, `Cgb`; `GameBoy::with_model`, `model()` | `model.rs` ([[model module]]) |
| `CartridgeHeader` | struct, `parse(&[u8])`, `ram_size()`, `has_battery()`, `has_rtc()`, `supports_cgb()` | `cartridge/header.rs` (module is private, type re-exported) |
| `CartridgeError` | enum, implements `Display` | `cartridge/mod.rs` ([[cartridge module]]) |
| `RtcState`, `RTC_REGISTER_COUNT`, `GameBoy::rtc`, `set_rtc`, `advance_rtc` | the MBC3 clock state and its host API | `cartridge/rtc.rs`, `machine.rs` ([[RTC]]) |
| `Buttons` | bitflags, the pressed set passed to `GameBoy::set_buttons` | `joypad.rs` ([[joypad module]]) |
| `audio` | public module: `AudioSink`, `NullAudio`, `MIN_SAMPLE_RATE`, `MAX_SAMPLE_RATE` | `audio.rs` ([[audio module]]) |
| `video` | public module: `Pixel`, `SCREEN_WIDTH`, `SCREEN_HEIGHT`, `DMG_SHADES`, `to_rgba8888`, `to_rgb565`, `VideoSink` | `video.rs` ([[video module]]) |
| `GameBoy::new(rom, ram, sample_rate)`, `run_frame(&mut video, &mut audio)`, `skip_frame(&mut audio)` | methods that use `VideoSink` and `AudioSink` | `machine.rs` ([[machine module]]) |

`docs/ARCHITECTURE.md` states this set exactly: `GameBoy` (from `machine`), the input type `Buttons`, the cartridge
header types `CartridgeHeader` and `CartridgeError`, and the `video` module (pixel type, screen size, DMG shades,
conversions, `VideoSink`). Hosts need the header to size the RAM buffer before
constructing `GameBoy` (`tests/common/mod.rs` does exactly that).

## Files

| Path | Lines | Note |
| --- | --- | --- |
| `src/lib.rs` | 19 | module list and re-exports |
| `src/machine.rs` | 179 | [[machine module]] |
| `src/bus.rs` | 369 |
| `src/model.rs` | 78 | [[model module]] |
| `src/cgb.rs` | 96 | [[cgb module]] | [[bus module]] |
| `src/cpu/mod.rs`, `registers.rs`, `alu.rs`, `cb.rs`, `instructions.rs`, `tests.rs` | 214, 67, 244, 29, 298, 214 | [[cpu module]] |
| `src/cartridge/mod.rs`, `header.rs`, `banking.rs`, `rom_only.rs`, `mbc1.rs`, `mbc2.rs`, `mbc3.rs`, `mbc5.rs`, `rtc.rs` | 192, 223, 88, 22, 83, 64, 113, 74, 267 | [[cartridge module]] |
| `src/timer.rs` | 140 | [[timer module]] |
| `src/serial.rs` | 84 | [[serial module]] |
| `src/ppu/mod.rs`, `src/ppu/render.rs` | 502, 186 | [[ppu module]] |
| `src/apu/mod.rs`, `square.rs`, `wave.rs`, `noise.rs`, `envelope.rs`, `length.rs`, `mixer.rs` | 302, 291, 248, 174, 113, 88, 103 | [[apu module]] |
| `src/audio.rs` | 12 | [[audio module]] |
| `src/video.rs` | 51 | [[video module]] |
| `src/interrupts.rs` | 60 | [[interrupts module]] |
| `src/dma.rs` | 49 | [[dma module]] |
| `src/joypad.rs` | 73 | [[joypad module]] |
| `tests/blargg.rs`, `tests/mooneye.rs`, `tests/joypad.rs`, `tests/screenshots.rs`, `tests/audio.rs`, `tests/common/mod.rs` | 196 (blargg), 103, 82, 60, 137, (common not re-measured) | [[Test suites]] |

Line counts are as of the M6 work (uncommitted); they are a size hint, not a contract.

## Planned pieces not yet present

All modules of the architecture table exist since M6 and the MBC2, MBC3 and MBC5 mappers since M7. Still missing:
special mappers (MBC6, MBC7, HuC). See [[ADR-0005 No framebuffer in the core]]
and [[Roadmap]].

## Conventions

- No comments and no doc comments in code. Register addresses, bit masks and timing constants are named
  constants; register layouts are `bitflags` types or enums.
- A new mapper is one module in `cartridge` and one enum variant. A new host is one crate. A new console model
  is one `Model` variant and one `ModelSpec` constant ([[ADR-0013 Console model as runtime data behind a cargo feature]]).
- Items are `pub(crate)` unless the host needs them.

## Save states (feature `save-state`)

`GameBoy::save_state` and `GameBoy::load_state` write and read the whole machine; `MAX_STATE_BYTES` and `StateError` are
public. Every module with run-time state derives `Serialize` and `Deserialize` and has an `is_valid`; the glue is in
`machine/state.rs`, `bus/state.rs` and the `state` module ([[state module]]). Without the feature none of it is compiled.
