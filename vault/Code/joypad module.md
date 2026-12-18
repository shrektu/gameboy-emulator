---
tags: [code, joypad, input]
updated: 2026-12-17
---

# joypad module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/joypad.rs` (69 lines). Hardware: [[Joypad]].

## Responsibility

Hold the P1 select bits and the host's pressed set, produce P1 reads, and report when an input line falls.

## Types

- `Buttons` (`bitflags`, `u8`, public, re-exported from `lib.rs`): `RIGHT`, `LEFT`, `UP`, `DOWN` (bits 0-3),
  `A`, `B`, `SELECT`, `START` (bits 4-7).
- `Joypad { select: u8, pressed: Buttons }` (crate-private): `new_dmg()` (select 0x30, nothing pressed),
  `read_p1() -> u8`, `write_p1(value) -> bool`, `set_pressed(Buttons) -> bool`, private `input_lines()` and
  `lines_fell_since(prev)`.

## Behaviour

- `read_p1` returns `0xC0 | select | input_lines()`.
- `input_lines` starts at 0x0F and clears the bits of pressed keys in each selected group (select bit 4 low:
  directions, bit 5 low: buttons).
- `write_p1` keeps only bits 5 and 4, `set_pressed` replaces the pressed set; both compare the lines before and
  after through `lines_fell_since` (the shared falling-edge helper from the simplification pass) and return
  true when any line went from 1 to 0. The bus turns true into an `Interrupt::JOYPAD` request.

## Tests

`tests/joypad.rs` ([[Test suites]]): `p1_selects_dpad_and_buttons`, `pressing_button_requests_joypad_interrupt`
and `pressing_button_with_no_group_selected_requests_no_interrupt`. All three run small ROMs built in the
test with a valid header checksum and report through the serial port.

## Known gaps

- No STOP wake-up, no filtering of impossible combinations.

## M11, PR 1

`has_selected_held_button()` is true when a pressed button is selected in P1 (one of P10 to P13 reads low). The bus uses it to refuse an armed speed switch on STOP ([[bus module]]).
