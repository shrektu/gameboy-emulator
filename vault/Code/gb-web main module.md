---
tags: [code, gb-web, web, ui]
updated: 2026-12-17
---

# gb-web main module

Part of [[Home]]; see [[gb-web overview]]. File: `apps/gb-web/www/src/main.ts`.

## Responsibility

Connect the page to the `Emulator` class: start-up, the frame loop, loading ROMs, pausing, and moving save bytes
between Rust, IndexedDB and files.

## Frame loop

`frameLoop` runs on every `requestAnimationFrame`:

1. send changed buttons to the emulator ([[gb-web input module]]);
2. call `run` with `performance.now()` and the estimated audio queue ([[gb-web audio module]]);
3. if there is a new picture, put it on the 160 x 144 canvas, which CSS scales without smoothing;
4. post new samples to the audio worklet;
5. ask `pollSave` whether a save is due and store it without waiting.

## Loading a ROM

A ROM comes from the file dialog or from dropping a file on the page. `loadRomFile`:

1. saves the running game first; if that fails, the new ROM is not loaded and the old game continues;
2. creates the audio context, because the core needs its sample rate at construction;
3. builds an `Emulator` without a save, which checks the ROM;
4. for a cartridge with a battery, hashes the ROM with SHA-256 and reads the stored save
   ([[gb-web storage module]]). A save that cannot be decoded is copied to the backup key, and the game starts with
   empty RAM and a warning. If the save cannot be read or backed up, loading stops.

Loading and importing go through `runExclusive`, a queue that runs one operation at a time with the current game paused.
`loadGeneration` makes the last chosen ROM win: an older load that is still waiting gives up.

## Export and import

- Export downloads the current save as `<title>.sav`, or `game.sav` without a title; characters outside letters,
  digits, space, `_` and `-` become `_`.
- Import reads a `.sav`, checks it by building a new emulator from it, stores the bytes and then restarts the game from
  them. A file of the wrong size is refused and the current game continues.
- The bytes are the desktop's format ([[gb-host overview]]). The desktop app looks for the save next to the ROM
  under the ROM's name ([[gb-desktop battery module]]), so an exported file has to be renamed to match.

## Pause, hidden page, sound permission

- The Pause button pauses, saves, suspends the audio context and releases all buttons.
- A hidden page does the same. It tries the save up to 3 times, 1 s apart, while the page stays hidden. A game that the
  user had paused stays paused when the page is shown again.
- `pagehide` triggers one more save.
- When the browser blocks sound (autoplay policy), the game starts silent on wall-clock pacing. The first click or key
  press resumes the audio context, and the state change switches the emulator to audio pacing.

## Keyboard focus

Enter is Start and also activates a focused button. To keep them apart, toolbar buttons lose focus after a mouse click
and after a ROM is loaded. A button reached with Tab keeps its focus, so Enter and Space then press it.

## Errors

All messages go to the one status line: ROM errors, save errors, the secure-context notice. After a failed save,
`saveFailed` makes the emulator offer the save again, and the message disappears once a save succeeds.

## Tests

None in the repository; checked with a headless browser script, including a ROM dropped on the page as a synthetic event
([[Test results]]).

## Monochrome games in colour (follow-up to M11)

The toolbar has a checkbox "Monochrome games in colour" (`#colorize-input`, hover text: applies to the next ROM you load; the running game is not restarted). Its state is kept in `localStorage` under `colorize-monochrome` (read at start, written on change, errors from a blocked storage are ignored; default off). Loading a ROM reads the checkbox once and keeps the value as `currentColorize`; the restore of a battery game and an imported save re-create the emulator with that value, so the running game never changes mode. A pointer click on the checkbox blurs it (like the buttons) so the game keys keep working; keyboard toggling with Space keeps the focus until a ROM load or an import releases it (`releaseControlFocus` blurs the buttons and the checkbox). Battery saves are the same in both modes.

## Known gaps

- Saving on `pagehide` is best effort: the browser may end the page before the IndexedDB write finishes. Up to about
  2 s of changes can be lost then.
- Import replaces the stored save without keeping a copy of the old one.
- No touch controls.
