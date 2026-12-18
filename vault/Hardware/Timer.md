---
tags: [hardware, timer]
updated: 2026-12-17
---

# Timer

Part of [[Home]]. Reference for DIV, TIMA, TMA and TAC as modelled. Code: [[timer module]] (`timer.rs`).

## Registers

| Address | Name | Behaviour in the core |
| --- | --- | --- |
| 0xFF04 | DIV | Reads the upper 8 bits of the internal 16-bit counter; any write resets the whole counter to 0 |
| 0xFF05 | TIMA | Timer counter; a write stores the value, except in the reload cycle (see Overflow and reload) |
| 0xFF06 | TMA | Reload value; a write stores the value, and in the reload cycle it also lands in TIMA |
| 0xFF07 | TAC | Bit 2 enable, bits 1-0 frequency select; reads with unused bits 3-7 set (`| 0xF8`) |

Post-boot: internal counter 0xABCC (DIV reads 0xAB) on the DMG, 0x2674 (DIV reads 0x26) on the Color (mooneye `boot_div-cgbABCDE`), TIMA = TMA = TAC = 0 ([[ADR-0007 Post-boot state instead of a boot ROM]]). A CGB speed switch clears the counter in two steps ([[CGB speed switch]]).

## The counter and the falling-edge rule

A 16-bit counter advances by 4 on every M-cycle (one `Timer::tick` per M-cycle; M1 stepped it one T-cycle at a
time). It is conceptually a T-cycle counter: all four selected bits are bit 3 or higher, so the 4-step advance
cannot skip a falling edge. A "timer signal" is the selected counter bit ANDed with the enable
bit of TAC. TIMA increments when the signal goes from 1 to 0 (falling edge). The selected bit depends on
TAC bits 1-0:

| TAC & 3 | Bit | Period between TIMA increments (derived) | Frequency (derived) |
| --- | --- | --- | --- |
| 0 | 9 | 1024 T-cycles | 4096 Hz |
| 1 | 3 | 16 T-cycles | 262144 Hz |
| 2 | 5 | 64 T-cycles | 65536 Hz |
| 3 | 7 | 256 T-cycles | 16384 Hz |

Frequencies are 4,194,304 Hz divided by the period.

Because the edge, not the clock, drives TIMA, three things can cause an increment:

1. The counter advancing past a falling edge (normal operation).
2. A write to DIV: the counter becomes 0, so a signal that was 1 falls to 0.
3. A write to TAC that disables the timer or switches to a bit that is 0 while the old one was 1.

## DIV bit 12 and the APU

Bit 12 of the same counter falling from 1 to 0 (every 8192 T-cycles, also when a DIV write clears the counter)
clocks the APU frame sequencer at 512 Hz ([[APU]], [[timer module]]).

## Overflow and reload

Added in M2, from the mooneye timer ROMs (the primary source) and cross-checked against mooneye-gb as a
behaviour reference only, no code taken ([[Licence hygiene]]):

1. When TIMA is incremented from 0xFF it becomes 0 and a reload is marked pending (`reload_pending`). No
   interrupt yet; TIMA reads 0 until the reload cycle.
2. In the next M-cycle (the *reload cycle*) `tick` loads TMA into TIMA and returns true, so the bus requests
   the TIMER interrupt in that cycle.
3. A write to TIMA in the cycle of the overflow (while the reload is pending) stores the value and cancels the
   reload and the interrupt.
4. A write to TIMA in the reload cycle is ignored (`reloaded_this_cycle`).
5. A write to TMA in the reload cycle stores TMA and also writes TIMA with the same value.
6. An increment caused by a DIV or TAC write overflows the same way: reload one M-cycle later. In the reload
   cycle no new falling-edge increment is taken.

M1 reloaded at once and delivered the interrupt through a one-tick `overflow_pending` flag; that was replaced.

## Known gaps

- No test inspects the timer in isolation; the 13 mooneye timer ROMs and blargg cover it ([[Test results]]).
- DIV is not affected by STOP in the core (STOP is modelled as HALT, see [[SM83 CPU]]).

## M11, PR 1

In CGB double speed DIV and TIMA run on the CPU clock, so they advance twice as fast per fixed-clock unit; the counter still adds 4 per M-cycle. The APU frame sequencer stays at 512 Hz because its DIV bit moves from 12 to 13. A speed switch resets DIV ([[CGB speed switch]]). The CGB initial counter is the DMG value (Pan Docs gives none).

Pan Docs says Color models give no timer tick when the timer is disabled while the selected bit is set. Mooneye `timer/rapid_toggle`, verified on CGB hardware, needs that tick, so the emulator keeps the DMG behaviour on both models (it passes on `Model::Cgb`).
