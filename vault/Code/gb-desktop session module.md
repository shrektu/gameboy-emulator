---
tags: [code, gb-desktop, threads]
updated: 2026-12-18
---

# gb-desktop session module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/session.rs` (456 lines), `src/session/debug.rs` (82 lines) for the debugger commands (M9, PR 2 of 3) and `src/session/slots.rs` (83 lines) for the save state slots (M12, PR 2 of 3). Added in M9
(PR 1 of 3) when the emulator thread moved out of `emulator.rs` ([[gb-desktop emulator module]]).

## Responsibility

Everything only the emulator thread uses: the `Session` that owns the `GameBoy` and the pause state, the `Command`
channel, the pacing, the battery save state and the audio ring state. `session.rs` imports nothing from
`emulator.rs`; `emulator.rs` spawns a thread that builds the `Session` and runs it, so the time origin and the first deadline are taken
when the thread starts.

## Types

- `Machine`: alias for `GameBoy<Vec<u8>, Vec<u8>>`.
- `Command { SetButtons(Buttons), SetPaused(bool), SaveState(Slot), LoadState(Slot), Debug(DebugCommand), Stop }`.
- `Session`: private fields; built by `Session::new(gb, rx, ui, files, audio)` (`files` is `SaveFiles { battery, slots }`), which also creates the `PauseState`,
  the `RgbaVideoSink`, the time origin and the first deadline.
- `UiLink`: the frame buffer, the paused flag, the shared `DebugSnapshot` and the optional egui context that the thread
  shares with the UI. `UiLink::new(frame, paused_flag, debug, notice, ctx)`; `notice` is the mailbox for the result of a slot command. `EmulatorHandle::set_paused` stores the requested value in the flag before it sends
  the command, so two quick toggles do not lose one; the thread stores it again when it applies a command.
- `BatteryState`: `new(path, saved_ram, warning)`, `maybe_save`, `save_if_dirty`, `write_save`; behaviour as in
  [[gb-desktop emulator module]] before M9 and [[gb-desktop battery module]].
- `AudioState`: built in one place, `AudioState::new(producer, flags, sample_rate)`; holds the `RingAudioSink`, the
  flags and the target sizes ([[gb-desktop audio module]]).
- Clock constants and helpers: `T_CYCLES_PER_FRAME`, `CPU_CLOCK_HZ`, `NANOS_PER_SEC`, `FRAME_DURATION`,
  `cycles_to_duration`, `frames_to_samples`. They exist once; `emulator.rs` no longer has copies.
- `lock`: locks a mutex and ignores poisoning.

## Behaviour

- `run`: drains commands, blocks on `recv` while paused, renders a frame with `RgbaVideoSink::render_until` (with the audio
  sink while the audio is active, `NullAudio` otherwise; the stop callback is the `DebugControl` one while a debugger
  is attached and never stops otherwise), copies the picture to the shared buffer, requests a repaint and, when
  the run was stopped by a breakpoint, calls `set_paused(true)` and skips pacing. Otherwise it publishes the debug
  snapshot, runs `maybe_save` and paces.
- `apply_command` is a dispatcher: `SetButtons` goes to the machine, `SetPaused` to `set_paused`, `Stop` to
  `shut_down`, which ends the thread.
- `set_paused` updates the pause state, calls `set_muted` and clears the debugger's goal when pausing. On the
  running-to-paused transition it then publishes the debug snapshot, stores the shared flag (release) and requests a
  repaint, and only then saves the battery (`save_battery`); that order keeps the window's snapshot in step with the
  flag even when the save is slow. It restarts the deadline.
  `shut_down` mutes, advances the clock and saves. `set_muted` is a no-op without audio; `save_battery` is a method
  of `Session` that calls `BatteryState::save_if_dirty`.
- `pace_frame`: below half of the audio target the deadline restarts with no sleep; otherwise `sleep_wall_clock`, then
  `wait_for_audio`.
- `wait_for_audio`: a loop that drains commands, leaves on pause, then reads `queued_above_target()` and leaves when
  it is `None` (audio not active or the queue at or below the target). The depth is read after the commands, right
  before the progress comparison, so a slow command does not make a draining queue look stalled. After 1 second without
  progress it prints "audio output stalled; falling back to wall-clock pacing" and marks the audio as failed. The
  behaviour matches the version before M9.
- Debugger (`session/debug.rs`, [[gb-desktop debugger overview]]): `apply_debug` handles `Attach(set)` (creates the
  `DebugControl` or replaces its breakpoints, then publishes), `Detach` (drops it and clears the snapshot), `Step` and
  `RunFrame` (`run_slice`: only while paused, `NullAudio`, the picture and the snapshot are published afterwards, the
  session stays paused) and `StepOver` (a CALL or RST on a running CPU sets a target and unpauses, so normal frames
  run until the target or a breakpoint pauses again; anything else is a `Step`). `Step`, `StepOver` and `RunFrame` are
  ignored while running. `publish_debug` does nothing when no debugger is attached.

## State slots (M12, PR 2 of 3)

`session/slots.rs` applies `SaveState` and `LoadState` between frames, on the emulator thread; the files are `SlotFiles` ([[gb-desktop slots module]]), the logic is `gb_host::slot` ([[gb-host overview]]). Every command ends in one `Notice` in the mailbox of `UiLink` (success text, or the reason) and a repaint.

- Save: bring the clock up to date if paused (`PauseState::sync_rtc`), `capture`, write `<rom stem>.ssN` with the temporary-file-and-rename code of [[gb-desktop battery module]].
- Load: read the file (missing is "the slot is empty"), check the magic, `slot::check` (the core validates the state), then `keep_battery_backup`, then `apply`; a refused state never reaches the backup, then `settle_after_load`.
- `keep_battery_backup`: only for a cartridge whose battery save is usable, and only if `BackupRule::needs_backup`; it brings the clock up to date, flushes the `.sav` (`save_if_dirty`) and writes the RAM and the clock as the newest of three copies `<save path>.before-load`, `.before-load.2`, `.before-load.3` (`BatteryState::write_backup`, `battery::rotate_backup`: the new copy goes to a temporary name, only the copies below the first free place are shifted down, oldest first, a copy identical to the newest is skipped; no step leaves fewer good copies). `run` feeds the cycles of every frame to the rule. A failed backup write refuses the load with the message "the battery save cannot be backed up".
- `settle_after_load`: records the RAM in the `BackupRule`; re-applies the buttons the window last sent (`Session` keeps them now, because the state holds the buttons of the moment of the save); drains the audio ring (muted, then waits until it is empty, at most 250 ms, and unmutes unless paused); restarts the pause clock (`PauseState::restart`); clears the debugger's goal and resynchronises its CPU snapshot, so breakpoints stay and a step-over in progress is dropped; publishes the frame and the debug snapshot; restarts the pacing deadline. Paused stays paused, and the picture is the one `apply` rendered.
- The `.sav` is not written by the load: the autosave sees the new RAM and writes it within 2 s, and on pause and exit.

## Tests

The slot flow is tested through `EmulatorHandle` in [[gb-desktop emulator module]]. Otherwise none of its own; the two thread tests in `emulator.rs` and the debugger tests in `debugger/session_tests.rs` run through it ([[Test suites]]).
