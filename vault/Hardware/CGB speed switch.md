---
tags: [hardware, cgb, timing]
updated: 2026-12-18
---

# CGB speed switch

Part of [[Home]]. Reference for CGB double speed as modelled in M11 (PR 1, and the pause rebuilt from the AGE `spsw-*` ROMs in the known-gaps fix). Source: Pan Docs (KEY1, Reducing Power
Consumption) and the MIT sources of the AGE ROMs, which win where they differ. Code: [[bus module]], [[cgb module]], [[timer module]], [[machine module]].

## Procedure

KEY1 bit 0 is set, then STOP runs. When the switch is armed STOP does not enter HALT. The sequence, in order:

1. STOP fetches its opcode and its second byte at the old speed. The byte is read before the pause (`spsw-stop-prefetch`: a
   timer register at that address still reads its old value).
2. The upper bits (9 to 15) of the 16-bit timer counter are cleared; a falling edge of the selected TIMA bit (only the 4 KHz
   bit 9 is in this group) or of the frame sequencer bit (12, or 13 in double speed) acts at once.
3. One more M-cycle runs at the old speed.
4. The speed flips and the arm bit clears. The lower bits (0 to 8) of the counter are cleared; the edges of the 262, 65 and
   16 KHz timer bits (3, 5, 7) act here, one M-cycle after those of the group above. The frame sequencer divider bit
   follows the new speed.
5. The CPU is stalled for 0x8000 M-cycles of the new speed in both directions (131,072 timer clocks; 65,536 fixed-clock units
   into double speed, 131,072 back). The 16-bit counter has run whole wraps, so DIV reads 0 when the CPU resumes
   (`spsw-div`), and the TIMA values after the pause are 0x80 at 4 KHz, 0x04 at 262 KHz with the timer interrupt flagged,
   0x01 at 65 KHz and 0x00 at 16 KHz (`spsw-tima`).

STOP without the arm bit keeps the HALT behaviour. When a selected button is held (one of P10 to P13 reads low) the switch is
refused: the CPU enters HALT and KEY1 stays armed (the variant with a pending interrupt is not modelled).

## Two clocks

| Runs on the CPU clock (twice as fast in double speed) | Stays on the fixed 4.194304 MHz clock |
| --- | --- |
| CPU, timer and DIV, serial port, OAM DMA | PPU, APU, cartridge RTC, the T-cycle count returned by `step` and `run_frame` |

An M-cycle takes 4 fixed-clock units in normal speed and 2 in double speed, so the frame is still 70,224 units, also with
the LCD off. The frame sequencer is clocked by DIV bit 12 normally and bit 13 in double speed, which keeps it at 512 Hz.
The serial fast clock (SC bit 1, 128 cycles per transfer) belongs to the CGB model.

## The stall

Only the CPU waits. The timer, serial port, OAM DMA, PPU, APU and cartridge clock keep running (`spsw-tima` and the length
counter ROMs need the timer and the APU to run; the PPU follows from the AGE `mode0` ROM, whose line reads after the
switch match). The bus keeps the remaining stalled M-cycles; `GameBoy::step` runs one per call, so lines, audio and the
frame end are delivered as usual and `run_until` calls `stop` only after the stall ends ([[machine module]]). A timer
interrupt raised during the pause is flagged in IF and taken after it. An HBlank that starts during the pause leaves no pending HBlank DMA block, the same rule as for HALT (the CPU is not running): the remaining length and FF55 stay as they were and the transfer goes on with the first HBlank after the pause. A block queued by an HBlank in the last M-cycles of STOP, before the pause, has priority over the pause: it is copied inside that HBlank, in parallel with the pause (every stalled M-cycle, also one that copies, uses up one of the 0x8000; a modelling choice without hardware evidence), and FF55 counts it once (`hblank_dma_copies_inside_hblank_around_a_speed_switch`, STOP shifted over 25 M-cycles).

## Frame sequencer lag

In double speed the frame sequencer step is one M-cycle late (`spsw-ch2-lc-delay`: a channel with a length counter of 5
still plays after 4093 M-cycles and is off after 4094; without the lag it would be off at 4093). The lag is a bit of the APU
(`frame_sequencer_lag`) that flips at every switch into double speed and is cleared when the APU powers on: the first
switch after power-on is late, a second one straight after a switch back is not, a third is again. Powering the APU on while
in double speed gives no lag. A DIV write does not remove it, and a frame sequencer step caused by a DIV write in double speed is deferred like a timer edge (the AGE source says a DIV reset does not neutralise the delay); the write happens after the M-cycle's tick, so the deferred step runs at the start of the next M-cycle. The two clears inside the switch itself step the sequencer at once, as fitted to the ROM. This fits all eight rows of the ROM; the physical reason is not
known, and only the observable pattern is modelled.

## Revision and failing ROMs

The model is CGB C, like the mealybug ROMs that pass. `spsw-tima-cgbBC` passes; `spsw-tima-cgbE` fails by design, because
on CGB E the immediate TIMA increments of the 65 and 16 KHz timers are one M-cycle later (the ROM's `OFS`), so rows 6 and 7
of its result table differ (2 and 1 where C reads 1 and 0 in the second half). `spsw-mode0-cgbBCE` fails for two reasons that
are not about the pause: before the first switch, in normal speed, the STAT mode-3 to mode-0 edge seen by the CPU is about
3 dots earlier than the PPU timing shared with the DMG (an experiment with a CGB-only shorter mode 3 makes the whole first
section match, but then the double-speed sections need a different 1-dot phase, which hints at a CPU to LCD alignment that
changes with the switch; no clean model was found, so nothing was changed), and the LY reads of the second double-speed
section are one M-cycle early. The other four ROMs pass: `spsw-div`, `spsw-tima-cgbBC`, `spsw-stop-prefetch`,
`spsw-ch2-lc-delay`.

## Not modelled

- Interrupts during the pause are only flagged, not served (the CPU is stopped).
- The PPU keeps drawing normally during the pause; hardware shows black lines in some modes.
- A held button with a pending interrupt on STOP.
- CGB E timing and the `spsw-mode0` alignment above ([[Test results]]).
