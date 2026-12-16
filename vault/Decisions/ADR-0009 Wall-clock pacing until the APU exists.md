---
tags: [adr, decision, pacing, desktop]
updated: 2026-12-16
---

# ADR-0009 Wall-clock pacing until the APU exists

Status: accepted, approved by Sebastian on 2026-12-15; superseded in M6 by [[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]
(the wall-clock deadline remains the base of the pacing, the audio queue now governs it). Part of [[Home]]. Related: [[gb-desktop overview]],
[[gb-desktop emulator module]], [[Roadmap]] (M5, M6), `docs/ARCHITECTURE.md`.

## Context

`docs/ARCHITECTURE.md` says the desktop emulation thread is paced by the fill level of the audio buffer. M5 ships
before the APU (M6), so there is no audio buffer to pace by, yet the desktop app must run at the console's speed.

## Options considered

- Wait for M6 and ship M5 without pacing (the emulation would run as fast as the PC allows).
- Pace by the wall clock in M5 and switch to audio-buffer pacing in M6.

## Decision

In M5 the emulation thread is paced by the wall clock. It keeps a deadline: after each `run_frame` it sleeps until
the deadline and advances it by the duration of the T-cycles that frame actually ran (at 4,194,304 Hz, 70,224
T-cycles for a normal frame). If the thread is more than 4 frames behind, the deadline restarts from now so it
does not try to catch up. M6 switches to audio-buffer pacing as the architecture intends. `docs/ARCHITECTURE.md`
now says: until the APU exists in M6 the app is paced by the wall clock, one frame per 70,224 T-cycles.

## Consequences

- The deadline is advanced by the cycles actually run, so an LCD-off frame (at least 70,224 T-cycles) and frame
  lengths that vary stay at real speed.
- Wall-clock pacing can drift against the display's refresh rate; accepted until audio pacing replaces it.
- A slow host never skips frames yet; `skip_frame` is available in the core ([[machine module]]) for M6 or the
  handheld.
- The pacing code in `run_loop` is to be replaced in M6, not extended.
