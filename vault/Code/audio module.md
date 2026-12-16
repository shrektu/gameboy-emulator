---
tags: [code, audio, api]
updated: 2026-12-16
---

# audio module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/audio.rs` (12 lines). Public module (`pub mod
audio` in `lib.rs`). Design: [[ADR-0005 No framebuffer in the core]] (the planned `AudioSink`).

## Items

| Item | Definition |
| --- | --- |
| `MIN_SAMPLE_RATE` | 8,000 Hz |
| `MAX_SAMPLE_RATE` | 192,000 Hz |
| `trait AudioSink` | `fn samples(&mut self, frames: ...)`: a slice of stereo frames, each a pair of `i16` (left, right) |
| `NullAudio` | an `AudioSink` that discards everything |

The sample rate is an integer given to `GameBoy::new(rom, ram, sample_rate)` and clamped to the two limits by the
mixer ([[apu module]]). Hosts pass the rate of their output device.

## Delivery

`GameBoy::run_frame(&mut video, &mut audio)` and `skip_frame(&mut audio)` call `samples` after every CPU step and
at the end of the frame, with batches of at most 512 frames (the APU's internal buffer, `AUDIO_BUFFER_SIZE`).
Samples produced by plain `GameBoy::step` calls are delivered at the next frame call ([[machine module]]). A host
that does not want audio passes `NullAudio`.

## Tests

`tests/audio.rs` ([[Test suites]]): exactly zero samples for silence, about 803 samples per frame at 48 kHz, and
the decay of an enabled DAC.

## Known gaps

- Only 16-bit stereo; no mono or float output (hosts convert).
- The sink cannot signal back-pressure; the desktop host governs pacing from the queue level instead
  ([[gb-desktop audio module]]).
