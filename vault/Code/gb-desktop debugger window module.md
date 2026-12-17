---
tags: [code, gb-desktop, debugger, ui]
updated: 2026-12-17
---

# gb-desktop debugger window module

Part of [[Home]]; see [[gb-desktop debugger overview]]. Files: `window.rs` (189 lines) and the panels `registers.rs` (39),
`breakpoints.rs` (31), `code_view.rs` (187), `memory_view.rs` (66) and `hex.rs` (33), all in
`apps/gb-desktop/src/debugger/`.

## DebuggerWindow

`GbApp` owns an `Option<DebuggerWindow>` ([[gb-desktop app module]]). `show(ctx, emu) -> bool` opens a separate native
window with `Context::show_viewport_immediate` (900 x 720, minimum 700 x 400, title "Debugger") and returns false when the user closes it;
the game window does not change. Each pass `draw` reads the paused flag first and the snapshot second
([[gb-desktop debugger overview]]), handles the shortcut or the toolbar click, draws the panels and then sends
`Attach(set)` if the breakpoint set differs from the one last sent (the first pass sends it too).

- Toolbar: Pause or Resume (F5), Step into (F11), Step over (F10), Run one frame; the last three are enabled only while
  paused, and the shortcut handler ignores them while running. Shortcuts are read with `input_mut` in the debugger
  viewport, so they work while that window has focus. A status label shows Running, Paused, Paused (CPU halted) or
  Paused (CPU locked).
- Tabs: a strip in its own top panel, drawn before the memory panel so the tab is final before any content is laid out, selects between two, Code (disassembly, with the memory panel below it) and Graphics
  ([[gb-desktop debugger graphics module]]). The toolbar, the registers and the breakpoints stay visible in both. The
  tab is an enum owned by the window; a new ROM creates a new window, so it starts on Code.
- Without a snapshot yet the central panel shows "Waiting for the emulator...".

## Panels

- Registers: AF, BC, DE, HL, SP and PC in hex, the flags Z N H C, IME and the CPU mode (labelled "CPU").
- Breakpoints: one row per address with Go to (opens the Code tab and moves the disassembly; the current paused PC counts as already followed, so the chosen address wins over a stale follow, while a later stop at another PC is followed again) and Remove.
- Disassembly (`CodeView`): address, bytes and text per row; the PC row is highlighted while paused; a red dot marks a
  breakpoint and a click on a row toggles it. The row id comes from the instruction address, so a click that ends after
  scrolling does not toggle another line. While paused the list moves to the PC when the PC changed since the last
  look and is not visible; while running it keeps its position and marks no PC. The wheel, tested with
  `Ui::rect_contains_pointer` because the rows cover the area, scrolls by instructions, backwards too
  (`previous_start`). A "Go to" field takes a hex address.
- Memory (`MemoryView`): 0000 to FFFF, 16 bytes per row plus ASCII, read only, `ScrollArea::both()` with
  `show_rows` and labels that never wrap, so the row height stays fixed in a narrow window. A "Go to" field jumps to the
  row.
- Hex input: `parse_hex` accepts an optional `$` or `0x` prefix and only hex digits that fit in 16 bits; other text is
  ignored.
