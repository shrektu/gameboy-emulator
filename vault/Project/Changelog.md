---
tags: [project, changelog]
updated: 2026-12-15
---

# Changelog

Part of [[Home]]. One entry per commit, newest first: what changed and why, linked to the notes it touched.
Rule: every commit adds an entry here (see [[Development]]).

## Unreleased (feature/m2-timing-dma-joypad)

Milestone M2 ([[Roadmap]]): exact timer and interrupt timing, OAM DMA, joypad. Implemented and uncommitted on
2026-12-15; the README ticks M2 and `docs/ARCHITECTURE.md` already describes the `dma` module and the public
`Buttons` type.

- Recon first: the M1 core was run against candidate ROMs with a throw-away probe program outside the repo.
  Already passing: blargg `instr_timing` and `mem_timing`, 9 of 13 mooneye timer ROMs, most mooneye interrupt
  ROMs. Failing: the TIMA reload delay (4 timer ROMs), `ie_push`, and about 12 instruction-timing ROMs that
  rely on OAM DMA. M2 was scoped by that list ([[Development]]).
- Timer ([[timer module]], [[Timer]]): `Timer::tick()` is now one tick per M-cycle (counter + 4) instead of a
  loop over T-cycles. After an overflow TIMA reads 0 for one M-cycle, then TMA is loaded and TIMER is
  requested in that reload cycle. A TIMA write in the reload cycle is ignored, a TIMA write in the overflow
  cycle cancels the reload and the interrupt, a TMA write in the reload cycle also lands in TIMA. This replaced
  `overflow_pending`. Sources: mooneye-gb `core/src/hardware/timer.rs` and the tests `timer/rapid_toggle`,
  `tima_reload`, `tima_write_reloading`, `tma_write_reloading`.
- Interrupt dispatch ([[cpu module]], [[SM83 CPU]], [[Interrupts]]): interrupts are sampled during the opcode
  fetch cycle, after its tick. Root cause found with `rapid_toggle`: the old code sampled before the fetch and
  entered the handler one `DEC BC` late (BC = 0xFFD8 instead of 0xFFD9). Dispatch is now: the fetch read
  (discarded, PC unchanged), idle, idle, push PC high, sample IE and IF, push PC low, then the vector or
  0x0000. This implements `ie_push` rounds 1, 3 and 4: IE written by the high-byte push cancels, IE written by
  the low-byte push is too late, with two pending the other one is taken. Sources: mooneye-gb `core/src/cpu.rs`
  and `acceptance/interrupts/ie_push.s`.
- OAM DMA (new [[dma module]], [[OAM DMA]], [[bus module]]): `dma.rs` holds register 0xFF46 and the state
  machine; the bus drives it at the start of every M-cycle, copies one byte per M-cycle, returns 0xFF for OAM
  reads and ignores OAM writes while active. Sources at 0xE000 and above mirror WRAM. FF46 reads back the last
  write (0xFF after boot). The dead DMA register was removed from `ppu.rs` ([[ppu module]]). Source:
  mooneye-gb `core/src/hardware.rs`.
- Joypad (new [[joypad module]], [[Joypad]], [[machine module]]): public `Buttons` bitflags and
  `GameBoy::set_buttons`; P1 at 0xFF00 with select bits 4-5; the JOYPAD interrupt fires on a 1-to-0
  transition of P10-P13, evaluated on button changes and on P1 writes (Codex round 1 finding; mooneye-gb
  simplifies this to "any key press", Pan Docs describes the line edge). The negative joypad test was
  mutation-checked.
- Tests ([[Test suites]], [[Test results]]): `tests/blargg_cpu_instrs.rs` was replaced by `tests/blargg.rs`
  (17 ROMs), `tests/mooneye.rs` (13 timer ROMs, 30 interrupt and instruction timing ROMs, 5 OAM DMA ROMs),
  `tests/joypad.rs` (3 tests) and shared helpers in `tests/common/mod.rs`. All 498,000 SingleStepTests
  vectors still pass; the suite runs in about 4 s.
- Moved out of M2 ([[Roadmap]]): `di_timing-GS` and `halt_ime1_timing2-GS` passed before M2 only because two
  errors cancelled (VBlank requested too early by the M1 line counter, interrupts sampled too late); they need
  exact VBlank timing and move to M3. `oam_dma/sources-GS` needs MBC5 and moves to M7. `boot_div-*`,
  `boot_hwio-*` (APU register reads, M6) and the `boot_regs` variants for dmg0, mgb and sgb are not targeted;
  the core models the DMG ABC post-boot state.
- Review: three Codex rounds (round 1: joypad edge rule; round 2: the negative joypad test cleared IF after
  the press, so it could not fail; round 3: clean), then a simplification pass (shared falling-edge helpers in
  timer and joypad, `Dma::next_transfer`, shared test helpers in `tests/common`, one parameterised joypad
  program). Gates: aislop 100/100, dupehound 0.0 percent.
- Docs: `README.md` status moved to M2 (ticked); `docs/ARCHITECTURE.md` gained the `dma` row, and its
  dependency rule lists `dma` among the peripherals and `Buttons` among the public types.
- Vault updated for M2: new notes [[OAM DMA]], [[Joypad]], [[dma module]], [[joypad module]]; changed notes
  [[Timer]], [[Interrupts]], [[SM83 CPU]], [[Memory map]], [[PPU timing]], [[timer module]], [[cpu module]],
  [[bus module]], [[machine module]], [[ppu module]], [[gb-core overview]], [[Test suites]], [[Test results]],
  [[Roadmap]], [[Glossary]], [[Home]], [[Development]].

## bdbc16d - 2026-12-14 - Add SM83 CPU, cartridge, bus and vault (PR #1)

Merged into `master` as PR #1 (merge commit `064b81f`, CI green). Milestone M1 ([[Roadmap]]): the first working
core, final state after six Codex review rounds and a simplification pass; the README ticks M1.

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
