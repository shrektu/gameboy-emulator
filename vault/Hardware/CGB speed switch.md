---
tags: [hardware, cgb, timing]
updated: 2026-12-17
---

# CGB speed switch

Part of [[Home]]. Reference for CGB double speed as modelled in M11 PR 1. Source: Pan Docs (KEY1, Reducing Power
Consumption). Code: [[bus module]], [[cgb module]], [[timer module]], [[machine module]].

## Procedure

KEY1 bit 0 is set, then STOP runs. When the switch is armed STOP does not enter HALT: it toggles the speed, clears the arm
bit, resets DIV and stalls the CPU for 8,200 fixed-clock units (2,050 normal M-cycles, Pan Docs). STOP without the arm bit
keeps the HALT behaviour. When a selected button is held (one of P10 to P13 reads low) the switch is refused: the CPU
enters HALT and KEY1 stays armed (the variant with a pending interrupt is not modelled).

## Two clocks

| Runs on the CPU clock (twice as fast in double speed) | Stays on the fixed 4.194304 MHz clock |
| --- | --- |
| CPU, timer and DIV, serial port, OAM DMA | PPU, APU, cartridge RTC, the T-cycle count returned by `step` and `run_frame` |

An M-cycle takes 4 fixed-clock units in normal speed and 2 in double speed, so the frame is still 70,224 units, also with
the LCD off. The frame sequencer is clocked by DIV bit 12 normally and bit 13 in double speed, which keeps it at 512 Hz.
The serial fast clock (SC bit 1, 128 cycles per transfer) belongs to the CGB model.

## The stall

During the stall the PPU, APU and cartridge clock go on while the timer, serial port and OAM DMA stand still. The bus keeps
the remaining stalled M-cycles; `GameBoy::step` runs one per call, so lines, audio and the frame end are delivered as usual
and `run_until` calls `stop` only after the stall ends ([[machine module]]).

## Not modelled

- The pause length is taken from Pan Docs as 8,200 fixed-clock units regardless of the direction; hardware may differ.
- Interrupts during the pause; Pan Docs lists this as a TODO.
- The PPU keeps drawing normally during the pause; hardware shows black lines in some modes.
- A held button with a pending interrupt on STOP.
- Five of the six AGE speed-switch ROMs fail; they were not investigated ([[Test results]]).
