---
tags: [code, gb-desktop, threads]
updated: 2026-12-16
---

# gb-desktop emulator module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/emulator.rs` (534 lines).

## Responsibility

Run one `GameBoy` on its own thread, pace it, feed the audio ring, hand frames to the UI and keep the battery save. Public surface:
`EmulatorHandle`, `Command`, `StartError`, `FRAME_BYTE_LEN`.

## Types

- `Command { SetButtons(Buttons), SetPaused(bool), Stop }`.
- `StartError { Io(std::io::Error), Cartridge(CartridgeError) }` with a `Display` ("failed to read ROM: ..." or
  "invalid ROM: ...").
- `RgbaVideoSink`: a `VideoSink` writing RGBA8888 rows (`to_rgba8888`) into a `160 * 144 * 4` byte buffer; it
  remembers whether any line arrived (`delivered_any`) and can `fill_white` (shade 0 of `DMG_SHADES`).
- `BatteryState { path, last_saved, last_check, warning }`: `maybe_save(ram)` (only after `SAVE_INTERVAL` of 2 s)
  and `save_if_dirty(ram)`; a failed store sets the shared warning and prints to stderr, a success clears it.
- `EmulatorHandle { tx, frame, save_warning, join }`: `start(rom_path, ctx: Option<egui::Context>)`,
  `save_warning()`, `set_buttons`, `set_paused`, `copy_frame(&mut Vec<u8>)`, `stop() -> Option<String>` (sends
  `Stop`, joins the thread, returns the last warning). `Drop` calls `stop`.

## start

Reads the ROM, parses the header, builds the save path (`battery::save_path`), loads the save only when the
header has a battery and RAM (`battery::load`, [[gb-desktop battery module]]), otherwise uses zeroed RAM with
saving disabled. Builds `GameBoy`, creates the shared frame and warning, and spawns `run_loop`.

## run_loop

- Constants: `T_CYCLES_PER_FRAME` 70,224, `CPU_CLOCK_HZ` 4,194,304, `MAX_FRAMES_BEHIND` 4.
- Each pass drains pending commands. `SetPaused(true)` saves the battery; `Stop` saves and returns. While paused
  the thread blocks on `recv` and resets the deadline on resume.
- A running pass calls `gb.run_frame(&mut sink)`; if no line was delivered (LCD off) the frame is filled white;
  the frame is copied into the shared buffer, `request_repaint` is called, and `maybe_save` runs.
- Pacing: the frame's duration is `cycles_to_duration(cycles)` for the T-cycles actually run; the thread sleeps
  until the deadline, then advances the deadline by that duration. When it is more than 4 frames behind
  (`FRAME_DURATION * MAX_FRAMES_BEHIND`) the deadline restarts from now. That is the M5 pacing
  ([[ADR-0009 Wall-clock pacing until the APU exists]]); since M6 it is also the base of the audio-governed
  pacing ([[gb-desktop audio module]], [[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]).
- Audio (M6): `start` opens `AudioOutput` before building the machine and passes its sample rate to
  `GameBoy::new`; when no device opens, the machine uses 48,000 Hz and `NullAudio`. `run_frame` receives a
  `RingAudioSink` that pushes into the rtrb ring. After each frame the thread resets the deadline when the queue
  is below half of the target, otherwise sleeps to the deadline and then waits (`wait_for_audio`) while the queue
  is above the target; a 1 second stall or a fatal stream error switches to pure wall-clock pacing. Pause and
  stop mute the stream.
- Saves happen on stop, on pause and every 2 s when the RAM changed.

## Tests

`emulator_thread_writes_battery_save_on_stop`: builds an MBC1 + RAM + battery ROM (a tiny program that enables
RAM and stores 0x42 and 0xBE at 0xA000 and 0xA001, then loops), starts the handle without a UI context, waits for
the first non-zero frame (2 s timeout), stops, and checks the `.sav` is 8 KiB with those two bytes
([[Test suites]]).

## Known gaps

- Skipped frames (`skip_frame`) are not used yet: when behind, the pacing simply resets the deadline.
- One stale frame can show when the LCD turns off mid-frame (rejected in review).
