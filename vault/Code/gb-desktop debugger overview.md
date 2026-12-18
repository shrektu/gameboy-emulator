---
tags: [code, gb-desktop, debugger]
updated: 2026-12-18
---

# gb-desktop debugger overview

Part of [[Home]]; see [[gb-desktop overview]]. Directory: `apps/gb-desktop/src/debugger/`, plus `src/session/debug.rs`.
Added in M9, PR 2 of 3 ([[Roadmap]]); the graphics viewer is PR 3 of 3. How to use it: [[Using the debugger]].

## Layout

| File | Lines | Note |
| --- | --- | --- |
| `debugger/mod.rs` | 52 | `DebugSnapshot`, `DebugCommand`, `SharedSnapshot`, `MEMORY_SIZE` |
| `debugger/video.rs` | 34 | `VideoSnapshot`: model, both VRAM banks and both palette RAMs |
| `debugger/control.rs` | 74 | [[gb-desktop debugger control module]]: stop rules on the emulator thread |
| `debugger/disassembly.rs` | 240 | [[gb-desktop debugger disassembly module]]: pure decoding over a byte source |
| `debugger/hex.rs` | 33 | lenient hex parsing and the "Go to" field |
| `debugger/window.rs` | 189 | [[gb-desktop debugger window module]]: viewport, toolbar, shortcuts, tabs, breakpoint set |
| `debugger/graphics/` | 11 files + tests | [[gb-desktop debugger graphics module]]: tiles, background, window and sprites from the snapshot |
| `debugger/registers.rs`, `breakpoints.rs`, `code_view.rs`, `memory_view.rs` | 39, 31, 187, 66 | one panel each |
| `debugger/session_tests.rs` | 135 | integration tests through `EmulatorHandle` ([[Test suites]]) |
| `session/debug.rs` | 82 | `impl Session`: applies `DebugCommand` on the emulator thread ([[gb-desktop session module]]) |

## Data flow

```mermaid
graph LR
    win[Debugger window, UI thread]
    emu[Session on the emulator thread]
    ctl[DebugControl]
    snap[(Arc Mutex Option Arc DebugSnapshot)]
    win -->|Command::Debug: Attach set, Detach, Step, StepOver, RunFrame| emu
    win -->|SetPaused| emu
    emu --> ctl
    ctl -->|stop callback after every CPU step| emu
    emu -->|publish| snap
    snap -->|read each UI frame| win
```

- `DebugSnapshot` is a `CpuSnapshot`, all 65,536 bytes read with `GameBoy::peek` and a `VideoSnapshot` (model, VRAM bank 0 and 1, both palette RAMs, 16,512 bytes) read with `vram_byte`, `background_palette_ram` and `object_palette_ram` ([[machine module]]). The window
  never reads the live machine.
- The thread publishes only while a debugger is attached: on `Attach`, after every finished frame, after every `Step`
  or `RunFrame`, and when the session changes to paused. Detach clears it.
- Order in `Session::set_paused` when the state changes to paused: publish the snapshot, store the paused flag
  (release, then a repaint), save the battery. The window reads the flag first (acquire), then the snapshot. A slow
  save therefore cannot leave the window showing "Paused" next to the snapshot of an older frame, and F11 steps from
  the address shown.
- The window owns the breakpoint set and sends the whole set whenever it changed (`Attach` also replaces the set).
  Closing the window sends `Detach`; closing the ROM drops the window without it, because the thread is gone.
- A new ROM starts with no breakpoints. A window that is open attaches to the new ROM with an empty set and its
  positions, tab and graphics selectors reset.

## Stop rules in short

See [[gb-desktop debugger control module]]. The callback runs after every CPU step, including the idle steps of a
halted or locked CPU. A breakpoint stops a step that is not idle and ends with the PC on the breakpoint address.
Stepping and running one frame use `NullAudio` and stay paused; a breakpoint pauses through `set_paused(true)`, as the
pause button does, so muting, the battery save and the shared flag work the same way.

## Why a library for disassembly

A library covers the SM83 instruction set, so the repository writes no decoder: [[gb-desktop debugger disassembly module]]
wraps `gb-disass-rs` 2.1.3 (MIT, default features). `yaxpeax-sm83` decoded 0xCA wrongly, and `egui_memory_editor` targets
an older egui than 0.38, so the memory view is a plain `ScrollArea::show_rows` ([[Toolchain and crates]]).

## Known limitations

The graphics viewer has its own list in [[gb-desktop debugger graphics module]].

- A breakpoint right after a HALT stops when the CPU halts and again after the interrupt handler that woke it returns;
  more generally, a breakpoint can stop before and after a pending interrupt is dispatched.
- Breakpoints are plain addresses: they hit in every ROM bank mapped at that address.
- Scrolling backwards guesses instruction boundaries: it decodes forward from a few bytes earlier and takes the
  decode that lands on the current top line; data can fool it.
- The last address, 0xFFFF, is shown as data (`db $xx`): the library panics there, so the wrapper never calls it.
- Step over right after a HALT-bug HALT can be off, because the instruction at the PC is then executed twice.
- Code that runs from VRAM or OAM while the PPU blocks them is disassembled from the real bytes, not from what the
  CPU reads.
- Resuming executes the instruction at the current PC first, so a breakpoint set on the highlighted line hits on its
  next pass, not at once.
- After the window is closed, a game that was paused stays paused; the Emulation menu resumes it.
- Step over a CALL or RST with a halted or locked CPU is a plain step.

## Checked

By hand, on a virtual X display (Xvfb) with the real window: the menu, F5, F11, F10 on a plain instruction, run one
frame, a click to set a breakpoint, hitting it twice, removing it, both "Go to" fields, wheel scrolling, a narrow
window and closing. The four graphics sub-views (tiles, background, window, sprites) were checked the same way with
dmg-acid2, also at the minimum window size, and Go to from the breakpoint list while the Graphics tab was open. Not checked: a commercial game, Windows, macOS and a native Wayland session.
