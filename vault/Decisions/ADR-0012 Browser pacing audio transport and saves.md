---
tags: [adr, decision, web, pacing, audio, saves]
updated: 2026-12-17
---

# ADR-0012 Browser pacing audio transport and saves

Status: accepted (M8, 2026-12-17). Part of [[Home]]. Builds on [[ADR-0004 Browser host without egui]],
[[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]] and
[[ADR-0011 RTC on emulated time and BGB footer saves]]. Code: [[gb-web overview]], [[gb-host overview]].

## Context

The desktop host runs the core on its own thread and can sleep between frames. In the browser the page gets a callback
per displayed frame, must never block, and gets no callbacks while it is hidden. Three questions follow: how many frames
to emulate per callback, how samples reach the audio thread, and where saves live.

Two limits come from the platform:

- `Instant::now` and `SystemTime::now` do not work on `wasm32-unknown-unknown`.
- `SharedArrayBuffer` is available only to pages served with the COOP and COEP response headers. Static hosting such as
  GitHub Pages, where the page is meant to go, cannot set them.

## Options

- **Pacing**: one emulated frame per animation frame (wrong speed on any display that is not at 59.7 Hz); the wall clock
  alone (drifts against the audio clock, so the queue slowly runs empty or full); filling the audio queue to a target
  (chosen, with the wall clock when audio is off).
- **Audio transport**: a ring in a `SharedArrayBuffer`, or `postMessage` to the worklet (chosen).
- **Time during a pause**: `performance.now()`, or Unix time (chosen).
- **Save key**: the file name or the title (both can clash or change), or a hash of the ROM (chosen).

## Decision

- **Hosts pass the time in.** `gb-host` and `gb-web` never read a clock. The page passes `performance.now()` for pacing
  and save intervals, and Unix time for save timestamps.
- **Pacing is in Rust** (`apps/gb-web/src/pacing.rs`), where it can be tested without a browser. With audio running,
  each callback fills the queue to a target that grows with the longest recent interval between callbacks, between 3
  and 8 frames. Without audio it follows a wall-clock deadline ([[gb-web emulator module]]).
- **Samples travel by `postMessage`** with transferred buffers. The worklet reports its level about every 20 ms and the
  page estimates the level in between ([[gb-web audio module]]).
- **A pause is measured in Unix time.** `performance.now()` can stop while the computer sleeps. A game paused before
  closing the laptop would then lose that time on its cartridge clock.
- **Saves are in IndexedDB under the ROM's SHA-256**, in the `.sav` format of the desktop. Export and import use the same
  bytes, so a save moves between the two hosts as a file ([[gb-web storage module]]).
- **The page requires a secure context** (HTTPS or `localhost`), because AudioWorklet and `crypto.subtle` need one.

## Consequences

- The page can be hosted as plain static files with no special headers.
- A message takes longer to arrive than a write to shared memory, so the queue needs some reserve: about 50 ms at the
  minimum target. One stall longer than the buffered audio can still cause one gap.
- The pause clock follows the computer's clock: changing that clock during a pause changes the cartridge clock too. Moving
  it back adds nothing (the subtraction saturates).
- The desktop host still measures pauses with `Instant` ([[gb-desktop emulator module]]). It was left as it is in M8.
- IndexedDB writes finish later than the call that starts them, so saving when the page closes is best effort, and two
  tabs with the same ROM can overwrite each other's save.
- Open question: whether two tabs need a lock.
