---
tags: [hardware, joypad, input]
updated: 2026-12-15
---

# Joypad

Part of [[Home]]. Reference for register P1 (0xFF00) and the JOYPAD interrupt as modelled (milestone M2). Code:
[[joypad module]] (`joypad.rs`); host API `GameBoy::set_buttons` ([[machine module]]).

## Register P1

| Bit | Meaning in the core |
| --- | --- |
| 7-6 | unused, read as 1 |
| 5 | select buttons (A, B, Select, Start) when 0 |
| 4 | select directions (Right, Left, Up, Down) when 0 |
| 3-0 | input lines: 0 when the selected key is pressed, 1 otherwise |

Only bits 5 and 4 are writable (`P1_SELECT_MASK`, 0x30). Post-boot the select bits are both 1 (`0x30`), so
nothing is selected and a read returns 0xFF. When both groups are selected the lines of both groups are ANDed
(a line is low if either selected key is pressed).

## Buttons

The host passes the full pressed set as `Buttons` bitflags: `RIGHT` 0x01, `LEFT` 0x02, `UP` 0x04, `DOWN`
0x08, `A` 0x10, `B` 0x20, `SELECT` 0x40, `START` 0x80. The low nibble feeds the direction lines, the high
nibble (shifted down) the button lines.

## JOYPAD interrupt

The interrupt (IF bit 4, vector 0x0060, see [[Interrupts]]) is requested on a 1-to-0 transition of any of
P10-P13, evaluated in two places: when the host calls `set_buttons` (a press changes a selected line) and when
the game writes P1 (a new selection can expose an already pressed key and pull a line low). Pressing a key
whose group is not selected raises nothing. This line-edge rule follows Pan Docs; the mooneye-gb behaviour
reference treats it as "any key press". It was a finding of Codex review round 1. The negative test (no group selected, press, no
interrupt) was mutation-checked: making every key press raise the interrupt makes it fail.

## Not modelled

- Waking from STOP with a button (STOP is modelled as HALT, see [[SM83 CPU]]).
- Button bounce or debounce; the host decides what a press is.
- Filtering of impossible combinations (for example opposite directions): the core passes the host's set through.
