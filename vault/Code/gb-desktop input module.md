---
tags: [code, gb-desktop, input]
updated: 2026-12-15
---

# gb-desktop input module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/input.rs` (99 lines).

## Responsibility

Turn the keyboard (through egui) and gamepads (through gilrs) into a `gb_core::Buttons` set and report it only
when it changes.

## Bindings

| Control | Game Boy button |
| --- | --- |
| Arrow keys | D-pad |
| X | A |
| Z | B |
| Enter | Start |
| Backspace | Select |
| Gamepad East | A |
| Gamepad South | B |
| Gamepad Start, Select | Start, Select |
| Gamepad D-pad | D-pad |
| Left stick | D-pad, with a dead zone of 0.5 (`STICK_DEADZONE`) |

Gamepad buttons are positional (East and South), so the layout matches the console's A and B placement on any
controller, whatever the label.

## Items

`InputState { gilrs: Option<Gilrs>, last_sent: Option<Buttons> }`: `new()` (gamepad init failure is printed and
the keyboard still works), `reset()` (forgets the last sent set so the next poll re-sends), `poll(ctx) ->
Option<Buttons>` (keyboard OR every connected gamepad; returns `Some` only when different from the last sent
set). Private `read_gamepad` (drains the gilrs event queue, reads pressed state and stick axes), `read_keyboard`,
`pressed_buttons` (generic fold over a binding table) and `stick_direction`.

## Tests

None; gamepad and keyboard handling were not tested automatically.

## Known gaps

- A gamepad press and release within one UI frame is lost (rejected in review).
- No remapping and no configuration file.
- Both stick directions use the left stick only; the right stick is ignored.
