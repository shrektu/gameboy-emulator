---
tags: [code, gb-desktop, threads]
updated: 2026-12-21
---

# gb-desktop emulator module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/emulator.rs` (479 lines). Since M9 the thread itself is in [[gb-desktop session module]].

## Responsibility

Start the emulator thread and give the UI a handle to it; the thread (pacing, audio ring, frames, battery save) is in [[gb-desktop session module]]. Public surface:
`EmulatorHandle`, `StartError`; `Command` lives in `session.rs`. The frame sink, the autosave timing and the pause clock come from
`gb-host` since M8 ([[gb-host overview]]).

## Types

- `Command { SetButtons(Buttons), SetPaused(bool), Debug(DebugCommand), Stop }` (defined in `session.rs`).
- `StartError { Io(std::io::Error), Cartridge(CartridgeError) }` with a `Display` ("failed to read ROM: ..." or
  "invalid ROM: ...").
- `BatteryState { path, autosave: AutoSave, warning }`: `maybe_save(gb, origin)` saves when `AutoSave::due` says so,
  `save_if_dirty(gb, origin)` forces a clock save (`AutoSave::dirty` with `force_rtc = true`), `write_save` stores
  the file. A failed store sets the shared warning and prints to stderr; a success clears it and calls
  `AutoSave::saved`.
- From `gb-host`: `RgbaVideoSink` and `FRAME_BYTE_LEN`, `AutoSave`, `PauseState`, `restore_rtc`.
- `EmulatorHandle { tx, frame, save_warning, join }`: `start(rom_path, ctx: Option<egui::Context>)`,
  `save_warning()`, `set_buttons`, `set_paused`, `copy_frame(&mut Vec<u8>)`, `debug_command(DebugCommand)` and `debug_snapshot() -> Option<Arc<DebugSnapshot>>` (M9; the snapshot is shared through `UiLink`, [[gb-desktop debugger overview]]), `stop() -> Option<String>` (sends
  `Stop`, joins the thread, returns the last warning). `Drop` calls `stop`.

## start

Reads the ROM, parses the header, builds the save path (`battery::save_path`), loads the save only when the
header has a battery and either RAM or a clock (`battery::load`, [[gb-desktop battery module]]), otherwise uses zeroed RAM with
saving disabled. Builds `GameBoy`, creates the shared frame and warning, and spawns `run_loop`.

## run_loop (moved to session.rs in M9)

This section describes the thread as it is now in [[gb-desktop session module]] (`Session::run`).

- Constants: `T_CYCLES_PER_FRAME` 70,224, `CPU_CLOCK_HZ` 4,194,304, `MAX_FRAMES_BEHIND` 4.
- Each pass drains pending commands. `SetPaused(true)` saves the battery only on the running-to-paused transition (a repeated pause request while
  already paused saves nothing); `Stop` saves and returns. While paused
  the thread blocks on `recv` and resets the deadline on resume.
- Time inside the loop is `origin.elapsed()`, where `origin` is an `Instant` taken when the loop starts; that
  `Duration` is what `AutoSave` and `PauseState` receive.
- A running pass calls `sink.render_frame(&mut gb, audio)`, which runs the frame and fills it white when no line was
  delivered (LCD off); the frame is copied into the shared buffer, `request_repaint` is called, and `maybe_save` runs.
