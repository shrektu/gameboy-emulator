---
tags: [code, gb-desktop, host, desktop]
updated: 2026-12-21
---

# gb-desktop overview

Part of [[Home]]. Crate: `apps/gb-desktop` (package `gb-desktop`, workspace member through `members =
["crates/*", "apps/*"]`). State: M5 (manual check passed on 2026-12-15, dmg-acid2 picture correct), M6 (audio) and M7 (cartridge clock)
are merged; M8 moved the code shared with the browser host to `gb-host` ([[Roadmap]]). Design: [[ADR-0004 Browser host without egui]]
covers the browser; the desktop stack is in `docs/ARCHITECTURE.md`.

## Dependencies and rules

- `gb-core` and `gb-host` by path, `eframe` 0.38, `gilrs` 0.11, `rfd` 0.18, `gb-disass-rs` 2.1.3 (M9, [[gb-desktop debugger disassembly module]]) ([[Toolchain and crates]]). It never depends
  on another host; what it shares with the browser host is in [[gb-host overview]]. `cpal` 0.18 and `rtrb` 0.4 for audio since M6.
- Same workspace lints as the core (`unsafe_code = "forbid"`, clippy `all`). The CI job installs `libudev-dev`
  for gilrs ([[Development]]).

## Layout

| File | Lines | Note |
| --- | --- | --- |
| `src/main.rs` | 30 | entry point: first command-line argument is an optional ROM path; opens a window sized for 4x scale |
| `src/app.rs` | 249 | [[gb-desktop app module]]: window, menus, texture, drag-and-drop, the debugger window's lifecycle |
| `src/emulator.rs` | 299 | [[gb-desktop emulator module]]: `EmulatorHandle` and the start-up code |
| `src/session.rs` | 456 | [[gb-desktop session module]]: the emulation thread, commands, pacing, battery and audio state |
| `src/session/debug.rs` | 82 | `impl Session`: the debugger commands ([[gb-desktop debugger overview]]) |
| `src/debugger/` | 10 files and `graphics/` | the debugger window, stop rules, disassembly and graphics viewer ([[gb-desktop debugger overview]], [[gb-desktop debugger graphics module]]) |
| `src/audio.rs` | 271 | [[gb-desktop audio module]]: cpal output and ring buffer |
| `src/input.rs` | 99 | [[gb-desktop input module]]: keyboard and gamepad to `Buttons` |
| `src/battery.rs` | 219 | [[gb-desktop battery module]]: `.sav` files |
| `src/link.rs`, `src/link/` | 6 files | [[gb-desktop link module]]: the Link cable menu, the TCP thread, the protocol |
| `src/slots.rs` | 100 | [[gb-desktop slots module]]: the four save state files, the notice mailbox |
| `src/test_support.rs` | 14 | test only: `unique_temp_dir` |

Run: `cargo run --release -p gb-desktop -- path/to/rom.gb` (README).

## Threads and data flow

```mermaid
graph LR
    ui[UI thread: eframe App, GbApp]
    input[InputState: keyboard and gilrs]
    emu[Emulation thread: Session::run]
    core[gb-core GameBoy]
    disk[(.sav file)]
    input -->|Buttons| ui
    ui -->|Command: SetButtons, SetPaused, Debug, Stop| emu
    emu --> core
    core -->|VideoSink lines| emu
    emu -->|RGBA frame in Arc Mutex| ui
    emu -->|DebugSnapshot in Arc Mutex, while attached| ui
    emu -->|request_repaint| ui
    emu -->|samples via rtrb ring| cb[cpal callback]
    emu -->|store| disk
    emu -->|save warning in Arc Mutex| ui
```

- The UI thread owns the window, the menus and the `InputState`. It polls keyboard and gamepad once per UI frame
  and sends a `Command::SetButtons` only when the pressed set changed.
- `EmulatorHandle::start` reads the ROM, parses the header, loads the battery save, builds `GameBoy<Vec<u8>,
  Vec<u8>>` and spawns the emulation thread. The thread runs `GameBoy::run_frame` into the `RgbaVideoSink` of `gb-host`, copies the
  finished frame into a shared `Arc<Mutex<Vec<u8>>>` and calls `egui::Context::request_repaint`. The UI copies
  the frame into a NEAREST texture each UI frame.
- Pacing: the wall-clock deadline of M5 ([[ADR-0009 Wall-clock pacing until the APU exists]]) governed by the
  audio queue since M6 ([[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]). The emulation
  thread pushes samples into an rtrb ring that the cpal callback drains ([[gb-desktop audio module]]).
- Commands go UI to emulation through an `mpsc` channel; frames and the save warning go back through shared
  mutexes (poisoned locks are recovered).

## Features

- Menus: File (Open ROM through rfd with a `gb`/`gbc` filter, Close ROM, Quit), Emulation (Pause/Resume), Debug
  (Debugger, enabled with a ROM loaded; opens the second window, [[Using the debugger]]), View (scale 1 to 6, the window
  is resized to fit).
- Drag-and-drop of a ROM file; ROM errors (unreadable file, `CartridgeError`) are shown in the window.
- White picture when the LCD is off; a warning line at the bottom for battery-save problems, also after the ROM
  was closed.
- Keyboard: arrows, X = A, Z = B, Enter = Start, Backspace = Select. Gamepad: East = A, South = B (positional),
  D-pad and left stick with a dead zone of 0.5 ([[gb-desktop input module]]).

## Tests

Three unit tests: battery store and load, the emulation thread writing the `.sav` on stop, and the RTC round trip;
since M9 also the debugger tests ([[Test suites]], [[Test results]]). The windows themselves are not tested automatically.

## Known gaps

- No save states (M12), no window-state persistence. Debugger limits: [[gb-desktop debugger overview]].
- Review findings rejected as out of scope: two ROMs sharing one `.sav` when they differ only in `.gb` versus
  `.gbc`, two app instances on one ROM, FIFO or device paths, filename length limits, a ROM symlinked to its own
  `.sav`, a gamepad press and release inside one UI frame, one stale frame when the LCD turns off mid-frame.
- Manual check: on 2026-12-15 the window showed the correct dmg-acid2 picture. Input devices, pause, scaling and
  battery saves in the running app were not reported as checked.

## M12, PR 3

New module `link` ([[gb-desktop link module]], [[ADR-0015 Link cable over TCP]]): Link cable menu, a TCP link between two windows on its own thread, protocol version 1. `std::net` only, no new dependency.
