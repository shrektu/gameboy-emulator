---
tags: [code, gb-desktop, threads]
updated: 2026-12-17
---

# gb-desktop session module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/session.rs` (411 lines), and `src/session/debug.rs` (82 lines) for the debugger commands (M9, PR 2 of 3). Added in M9
(PR 1 of 3) when the emulator thread moved out of `emulator.rs` ([[gb-desktop emulator module]]).

## Responsibility

Everything only the emulator thread uses: the `Session` that owns the `GameBoy` and the pause state, the `Command`
channel, the pacing, the battery save state and the audio ring state. `session.rs` imports nothing from
`emulator.rs`; `emulator.rs` spawns a thread that builds the `Session` and runs it, so the time origin and the first deadline are taken
when the thread starts.

## Types

- `Machine`: alias for `GameBoy<Vec<u8>, Vec<u8>>`.
- `Command { SetButtons(Buttons), SetPaused(bool), Debug(DebugCommand), Stop }`.
- `Session`: private fields; built by `Session::new(gb, rx, ui, battery, audio)`, which also creates the `PauseState`,
  the `RgbaVideoSink`, the time origin and the first deadline.
- `UiLink`: the frame buffer, the paused flag, the shared `DebugSnapshot` and the optional egui context that the thread
  shares with the UI. `UiLink::new(frame, paused_flag, debug, ctx)`. `EmulatorHandle::set_paused` stores the requested value in the flag before it sends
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

## Tests

None of its own; the two thread tests in `emulator.rs` and the debugger tests in `debugger/session_tests.rs` run through it ([[Test suites]]).
