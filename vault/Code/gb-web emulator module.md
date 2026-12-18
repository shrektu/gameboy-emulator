---
tags: [code, gb-web, wasm, pacing]
updated: 2026-12-17
---

# gb-web emulator module

Part of [[Home]]; see [[gb-web overview]]. Files: `apps/gb-web/src/lib.rs` and `apps/gb-web/src/pacing.rs`.

## Responsibility

Wrap one `GameBoy` in a class that JavaScript can drive. It knows nothing about the page: time, the audio queue level
and save bytes come in as arguments, and pictures, samples and save bytes go out as return values.

## Emulator (exported class)

Times ending in `now_ms` are `performance.now()` values; `unix_secs` is `Date.now() / 1000`.

| Method (JavaScript name) | Behaviour |
| --- | --- |
| `new Emulator(rom, save, sampleRate, nowMs, unixSecs, colorizeMonochrome)` | parses the header, decodes the save if given, restores the clock; with `colorizeMonochrome` true the machine is built on `Model::Cgb`, so a monochrome ROM runs in the DMG compatibility mode (otherwise `GameBoy::new`); throws a text on a bad ROM or a save of the wrong size |
| `title()` | the header title, up to the first byte that is not printable ASCII |
| `hasBattery()` | whether the cartridge keeps a save; without a battery the save methods return nothing |
| `setButton(button, pressed)` | changes one button; `Button` is the second exported type |
| `setAudioActive(active)` | chooses between the two pacing modes below |
| `run(nowMs, audioQueuedFrames)` | emulates the frames that are due; true when there is a new picture; does nothing while paused |
| `frame()` | a copy of the RGBA picture |
| `takeAudio()` | the samples since the last call, interleaved stereo `f32` |
| `setPaused(paused, nowMs, unixSecs)`, `isPaused()` | pause; on resume the paused time is added to the cartridge clock |
| `pollSave(nowMs, unixSecs)` | save bytes when an autosave is due, otherwise nothing; nothing while paused |
| `flushSave(nowMs, unixSecs)` | save bytes when there is anything unsaved; always for a cartridge with a clock |
| `exportSave(unixSecs)` | the current save bytes, without marking them as saved |
| `saveFailed()` | the page could not store the last save; the next check returns it again |

Save bytes, autosave timing and the pause clock come from [[gb-host overview]]. `pollSave` and `flushSave` mark the data
as saved before the page has written it, which is why `saveFailed` exists.

Flushing or exporting during a pause first brings the cartridge clock up to date (`sync_paused_rtc`). Otherwise the
file would combine the clock from the start of the pause with a fresh timestamp and lose the time in between. The
pause is measured in Unix time, not in `performance.now()`
([[ADR-0012 Browser pacing audio transport and saves]]).

## Pacing (`Pacer`)

The page calls `run` once per animation frame. Displays rarely run at the Game Boy's 59.7 frames per second, so the
number of frames per call varies.

**Audio running.** `audio_frames_to_run` fills the audio queue up to a target:

- the target is the longest interval between two calls seen in the current 5 s window (`DECAY_WINDOW`) plus one Game
  Boy frame, but at least 3 frames (`PACING_TARGET_FRAMES`, about 50 ms) and at most 8 (`MAX_AUDIO_TARGET_FRAMES`,
  about 134 ms);
- queue at or above the target: no frame; below it: the missing amount rounded up to whole frames, at most 8;
- every due frame except the last runs through `skip_frame`, so only one picture is rendered per call.

A slow or irregular page therefore gets a longer queue, and the target can shrink again when the window ends.

**Audio not running.** Frames follow a wall-clock deadline that advances by the T-cycles each frame really took. One
call runs at most 4 frames (`MAX_FRAMES_BEHIND`); if it is still behind after that, the deadline restarts from now. No
samples are produced in this mode.

Each audio-paced call also moves the deadline, so switching to the wall clock does not cause a burst of frames. Resuming
from a pause resets the deadline and forgets the last call time, so a pause does not count as a long interval.

## Tests

Native tests in `lib.rs`, run by `cargo test --workspace` ([[Test suites]]):

- `wall_clock_pacing_renders_about_60_fps_and_caps_catchup`: calls every 16.7 ms give 55 to 62 pictures per second and
  no samples; with audio switched on, samples arrive.
- `audio_governor_skips_when_full_and_refills_when_empty`: a full queue runs nothing, an empty one gets about 3 frames
  of samples, and calls every 66 ms still give about 60 frames per second.
- `mbc3_flush_save_roundtrip_advances_rtc`: a save opened 3,605 s later has a clock advanced by 3,605 s.

## Known gaps

- The target reacts to a stall only after it happened: one animation-frame stall longer than the buffered audio can
  cause one gap in the sound.
- `title()` reads all 16 title bytes. Later cartridges store a manufacturer code in four of them, so
  the code can show up at the end of the title ([[Cartridge header]]).
- `frame()` and `takeAudio()` copy their data on every call.
