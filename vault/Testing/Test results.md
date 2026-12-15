---
tags: [testing, results]
updated: 2026-12-15
---

# Test results

Part of [[Home]]. Suite descriptions: [[Test suites]]. Status for the M2 work on
`feature/m2-timing-dma-joypad` (uncommitted, 2026-12-15), as reported by the coordinator; the tests were not
re-run while updating this vault. M1 is merged (PR #1, CI green).

## Status per suite

| Suite | Status | Detail |
| --- | --- | --- |
| SingleStepTests sm83 | Pass | All 498,000 vectors (498 files; `10.json` and `76.json` skipped); the test asserts the exact counts |
| blargg cpu_instrs | Pass | 12 of 12 (11 individual and the combined ROM) |
| blargg instr_timing | Pass | 1 of 1 (new in M2) |
| blargg mem_timing | Pass | 4 of 4: three individual ROMs and the combined ROM (new in M2) |
| mooneye timer | Pass | 13 of 13 (9 passed before M2, the TIMA reload ROMs need the M2 timer) |
| mooneye interrupts and instruction timing | Pass | 30 ROMs, list in `tests/mooneye.rs` ([[Test suites]]), including `interrupts/ie_push` |
| mooneye OAM DMA | Pass | 5 of 5 |
| joypad (own ROMs) | Pass | 3 of 3 |
| mooneye `di_timing-GS`, `halt_ime1_timing2-GS` | Not targeted | need exact VBlank timing, moved to M3 |
| mooneye `oam_dma/sources-GS` | Not targeted | needs MBC5, moved to M7 |
| mooneye `boot_div-*`, `boot_hwio-*`, `boot_regs` for dmg0, mgb, sgb | Not targeted | APU register reads (M6) or other models; the core models the DMG ABC post-boot state |
| dmg-acid2 | Not run | M3 |
| blargg dmg_sound | Not run | M6 |
| cgb-acid2 | Not run | M11 |

The whole suite runs in about 4 s. Quality gates for M2: aislop 100/100, dupehound 0.0 percent duplicates.
CI for M1 was green on `master` (PR #1). Open question: CI state of the M2 branch (record after the first push).

Recon before M2 (M1 core against candidate ROMs, probe program outside the repo): passing already were blargg
`instr_timing` and `mem_timing`, 9 of 13 mooneye timer ROMs and most mooneye interrupt ROMs; failing were the
TIMA reload delay (4 timer ROMs), `ie_push` and about 12 instruction-timing ROMs that rely on OAM DMA.
`di_timing-GS` and `halt_ime1_timing2-GS` passed before M2 only because two errors cancelled (VBlank requested
too early, interrupts sampled too late).

## Speed measurement

Measured at M1 (before the M2 timer and dispatch changes; not repeated since): combined `cpu_instrs.gb` on the development PC, release build: 53.48 s of emulated time finished in 0.49 s,
about 108 times real time. This includes no PPU rendering and no APU. It is the first data point for
[[MCU performance]]; it does not transfer to a microcontroller (M4 measures that on RP2350 and RP2040 boards).
The harness limit is 60 s of emulated time, so the combined ROM uses about 89 percent of its budget in
emulated time (derived: 53.48 / 60).

## Known failing behaviour (not caught by any test)

Behaviour that no test covers (the dispatch and timer paths are now checked by mooneye ROMs, see above):

- Dispatch with the HALT bug armed (the vectors report no pending interrupts; no mooneye ROM is known to cover it).
- Timer registers in isolation (no unit test).
- OAM DMA from source pages 0xFE and 0xFF (the WRAM mirror choice; no ROM is known to check it).
- The `RomOnly` mapper path and MBC1 RAM (the blargg ROMs are MBC1 without RAM).
- Serial transfer cancellation.

Open question: add module-level regression tests for these through the public API (tests only after a module
works as a whole, see [[Development]]).

## History

- 2026-12-14: first run of all M1 suites on the development PC (entry in [[Changelog]]).
- 2026-12-14: after six review rounds the suites still pass; the whole test suite runs in about 3 s (the dev
  profile uses `opt-level = 1` because the ROM tests are too slow unoptimised).
- 2026-12-15: M2 suites added (blargg `instr_timing`, `mem_timing`, mooneye timer, interrupt and OAM DMA ROMs, joypad tests); all pass; suite runtime about 4 s.
