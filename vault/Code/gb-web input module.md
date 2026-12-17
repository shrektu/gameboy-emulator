---
tags: [code, gb-web, web, input]
updated: 2026-12-17
---

# gb-web input module

Part of [[Home]]; see [[gb-web overview]]. File: `apps/gb-web/www/src/input.ts`.

## Bindings

| Game Boy | Keyboard | Gamepad |
| --- | --- | --- |
| D-pad | arrow keys | buttons 12 to 15, or the left stick beyond 0.5 |
| A | X | button 1 (right face button) |
| B | Z | button 0 (bottom face button) |
| Start | Enter | button 9 |
| Select | Backspace | button 8 |

Keys are matched by position (`event.code`), so X and Z stay in place on other keyboard layouts. All connected gamepads
count. The button numbers are those of the browser's standard gamepad layout. A and B sit on the same buttons as in the
desktop app ([[gb-desktop input module]]).

## Behaviour

`InputController` listens to `keydown`, `keyup` and `blur` on the window and reads the gamepads when polled.

- `poll(setButton)`: called once per animation frame; reports only buttons that changed.
- A press is kept (`latched`) until a frame has been emulated, so a key pressed and released between two frames still
  reaches the game. `frameEmulated()` clears the latch.
- `resync()`: forgets what was sent, used when a new emulator starts or the game resumes.
- `releaseAll(setButton)`: releases everything, used on pause and when the page is hidden.
- Losing window focus releases the keys.
- Keys are ignored while a form field has focus, and Enter and Space while a button has focus
  ([[gb-web main module]]).

## Tests

None in the repository. The headless browser run checked keyboard focus and a simulated standard gamepad: each of the
eight mapped buttons reached the emulator as the right Game Boy button, on press and on release. The left stick and a
real gamepad have not been tried ([[Test results]]).

## Known gaps

- Gamepads without the standard layout are read with the same button numbers, so their buttons may be wrong.
- No touch controls, no remapping.