- Pacing: the frame's duration is `cycles_to_duration(cycles)` for the T-cycles actually run; the thread sleeps
  until the deadline, then advances the deadline by that duration. When it is more than 4 frames behind
  (`FRAME_DURATION * MAX_FRAMES_BEHIND`) the deadline restarts from now. That is the M5 pacing
  ([[ADR-0009 Wall-clock pacing until the APU exists]]); since M6 it is also the base of the audio-governed
  pacing ([[gb-desktop audio module]], [[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]).
- Audio (M6): `start` opens `AudioOutput` before building the machine and passes its sample rate to
  `GameBoy::new`; when no device opens, the machine uses 48,000 Hz and `NullAudio`. `render_frame` receives a
  `RingAudioSink` that pushes into the rtrb ring. After each frame the thread resets the deadline when the queue
  is below half of the target, otherwise sleeps to the deadline and then waits (`wait_for_audio`) while the queue
  is above the target; a 1 second stall or a fatal stream error switches to pure wall-clock pacing. Pause and
  stop mute the stream.
- Saves happen on stop, on the running-to-paused transition and every 2 s when the RAM changed.
- RTC (M7): `maybe_save` also saves when `RTC_SAVE_INTERVAL` (60 s) has passed since the last clock save and the
  cartridge has a clock; stop and the running-to-paused transition force a save (`save_if_dirty`); a repeated pause request while already paused
  saves nothing, since it would write the pause-start clock registers with a fresh timestamp. The save goes through `battery::store_with_rtc` with the current Unix
  timestamp.
- RTC on load: `start` gets the clock from `battery::load` as a `SavedRtc` and passes it to `restore_rtc`, which
  calls `gb.set_rtc(state)` and then `gb.advance_rtc(now - timestamp)` with a saturating subtraction, so a save from the future or an unreadable clock
  adds nothing ([[RTC]]).
- `PauseState` (now in `gb-host`) replaces the plain `paused` flag. While paused the emulated clock does
  not run, so on resume (and on stop) `advance_rtc` adds the real time spent paused as whole seconds, carrying the
  sub-second remainder to the next time, unless the cartridge has no clock or the clock is halted (the remainder
  is then dropped).

## Tests

`mbc3_rtc_save_roundtrip_advances_elapsed_time`: writes a `.sav` for a generated MBC3 + timer + RAM + battery ROM
with a known clock and a timestamp 3,605 s in the past, starts the handle, waits for the first frame, stops, loads
the `.sav` again and checks that the saved clock advanced by the elapsed 3,605 s (tolerance 30 s; helper
`rtc_total_seconds`).

`emulator_thread_writes_battery_save_on_stop`: builds an MBC1 + RAM + battery ROM (a tiny program that enables
RAM and stores 0x42 and 0xBE at 0xA000 and 0xA001, then loops), starts the handle without a UI context, waits for
the first non-zero frame (2 s timeout), stops, and checks the `.sav` is 8 KiB with those two bytes
([[Test suites]]).

## State slots (M12, PR 2 of 3)

`EmulatorHandle` keeps a `SlotFiles` (clone) and the notice mailbox, and offers `save_state(slot)`, `load_state(slot)` (send a command and return), `take_notice()` and `slot_times()`. `start` builds `SaveFiles { battery, slots }` for the session. The test `state_slots_restore_the_machine_and_keep_the_battery_backup` uses a ROM that writes 0x42 to RAM and then waits until the A button is held before it writes 0xBE: slot 1 is saved with 0x42, the game runs on to 0xBE (seen in the `.sav` after a pause), a garbage file in slot 3 is refused and leaves no `.sav.before-load`, loading slot 1 gives `.sav.before-load` with 0xBE and, after stop, a `.sav` with 0x42, and a second load of slot 1 keeps the backup at 0xBE. Details: [[gb-desktop session module]].

## Known gaps

- Skipped frames (`skip_frame`) are not used yet: when behind, the pacing simply resets the deadline.
- One stale frame can show when the LCD turns off mid-frame (rejected in review).
- Pauses are measured with `Instant`, which may not count the time the computer sleeps, so the cartridge clock can
  fall behind when the computer sleeps during a pause. The browser host measures pauses with Unix time instead
  ([[ADR-0012 Browser pacing audio transport and saves]]).

## Monochrome games in colour (follow-up to M11)

`EmulatorHandle::start(path, ctx, colorize_monochrome)` builds the machine with `build_machine`: `GameBoy::with_model(..., Model::Cgb)` when the option is on (a monochrome ROM then runs in the DMG compatibility mode, a `.gbc` ROM as always), otherwise `GameBoy::new` as before. Battery saves use the same file in both modes. Test: `colorize_option_runs_a_monochrome_rom_in_compatibility_mode`.

## M12, PR 3

`EmulatorHandle::attach_link(SessionLink)` and `detach_link()` send the commands of the same name to the thread ([[gb-desktop session module]], [[gb-desktop link module]]).
