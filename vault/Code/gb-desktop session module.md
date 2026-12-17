---
tags: [code, gb-desktop, threads]
updated: 2026-12-17
---

# gb-desktop session module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/session.rs` (365 lines). Added in M9
(PR 1 of 3) when the emulator thread moved out of `emulator.rs` ([[gb-desktop emulator module]]).

## Responsibility

Everything only the emulator thread uses: the `Session` that owns the `GameBoy` and the pause state, the `Command`
channel, the pacing, the battery save state and the audio ring state. `session.rs` imports nothing from
`emulator.rs`; `emulator.rs` spawns a thread that builds the `Session` and runs it, so the time origin and the first deadline are taken
when the thread starts.

## Types

- `Machine`: alias for `GameBoy<Vec<u8>, Vec<u8>>`.
- `Command { SetButtons(Buttons), SetPaused(bool), Stop }`.
- `Session`: private fields; built by `Session::new(gb, rx, ui, battery, audio)`, which also creates the `PauseState`,
  the `RgbaVideoSink`, the time origin and the first deadline.
- `UiLink`: the frame buffer, the paused flag and the optional egui context that the thread shares with the UI.
  `UiLink::new(frame, paused_flag, ctx)`. `EmulatorHandle::set_paused` stores the requested value in the flag before it sends
  the command, so two quick toggles do not lose one; the thread stores it again when it applies a command.
- `BatteryState`: `new(path, saved_ram, warning)`, `maybe_save`, `save_if_dirty`, `write_save`; behaviour as in
  [[gb-desktop emulator module]] before M9 and [[gb-desktop battery module]].
- `AudioState`: built in one place, `AudioState::new(producer, flags, sample_rate)`; holds the `RingAudioSink`, the
  flags and the target sizes ([[gb-desktop audio module]]).
- Clock constants and helpers: `T_CYCLES_PER_FRAME`, `CPU_CLOCK_HZ`, `NANOS_PER_SEC`, `FRAME_DURATION`,
  `cycles_to_duration`, `frames_to_samples`. They exist once; `emulator.rs` no longer has copies.
- `lock`: locks a mutex and ignores poisoning.

## Behaviour

- `run`: drains commands, blocks on `recv` while paused, renders a frame (with the audio sink while the audio is
  active, `NullAudio` otherwise), copies it to the shared buffer, requests a repaint, runs `maybe_save` and paces.
- `apply_command` is a dispatcher: `SetButtons` goes to the machine, `SetPaused` to `set_paused`, `Stop` to
  `shut_down`, which ends the thread.
- `set_paused` updates the pause state, calls `set_muted`, sets the shared flag and requests a repaint when the state
  changed, saves the battery (`save_battery`) on the running-to-paused transition and restarts the deadline.
  `shut_down` mutes, advances the clock and saves. `set_muted` is a no-op without audio; `save_battery` is a method
  of `Session` that calls `BatteryState::save_if_dirty`.
- `pace_frame`: below half of the audio target the deadline restarts with no sleep; otherwise `sleep_wall_clock`, then
  `wait_for_audio`.
- `wait_for_audio`: a loop that drains commands, leaves on pause, then reads `queued_above_target()` and leaves when
  it is `None` (audio not active or the queue at or below the target). The depth is read after the commands, right
  before the progress comparison, so a slow command does not make a draining queue look stalled. After 1 second without
  progress it prints "audio output stalled; falling back to wall-clock pacing" and marks the audio as failed. The
  behaviour matches the version before M9.
- The session owns the pause state, which is what a debugger will need to drive the machine with `run_until`
  ([[machine module]]) in a later pull request.

## Tests

None of its own; the two thread tests in `emulator.rs` run through it ([[Test suites]]).
