---
tags: [code, gb-desktop, ui]
updated: 2026-12-17
---

# gb-desktop app module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/app.rs` (255 lines).

## Responsibility

`GbApp` is the `eframe::App`: menus, the picture, drag-and-drop, error and warning display, and the lifecycle of
the `EmulatorHandle` ([[gb-desktop emulator module]]). The frame size `FRAME_BYTE_LEN` comes from `gb-host` since M8
([[gb-host overview]]).

## Items

- `DEFAULT_SCALE` (4, public), `MIN_SCALE` 1, `MAX_SCALE` 6, `MENU_BAR_HEIGHT` 24.0; `window_size(scale)` is the
  screen size plus the menu bar; `screen_size` is `160 x 144` times the scale.
- `GbApp { emulator, paused, scale, error_message, save_warning, frame_buffer, texture, input, initial_rom }`.
  Methods: `new(initial_rom)`, `open_rom(path, ctx)` (closes the current ROM, starts the emulator, clears the
  error, resets the input), `close_rom()` (stops the thread and keeps the returned save warning),
  `handle_dropped_files` (the first dropped file, via `DroppedFile::path()`), `update_texture`,
  `draw_menu_bar`, and for the debugger `toggle_debugger`, `close_debugger` and `show_debugger`.
- `impl eframe::App`: `ui(&mut self, ui, frame)` and `on_exit(&mut self)`.

## Behaviour of `ui`

1. Opens the initial ROM from the command line once.
2. Handles dropped files, then polls the input and sends the buttons when they changed.
3. Draws the menu bar (`egui::Panel::top`, `egui::MenuBar`), refreshes the save warning from the handle and
   shows it in an orange bottom panel when present.
4. Copies the latest frame into the texture (`TextureOptions::NEAREST`, created on first use).
5. Central panel without inner margin: a red error text if there is one, the image at the current scale when a
   ROM runs, otherwise the hint "Drop a .gb or .gbc ROM here, or use File -> Open ROM...".

Menu actions: File: Open ROM (rfd file dialog on the UI thread, filter `gb` and `gbc`), Close ROM (disabled
without a ROM), Quit (viewport close command). Emulation: Pause or Resume (sends `SetPaused`). Debug: Debugger (enabled with a ROM, shown selected while the window is open; choosing it opens or closes the window). View: choosing a
scale sends `ViewportCommand::InnerSize(window_size(s))`.

The debugger window ([[gb-desktop debugger window module]]) is an `Option<DebuggerWindow>`. `show_debugger` runs once per
`ui` pass: without an emulator it drops the window; otherwise it shows it, and when the user closes it `close_debugger`
sends `DebugCommand::Detach`. `open_rom` replaces an open window with a fresh one, so a new ROM starts with no breakpoints
and the old positions are forgotten.

`on_exit` closes the ROM, which stops the thread and flushes the save.

## API notes

eframe 0.38: `App::ui` instead of `update`, `egui::Panel::top` and `bottom` instead of `TopBottomPanel`, a
one-argument `on_exit`, `DroppedFile::path()` ([[Development]]).

## Tests

None (the window is not tested automatically).

## Known gaps

- The rfd dialog blocks the UI thread while open (emulation continues on its own thread).
- Open question: whether the picture should keep its aspect ratio when the user resizes the window by hand; it is
  drawn at the integer scale chosen in the View menu.

## Monochrome games in colour (follow-up to M11)

The Emulation menu has a checkbox "Monochrome games in colour" (`colorize_monochrome`, off at start, not stored between runs; the app stores no settings). Its hover text says it applies to the next ROM that is opened and the running game is not restarted. `open_rom` passes the value to `EmulatorHandle::start` ([[gb-desktop emulator module]]).
