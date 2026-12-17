---
tags: [code, gb-web, web, audio]
updated: 2026-12-17
---

# gb-web audio module

Part of [[Home]]; see [[gb-web overview]]. File: `apps/gb-web/www/src/audio.ts`. The other end is the
[[gb-web audio-processor module]]. Decision: [[ADR-0012 Browser pacing audio transport and saves]].

## Responsibility

`WebAudioOutput` owns the `AudioContext`, sends samples to the AudioWorklet and tells the frame loop how much audio is
still queued.

## Items

- `init()`: creates the context and the worklet node once and returns the sample rate that the emulator must use. When
  the worklet cannot be loaded, the context is closed and the game runs without sound; the next ROM load tries again.
- `resume()`, `suspend()`, `isRunning()`: running means the context state is `running` and the worklet exists.
- `setStateChangeHandler(handler)`: called whenever the context starts or stops; [[gb-web main module]] uses it to switch
  the pacing mode.
- `push(samples)`: posts a `Float32Array` of interleaved stereo. The buffer is transferred, not copied.
- `clear()`: empties the worklet's queue when another game starts.
- `queuedFrames()`: the estimate that drives the pacing ([[gb-web emulator module]]).

## Queue estimate

The worklet reports its level only about every 20 ms, so the page fills in what happened since:

`queued = reported level + samples posted but not yet received - samples played since the report`

The played part comes from the audio clock (`currentTime` times the sample rate). The result is never negative.

`clear()` raises a generation number that travels with the message and comes back in each report, so reports from before
the clear are ignored.

## Known gaps

- One animation-frame stall longer than the buffered audio (about 50 ms at the minimum target) can underrun once.
  The pacing then raises the target.
- No volume control.
