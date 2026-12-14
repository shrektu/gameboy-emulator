---
tags: [hardware, timer]
updated: 2026-12-14
---

# Timer

Part of [[Home]]. Reference for DIV, TIMA, TMA and TAC as modelled. Code: [[timer module]] (`timer.rs`).

## Registers

| Address | Name | Behaviour in the core |
| --- | --- | --- |
| 0xFF04 | DIV | Reads the upper 8 bits of the internal 16-bit counter; any write resets the whole counter to 0 |
| 0xFF05 | TIMA | Timer counter; writes store directly |
| 0xFF06 | TMA | Reload value; writes store directly |
| 0xFF07 | TAC | Bit 2 enable, bits 1-0 frequency select; reads with unused bits 3-7 set (`| 0xF8`) |

Post-boot: internal counter 0xABCC (DIV reads 0xAB), TIMA = TMA = TAC = 0 ([[ADR-0007 Post-boot state instead of a boot ROM]]).

## The counter and the falling-edge rule

A 16-bit counter increments every T-cycle. A "timer signal" is the selected counter bit ANDed with the enable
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

## Overflow

When TIMA is incremented from 0xFF it takes the value of TMA immediately and a TIMER interrupt is reported to
the bus ([[Interrupts]]). For an increment caused by counting, the interrupt is reported by the same
`Timer::tick`. For an increment caused by a DIV or TAC write, the overflow is remembered
(`overflow_pending`) and reported by the next `tick`, i.e. at the next M-cycle (fixed in M1 review; before
that the interrupt was lost).

## Known gaps

- No TIMA reload delay: hardware reloads TIMA from TMA one M-cycle after the overflow and during that cycle
  TIMA reads 0; the core reloads at once. This is part of M2 (mooneye timer tests, see [[Roadmap]]).
- The deferred interrupt after a DIV or TAC write is a simple one-tick delay, not a model of the hardware
  reload cycle.
- No special cases for writes to TIMA or TMA in the cycle of the reload.
- DIV is not affected by STOP in the core (STOP is modelled as HALT, see [[SM83 CPU]]).
