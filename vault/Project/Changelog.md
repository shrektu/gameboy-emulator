---
tags: [project, changelog]
updated: 2026-12-14
---

# Changelog

Part of [[Home]]. One entry per commit, newest first: what changed and why, linked to the notes it touched.
Rule: every commit adds an entry here (see [[Development]]).

## Unreleased (feature/m1-cpu-bus-cartridge)

Milestone M1 ([[Roadmap]]): the first working core, final state after six review rounds and a simplification
pass. Uncommitted at the time of writing; the README ticks M1 because this commit completes it.

- Added the emulation core modules in `crates/gb-core/src`: `cpu/` (SM83 interpreter, ALU, CB prefix,
  registers), `bus.rs`, `cartridge/` (header parsing, ROM only and MBC1), `timer.rs`, `serial.rs`,
  `interrupts.rs`, `machine.rs` and a stub `ppu.rs`. Why: M1 needs a CPU that passes the instruction tests
  with M-cycle accuracy. Notes: [[gb-core overview]], [[cpu module]], [[bus module]], [[cartridge module]],
  [[timer module]], [[serial module]], [[interrupts module]], [[machine module]], [[ppu module]];
  hardware background in [[SM83 CPU]], [[Memory map]], [[Cartridge header]], [[MBC1]], [[Timer]],
  [[Serial port]], [[Interrupts]], [[PPU timing]].
