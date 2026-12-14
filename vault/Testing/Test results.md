---
tags: [testing, results]
updated: 2026-12-14
---

# Test results

Part of [[Home]]. Suite descriptions: [[Test suites]]. Status after six review rounds and a simplification pass for the
uncommitted M1 work on `feature/m1-cpu-bus-cartridge`, as reported by the coordinator (the tests were not re-run
while updating this vault).

## Status per suite

| Suite | Status | Detail |
| --- | --- | --- |
| SingleStepTests sm83 | Pass | All vectors pass except the two skipped files (`10.json`, `76.json`). The test asserts exactly 498 files and 498,000 cases |
| blargg cpu_instrs, individual | Pass | 11 of 11 |
| blargg cpu_instrs, combined | Pass | `cpu_instrs.gb` on MBC1 |
| blargg instr_timing, mem_timing | Not run | M2 |
| mooneye timer tests | Not run | M2 |
| dmg-acid2 | Not run | M3 |
| blargg dmg_sound | Not run | M6 |
| cgb-acid2 | Not run | M11 |

Quality gates run before the commit: clippy with `-D warnings`, aislop 100/100 and dupehound 0.0 percent
duplicates (as reported by the coordinator). CI state of the M1 work is unknown: the work is uncommitted, so
GitHub Actions has not run it. Open question:
whether `cargo fmt --check`, `cargo clippy -D warnings` and the three cross builds pass on the M1 code (record
the answer here after the first push).

## Speed measurement

Combined `cpu_instrs.gb` on the development PC, release build: 53.48 s of emulated time finished in 0.49 s,
about 108 times real time. This includes no PPU rendering and no APU. It is the first data point for
[[MCU performance]]; it does not transfer to a microcontroller (M4 measures that on RP2350 and RP2040 boards).
The harness limit is 60 s of emulated time, so the combined ROM uses about 89 percent of its budget in
emulated time (derived: 53.48 / 60).

## Known failing behaviour (not caught by any test)

The two defects listed here in the first draft of this note (dispatch shift overflow, lost TIMER interrupt after
a DIV or TAC write) were fixed in the M1 review rounds ([[SM83 CPU]], [[Timer]]). Behaviour that no test covers:

- Interrupt dispatch paths: cancelled dispatch, dispatch with the HALT bug armed, `EI; EI` (the vectors report
  no pending interrupts).
- The deferred TIMER interrupt after a DIV or TAC write.
- The `RomOnly` mapper path and MBC1 RAM (the blargg ROMs are MBC1 without RAM).
- Serial transfer cancellation.

Open question: add module-level regression tests for these through the public API (tests only after a module
works as a whole, see [[Development]]).

## History

- 2026-12-14: first run of all M1 suites on the development PC (entry in [[Changelog]]).
- 2026-12-14: after six review rounds the suites still pass; the whole test suite runs in about 3 s (the dev
  profile uses `opt-level = 1` because the ROM tests are too slow unoptimised).
