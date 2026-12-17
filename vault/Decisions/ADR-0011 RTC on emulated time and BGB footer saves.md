---
tags: [adr, decision, rtc, saves]
updated: 2026-12-17
---

# ADR-0011 RTC on emulated time and BGB footer saves

Status: accepted (M7, 2026-12-16). Part of [[Home]]. Related: [[RTC]], [[MBC3]], [[cartridge module]],
[[gb-desktop battery module]], [[gb-desktop emulator module]], [[ADR-0001 Rust with one no_std core]],
[[ADR-0003 M-cycle CPU and scanline PPU]].

## Context

MBC3 cartridges with a timer (types 0x0F and 0x10) contain a real-time clock that keeps running while the console
is off. The core is `no_std`, has no clock and must give the same output for the same input
([[Goals]]); the test ROMs (`rtc3test`) need the clock to run in emulated time. The desktop host must keep the
clock across sessions and, ideally, share saves with other emulators.

## Options considered

- **Wall-clock RTC inside the core**: the core reads the host clock. Rejected: it breaks `no_std` and determinism,
  and the test ROMs (and screenshot tests that wait a fixed emulated time) could not run reproducibly.
- **Emulated-time RTC plus host-supplied elapsed time** (chosen).
- **Own save format for the clock**: simpler to write but no interoperability. Rejected in favour of the layout
  other emulators already use.

## Decision

- The core counts emulated time only: the bus ticks the cartridge every M-cycle, and the clock advances one step
  per 128 T-cycles (32,768 Hz). The core never reads a clock.
- Time that passes outside emulation is supplied by the host: `GameBoy::advance_rtc(seconds)` (does nothing while
  the clock is halted), `GameBoy::rtc()` to read the state and `GameBoy::set_rtc(state)` to restore it
  ([[machine module]]).
- The desktop host stores the clock in the 48-byte BGB and VBA-M footer after the RAM in the `.sav` (5 current
  registers, 5 latched registers as u32 little endian, then a u64 Unix timestamp); it also reads the 44-byte form
  with a u32 timestamp. On load it restores the state and advances it by the elapsed wall time with a saturating
  subtraction. It saves every 60 s (`RTC_SAVE_INTERVAL`), on pause, and on exit. While paused it adds the paused
  time (carrying the sub-second remainder) unless the clock is halted ([[gb-desktop emulator module]]).

## Consequences

- The core stays deterministic and testable; the `advance_rtc_public_api` test and `rtc3test` run without a
  clock.
- Saves from BGB or VBA-M can be loaded (and the reverse), subject to the registers being truncated to 8 bits
  and the sub-second counter not being stored.
- Each host must do its own bookkeeping of elapsed real time. Since M8 the footer code and
  the pause bookkeeping live in `gb-host` ([[gb-host overview]]) and the browser host stores the same format
  ([[ADR-0012 Browser pacing audio transport and saves]]); the handheld host still needs a time source and a store.
- A clock that advances by whole seconds on load can lose a fraction of a second per session.
- Open question: whether the handheld host should keep the clock with a hardware RTC or the same save footer.
