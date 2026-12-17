---
tags: [code, gb-desktop, debugger, threads]
updated: 2026-12-17
---

# gb-desktop debugger control module

Part of [[Home]]; see [[gb-desktop debugger overview]]. File: `apps/gb-desktop/src/debugger/control.rs` (74 lines).
It imports no egui and no session type; the emulator thread calls it.

## Types

- `Goal { Free, Step, Over { pc, sp } }`: what the current run is looking for besides breakpoints. `Goal::over_call(cpu,
  instruction)` gives `Over` with the address after the instruction and the current SP when the instruction is a CALL
  (any condition) or RST and the CPU mode is `Running`; otherwise `None`, and the caller does a plain step.
- `DebugControl { breakpoints, previous, goal }`: `new`, `set_breakpoints`, `sync(cpu)` (remember the snapshot a run
  starts from), `start(goal, cpu)`, `clear_goal`, `after_step(now) -> bool`.

## after_step

Called by `RgbaVideoSink::render_until` after every CPU step, with the new `CpuSnapshot` ([[gb-host overview]],
[[machine module]]).

1. The step is idle when the mode is not `Running` and the snapshot equals the previous one. Idle steps never stop.
2. Otherwise the PC is compared with the breakpoints: equal means stop. So resuming from a breakpoint executes that
   instruction first; a one-instruction loop stops again on every pass; a breakpoint right after HALT stops once when the
   CPU halts and does not trap the user there on resume.
3. `Step` stops after any non-idle step; `Over` stops when the PC is the saved address and the SP is at least the saved
   SP (so a recursive call does not stop early); `Free` does not stop.

A step gives up when its frame finishes (the run ends with `frame_finished`), so a step on a halted CPU returns without
a change. Any stop, pause or detach clears the goal.

## Used by

`session/debug.rs` ([[gb-desktop session module]]): `run_slice` for `Step` and `RunFrame`, `step_over`, and
`Session::render_frame` for normal frames while attached.
