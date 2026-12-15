---
tags: [adr, decision, cpu, halt]
updated: 2026-12-15
---

# ADR-0008 HALT exit without an extra fetch cycle

Status: accepted (M3, 2026-12-15). Part of [[Home]]. Related: [[SM83 CPU]], [[cpu module]],
[[ADR-0003 M-cycle CPU and scanline PPU]], [[Test results]].

## Context

Until M3 a halted step sampled the pending interrupts before its cycle, spent an idle cycle when none was
pending, and started the opcode fetch only in a later step once one was. That exit timing disagreed with what
the M3 timing ROMs expect: `di_timing-GS`, `halt_ime1_timing2-GS`, the `intr_2_*` ROMs and
`intr_1_2_timing-GS` all measured one M-cycle short of the asserted values.

## Evidence

- The comment in the MIT-licensed test source `halt_ime0_nointr_timing.s` states that leaving HALT with IME = 0
  plus six NOPs takes as long as leaving HALT with IME = 1 plus the dispatch plus `JP HL`. That fixes the cost of
  the exit.
- The remaining failures were diagnosed on a scratch copy of the crate with a register trace (B at `ld d,b` and
  `ld e,b`), comparing measured loop counts with the values asserted in the test sources. Every result was one
  M-cycle short, which pointed at the HALT exit and not at the PPU.
- After the change `di_timing-GS`, `halt_ime1_timing2-GS`, all `intr_2_*` ROMs and `intr_1_2_timing-GS` pass, and
  all earlier suites still pass.

## Options considered

- Keep the idle cycle and shift PPU timing by one M-cycle to compensate (hides the cause, breaks the HALT ROMs).
- Model the halted CPU as performing the opcode read every M-cycle, so the pending-interrupt sample happens in
  the read cycle and the same step goes on when it is set.

## Decision

A halted CPU performs the opcode read every M-cycle (PC does not move, the result is discarded). When an
interrupt is pending after that read the CPU becomes `Running` and the same step continues with the dispatch
check or the instruction; leaving HALT has no extra fetch cycle.

## Consequences

- `Cpu::step` reads the opcode first in every state except `Locked`, which still idles.
- A halted CPU now shows an M-cycle of bus read per step; any future bus-conflict or open-bus model must treat it
  as a read at PC.
- The SingleStepTests vector for 0x76 stays skipped (it models HALT with extra internal cycles that do not match
  hardware).
