---
tags: [code, gb-desktop, saves, save-state, m12]
updated: 2026-12-18
---

# gb-desktop slots module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/slots.rs` (100 lines). M12, PR 2 of 3.

## Responsibility

The files of the four save state slots and the types the emulator thread and the window use to talk about them. The slot logic itself is `gb_host::slot` ([[gb-host overview]]); the thread side is `session/slots.rs` ([[gb-desktop session module]]); the menu is in [[gb-desktop app module]].

## Items

- `SlotFiles::new(rom_path)`: `path(slot)` is `<rom stem>.ss1` to `.ss4` through `battery::sibling_path` ([[gb-desktop battery module]]); `read` (a missing file is `SlotFailure::Empty`), `write` (temporary file and rename), `saved_times()` (the saving time of all four slots, from the first 12 bytes of each file).
- `SlotFailure`: `Empty`, `Read`, `Write`, `Backup` (io errors) and `Format` (a `SlotError`, with the core's text). Its text goes into the message "Could not load slot N: ...".
- `Notice { text, failed }` and `SharedNotice`, the mailbox: the thread stores the newest, the window takes it once per frame.

## Tests

Through `EmulatorHandle` ([[gb-desktop emulator module]]), none of its own ([[Test suites]]).
