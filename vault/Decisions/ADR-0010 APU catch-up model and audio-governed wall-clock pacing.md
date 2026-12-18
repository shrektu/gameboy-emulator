---
tags: [adr, decision, apu, pacing]
updated: 2026-12-16
---

# ADR-0010 APU catch-up model and audio-governed wall-clock pacing

Status: accepted (M6, 2026-12-16). Part of [[Home]]. Supersedes the pacing part of
[[ADR-0009 Wall-clock pacing until the APU exists]]. Related: [[ADR-0003 M-cycle CPU and scanline PPU]],
[[ADR-0005 No framebuffer in the core]], [[apu module]], [[gb-desktop audio module]].

## Context

`docs/ARCHITECTURE.md` says the APU is not ticked: it catches up when one of its registers is accessed and at the
end of a frame, and that the desktop emulation thread is paced by the fill level of the audio buffer. M5 paced by
the wall clock only because no audio existed ([[ADR-0009 Wall-clock pacing until the APU exists]]). M6 adds the
APU and an audio output and has to keep audio and video in step.

## Decision

**APU model.** The APU keeps `last_t_cycle` and runs `advance_to(now)` over the elapsed T-cycles. It is called on
every APU register access, before each frame-sequencer step, at the end of every `step` (since M12, so that a saved state never has a lagging APU) and
so inside `run_frame` and `skip_frame`. The frame sequencer (512 Hz) is driven by the timer's DIV bit-12 falling
edge (also on DIV writes), not by an APU clock of its own. Output is produced by an averaging downsampler and a
high-pass filter ([[apu module]]). The API is `GameBoy::new(rom, ram, sample_rate)`, `run_frame(&mut video, &mut
audio)`, `skip_frame(&mut audio)` and `gb_core::audio::{AudioSink, NullAudio, MIN_SAMPLE_RATE,
MAX_SAMPLE_RATE}`; samples from plain `step` calls are delivered at the next frame call.

**Desktop pacing.** Pacing stays the wall-clock deadline per frame of M5, plus an audio-queue governor: the target
queue is `max(3 GB frames, largest callback seen + 1 GB frame)`; the thread waits while the queue is above the
target and skips the sleep when it is below half the target. A 1 second stall watchdog and fatal stream errors mute
the stream and fall back to pure wall-clock pacing; `DeviceChanged` is nonfatal. Pause and stop mute the stream.

## Options considered

- Tick the APU every M-cycle (simpler, but costs every bus access on the handheld).
- Pace purely by the audio queue (what the architecture literally says).
- Wall clock plus a queue governor (chosen).

## Consequences

- The catch-up model keeps the cost proportional to T-cycles run once, and gives register accesses exact timing
  through `advance_to`; the 512-frame internal buffer is drained after every CPU step in a frame call.
- Review lessons (13 Codex rounds): pacing purely by the audio queue made the video bursty (frames arrived in
  bunches as the device callback drained the queue), which is why the wall-clock deadline stays as the base and the
  queue only governs it; and `rtrb::Producer::slots()` returns the free slots, not the queued ones, so the queued
  count is `capacity - slots()`.
- Deliberately rejected in review: sub-sample duty phase after power-on, one callback of already drained samples
  right after resume, and delivering `step` samples only at the next frame call.
- A host that calls only `step` must call a frame function (or accept delayed samples) to drain audio; the
  handheld host will need its own sink and pacing.
- Linux builds need ALSA development headers ([[Development]]).
- Open question: whether a host with a hardware audio clock (the handheld) should use the same governor.