- Public API: `GameBoy::new`, `step`, `take_serial_output`, `cartridge_ram`, plus the `CartridgeHeader` and
  `CartridgeError` re-exports. `docs/ARCHITECTURE.md` now says exactly that ("Only `GameBoy` (from `machine`)
  and the cartridge header types `CartridgeHeader` and `CartridgeError` are public.").
- Fixed in review (each confirmed in code first): `EI; EI` no longer restarts a pending enable; dispatch with
  the HALT bug armed clears the bug and pushes the HALT address; dispatch whose PC push overwrote IE with
  nothing pending jumps to 0x0000 (`CANCELLED_DISPATCH_VECTOR`) instead of panicking; a TIMA overflow caused by
  a DIV or TAC write raises TIMER on the next tick (`overflow_pending`); MBC1 bank count comes from the header
  ROM size; MBC1 rejects ROM above 2 MiB and RAM above 32 KiB; cartridges without a mapper accept ROM size
  code 0 (32 KiB) and RAM up to 8 KiB; types 0x00 and 0x01 have no RAM chip, so their header RAM size code is
  ignored and their RAM size is 0 (lenient: such ROMs are not rejected; reads give 0xFF, writes are lost); a serial transfer runs only while SC bits 7 and 0 are both set; the
  post-boot F register is 0xB0, or 0x80 when header byte 0x014D is 0x00 (applied in `GameBoy::new`). Notes:
  [[SM83 CPU]], [[Interrupts]], [[Timer]], [[MBC1]], [[Cartridge header]], [[Serial port]],
  [[ADR-0007 Post-boot state instead of a boot ROM]].
- Review loop: six Codex rounds in total. Round 6 found nothing in the core; two script findings were rejected
  (a fixture deleted by hand while `.pin` stays makes the tests fail loudly, fix is to delete `test-roms/` and
  rerun; an interruption between `rm` and `mv` removes the `.pin` with the directory, so the next run
  refetches).
- Review findings rejected for M1, recorded as known gaps: STOP does not reset DIV and is modelled as HALT
  (real STOP comes with the CGB speed switch in M11); MBC1M multicarts are not detected; SB changes only when
  the whole transfer ends; serial output is a single slot the host must drain after every step (a serial sink
  comes with `run_frame` in M3).
- Simplification pass: pair helpers `read_rr`/`write_rr` with `enum FourthPair { Sp, Af }`; `jump`,
  `jump_relative`, `call`, `ret` helpers; shared `low_field`/`middle_field` in `cpu/mod.rs`; the timer's
  `falling_edge_overflows` helper; `bus` imports `ROM_END`, `RAM_START`, `RAM_END` from `cartridge`. Gates:
  dupehound 0.0 percent, aislop 100/100.
- Added the tests: `cpu/tests.rs` (SingleStepTests runner with a cycle-recording bus, now asserting exactly 498
  files and 498,000 cases) and `tests/blargg_cpu_instrs.rs` (12 ROMs). Added `scripts/fetch-test-roms.sh`
  (pinned downloads; each part is downloaded, verified and extracted in a temp directory before the old directory is removed and the new one moved in; a `.pin` file per part so a pin change refetches). Notes:
  [[Test suites]], [[Test results]], [[ADR-0006 Test ROMs downloaded never committed]].
- CI (`.github/workflows/ci.yml`) now caches `test-roms` and runs the fetch script before `cargo test`
  ([[Development]]). `Cargo.toml` gained `[profile.dev] opt-level = 1` because the ROM tests are too slow
  unoptimised; the whole suite now runs in about 3 s. `crates/gb-core/Cargo.toml` gained `bitflags` 2.13
  (no default features) and the dev-dependencies `serde` 1.0.230 and `serde_json` 1.0.157; `Cargo.lock`
  resolved `bitflags` 2.13.2. `lib.rs` changed from `#![no_std]` to `#![cfg_attr(not(test), no_std)]` so the
  unit tests can use `std`.
- `README.md` status moved to M1 (ticked) and `docs/ARCHITECTURE.md` went from "proposed" to "approved on
  2026-12-14"; the `Bus` trait description changed from `read, write, tick` to `read, write, idle, pending
  interrupts`, the timing section says each `read`, `write` and `idle` is one M-cycle, and the public API
  sentence was made exact.
- Core starts in the post-boot state without a boot ROM ([[ADR-0007 Post-boot state instead of a boot ROM]]).
- Results: all SingleStepTests vectors pass except the skipped 0x10 and 0x76 files; all 12 `cpu_instrs`
  ROMs pass; the combined ROM ran 53.48 s of emulated time in 0.49 s in a release build before the review
  rounds ([[Test results]]).
- Known gaps for later milestones: no PPU rendering, no STAT modes, no LYC compare, no OAM DMA, VRAM and OAM
  always accessible, no joypad, no APU, no MBC2/3/5, no TIMA reload delay ([[Roadmap]]).
- Created this vault: [[Home]], [[Goals]], [[Roadmap]], [[Glossary]], seven ADRs, hardware and code notes,
  testing and research notes, [[Development]]; `.gitignore` gained two lines for Obsidian workspace files.
  Updated after the review rounds to match the final code.
- Decisions recorded from the 2026-12-14 planning session: [[ADR-0001 Rust with one no_std core]],
  [[ADR-0002 RP2350 as first handheld MCU]], [[ADR-0003 M-cycle CPU and scanline PPU]],
  [[ADR-0004 Browser host without egui]], [[ADR-0005 No framebuffer in the core]]; research in
  [[MCU performance]], [[Prior art]], [[Toolchain and crates]].

## 208a179 - 2026-12-14 - Add workspace skeleton and architecture document

Milestone M0 ([[Roadmap]]): the repository skeleton.

- Added the Cargo workspace (`resolver = "3"`, edition 2024, `members = ["crates/*"]`), the `gb-core` crate
  as an empty `no_std` library (`lib.rs` with the single line `#![no_std]`), workspace lints (`unsafe_code = "forbid"`, clippy
  `all` at warn) and release profile (`lto = true`, `codegen-units = 1`).
- Added `rust-toolchain.toml` pinning the toolchain and the three cross targets.
- Added CI: fmt, clippy with `-D warnings`, tests and the three cross builds (thumbv6m, thumbv8m.main,
  wasm32) that keep the core portable ([[Development]]).
- Added `docs/ARCHITECTURE.md` (goals, layout, module table, host API, timing, dependency rules, hosts,
  tests, conventions) and `README.md` with the roadmap. Why: fix the design before writing code
  ([[gb-core overview]], [[Goals]]).
