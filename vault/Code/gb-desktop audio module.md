---
tags: [code, gb-desktop, audio, pacing]
updated: 2026-12-17
---

# gb-desktop audio module

Part of [[Home]]; see [[gb-desktop overview]]. Files: `apps/gb-desktop/src/audio.rs` (271 lines, the cpal output)
and the audio governor inside `apps/gb-desktop/src/emulator.rs` ([[gb-desktop emulator module]]). Decision:
[[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]; it replaces the M5 pacing of
[[ADR-0009 Wall-clock pacing until the APU exists]]. Core side: [[audio module]], [[apu module]].

## audio.rs: output stream

- Dependencies: cpal 0.18 and rtrb 0.4 ([[Toolchain and crates]]).
- `AudioOutput::open() -> Result<(AudioOutput, Producer<[i16; 2]>), AudioError>`: opens the default output device,
  selects a config, creates an `rtrb` single-producer single-consumer ring of 1 second of frames
  (`RING_DURATION_MS`), builds a stream for the device's sample format and starts it. `sample_rate()` gives the
  chosen rate, which the emulator passes to `GameBoy::new`; `flags()` returns the shared `AudioFlags`.
- Config selection (`select_output_config`): the device default is used when its rate is within the core's
  8,000-192,000 Hz range and its format is handled; otherwise all handled formats are searched for a range that
  contains 48,000 Hz (preferring the default's format first), else the highest rate in a range clamped to
  192,000 Hz (`pick_rate_from_ranges`). Handled formats are i8, i16, i32, i64, u8, u16, u32, u64, f32 and f64:
  every format convertible from `i16` (`T: SizedSample + FromSample<i16>`).
- The callback (`write_audio`) records the largest callback size seen, outputs silence when muted (draining the
  ring), and otherwise pops one frame per output frame, writing silence on underrun. Mono devices get the
  average of left and right; extra channels beyond stereo are silent (`write_frame`).
- `AudioFlags` (atomics shared with the emulation thread): `muted`, `failed`, `callback_frames` (maximum).
  `fail()` mutes and marks failure. Stream errors print and call `fail()` unless the kind is `DeviceChanged`,
  which is nonfatal.
- `AudioError`: `NoDevice`, `Config`, `UnsupportedFormat`, `UnsupportedSampleRate`, `BuildStream`, `PlayStream`
  with `Display`. When opening fails the emulator prints the error and runs without audio at the default 48,000 Hz
  sample rate.

## Pacing in emulator.rs

- `RingAudioSink` pushes each frame into the ring (frames are dropped when the ring is full). `AudioState`
  holds the sink, the flags, `base_target_frames` (3 GB frames, `PACING_TARGET_FRAMES`) and the samples of one GB
  frame; `queued_frames()` is `capacity - producer.slots()` (rtrb's `slots()` returns the **free** slots, not the
  queued ones); `target_frames()` is `max(base target, largest callback seen + one GB frame)` capped at the ring
  capacity minus one GB frame.
- `Session::run` (in `session.rs`, [[gb-desktop session module]]) calls `sink.render_frame(&mut gb, &mut a.sink)` (`RgbaVideoSink` from [[gb-host overview]]) while audio is
  active and passes `NullAudio` otherwise.
- After each frame: when the queue is below half of the target (`AUDIO_CATCHUP_DIVISOR` 2) the wall-clock deadline
  is reset and no sleep happens; otherwise `sleep_wall_clock` (the M5 deadline logic, reset when more than 4
  frames behind) runs, then `wait_for_audio` sleeps in 1 ms steps while the queue is above the target.
- Stall watchdog: `wait_for_audio` tracks progress; if the queue has not shrunk for 1 second
  (`AUDIO_STALL_TIMEOUT`) it prints "audio output stalled; falling back to wall-clock pacing" and calls `fail()`.
  Fatal stream errors do the same through the stream error callback; after a failure the loop passes `NullAudio`
  and paces by the wall clock only.
- Pause and stop mute the stream (`set_muted` in `session.rs`, called from `set_paused` and `shut_down`); resuming unmutes it.

## Tests

None for the desktop audio path (no audio device is assumed in tests); manual check pending ([[Test results]]).

## Known gaps

- One callback of samples that were already drained is audible right after resume (rejected in review).
- No volume control, no device selection, no latency setting.
- Audio is not checked automatically; behaviour with unusual devices (for example only one non-default format) is
  covered by the selection code but not by a test.
