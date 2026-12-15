---
tags: [code, gb-core, architecture]
updated: 2026-12-15
---

# gb-core overview

Part of [[Home]]. Crate: `crates/gb-core` (package `gb-core`, version 0.1.0, edition 2024, `publish = false`).
Design source: `docs/ARCHITECTURE.md`. State: M1 ([[Roadmap]]).

## Properties

- `#![cfg_attr(not(test), no_std)]` in `lib.rs`: `no_std` outside tests, `std` allowed in unit tests.
- No allocator use, no `unsafe` (`unsafe_code = "forbid"` via workspace lints), no floating point in the code
  read for this note.
- Only dependency: `bitflags` 2.13 without default features (resolved 2.13.2 in `Cargo.lock`). Dev-dependencies:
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
    lib --> machine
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
```

`bus` uses `cpu` only for the `Bus` trait it implements. The peripherals (`cartridge`, `timer`, `serial`, `ppu`,
`interrupts`, `dma`, `joypad`) import none of the other modules; `bus` wires them and carries interrupt requests between them.

## Dependency rules (from `docs/ARCHITECTURE.md`)

- Everything a real Game Boy does lives in `gb-core`; hosts do presentation, pacing, input and storage.
- `gb-core` depends on no crate of this repository; every new external dependency needs a reason in the PR.
- `cpu` imports nothing but its own `Bus` trait (plus `bitflags`). Peripherals do not import each other.
- Public: `GameBoy` and the cartridge header types `CartridgeHeader` and `CartridgeError`; everything else is `pub(crate)`.
- Hosts depend on `gb-core` and never on each other.

## Public API after M2 (`lib.rs`)

| Item | Kind | Defined in |
| --- | --- | --- |
| `GameBoy<R, S>` | struct | `machine.rs` ([[machine module]]) |
| `CartridgeHeader` | struct, `parse(&[u8])`, `ram_size()`, `has_battery()` | `cartridge/header.rs` (module is private, type re-exported) |
| `CartridgeError` | enum, implements `Display` | `cartridge/mod.rs` ([[cartridge module]]) |
| `Buttons` | bitflags, the pressed set passed to `GameBoy::set_buttons` | `joypad.rs` ([[joypad module]]) |

`docs/ARCHITECTURE.md` now states this exactly: only `GameBoy` (from `machine`), the input type `Buttons` and the
cartridge header types `CartridgeHeader` and `CartridgeError` are public. Hosts need the header to size the RAM buffer before
constructing `GameBoy` (`tests/common/mod.rs` does exactly that).

## Files

| Path | Lines | Note |
| --- | --- | --- |
| `src/lib.rs` | 16 | module list and re-exports |
| `src/machine.rs` | 44 | [[machine module]] |
| `src/bus.rs` | 193 | [[bus module]] |
| `src/cpu/mod.rs`, `registers.rs`, `alu.rs`, `cb.rs`, `instructions.rs`, `tests.rs` | 199, 67, 244, 29, 298, 214 | [[cpu module]] |
| `src/cartridge/mod.rs`, `header.rs`, `mbc1.rs` | 147, 142, 100 | [[cartridge module]] |
| `src/timer.rs` | 117 | [[timer module]] |
| `src/serial.rs` | 64 | [[serial module]] |
| `src/ppu.rs` | 138 | [[ppu module]] |
| `src/interrupts.rs` | 60 | [[interrupts module]] |
| `src/dma.rs` | 50 | [[dma module]] |
| `src/joypad.rs` | 69 | [[joypad module]] |
| `tests/blargg.rs`, `tests/mooneye.rs`, `tests/joypad.rs`, `tests/common/mod.rs` | 101, 86, 82, 49 | [[Test suites]] |

Line counts are as of the M2 work (uncommitted); they are a size hint, not a contract.

## Planned modules not yet present

`apu`, `video` (pixel type `u16` RGB555, DMG palettes, conversions to RGBA8888 and RGB565), plus the
host API (`run_frame`, `VideoSink`, `AudioSink`) in `machine`. See [[ADR-0005 No framebuffer in the core]]
and [[Roadmap]].

## Conventions

- No comments and no doc comments in code. Register addresses, bit masks and timing constants are named
  constants; register layouts are `bitflags` types or enums.
- A new mapper is one module in `cartridge` and one enum variant. A new host is one crate. A new console model
  is one `Model` variant and one cargo feature.
- Items are `pub(crate)` unless the host needs them.
