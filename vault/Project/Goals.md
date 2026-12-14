---
tags: [project, goals]
updated: 2026-12-14
---

# Goals

Part of [[Home]]. Source: `README.md` and `docs/ARCHITECTURE.md` (approved 2026-12-14).

## What the project is

A Game Boy emulator written in Rust around one portable core. The same `no_std` crate (`gb-core`, see
[[gb-core overview]]) runs on three hosts:

1. Desktop: eframe/egui window and debugger, cpal audio, gilrs gamepads.
2. Browser: WebAssembly library built with wasm-bindgen plus a TypeScript page (see
   [[ADR-0004 Browser host without egui]]).
3. Handheld: firmware on a microcontroller, RP2350 first and STM32H7 second (see
   [[ADR-0002 RP2350 as first handheld MCU]] and [[MCU performance]]).

The emulation core is written in-house because it is the point of the project. Everything around it
(windowing, audio, HAL, wasm glue, SD card, tests) comes from libraries (see [[Toolchain and crates]] and
[[Prior art]]).

## Properties the core must keep

- `no_std`, no allocator, no `unsafe` (enforced by `unsafe_code = "forbid"` in the workspace lints), no
  floating point, no I/O, no clock. The same inputs always give the same outputs.
- Original Game Boy (DMG) first. Game Boy Color (CGB) arrives behind a cargo feature and must not change the
  host API (milestone M11 in [[Roadmap]]).
- Accuracy target: CPU exact to the M-cycle, scanline PPU renderer ([[ADR-0003 M-cycle CPU and scanline PPU]]).
- The core never panics on anything a guest program or a ROM file can do (stated in `docs/ARCHITECTURE.md`).
  The one known violation after the first M1 draft (interrupt dispatch shift overflow) was fixed in the M1
  review ([[SM83 CPU]]).
- No comments in code and no `///` doc comments; knowledge lives in this vault and in `docs/`.

## Non-goals and constraints

- No commercial ROMs and no Nintendo boot ROM are committed, now or later ([[ADR-0006 Test ROMs downloaded never committed]],
  [[ADR-0007 Post-boot state instead of a boot ROM]]).
- A pixel-FIFO PPU is not planned: it would rule out RP2040 and put RP2350 at risk. The `ppu` module is
  designed so a FIFO renderer could replace the scanline renderer later without touching other modules.
- The repository is private for now with no licence. MIT OR Apache-2.0 is proposed for the day it goes
  public. Open question: final licence choice.
- Main branch is `master`; work happens on `feature/*` branches from `master` (see [[Development]]).

## Definition of success

Each milestone in [[Roadmap]] has a measurable exit criterion, mostly a named test ROM or an acid test that
must pass (see [[Test suites]]). The long-term target is a playable handheld (M10, PCB at M13).
