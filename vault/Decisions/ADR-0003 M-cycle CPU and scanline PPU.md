---
tags: [adr, decision, accuracy, cpu, ppu]
updated: 2026-12-15
---

# ADR-0003 M-cycle CPU and scanline PPU

Status: accepted (planning session 2026-12-14). Part of [[Home]]. Related: [[SM83 CPU]], [[PPU timing]],
[[cpu module]], [[ppu module]], [[bus module]].

## Context

Accuracy is a dial between a fast, approximate emulator and a dot-exact one. The timing test ROMs
(blargg `instr_timing` and `mem_timing`, mooneye) need bus accesses at the right M-cycle. The handheld cannot
afford drawing dot by dot ([[ADR-0002 RP2350 as first handheld MCU]]).

## Options considered

- Instruction-level CPU with a cycle count added after each instruction (fast, fails timing tests).
- CPU exact to the M-cycle with a scanline PPU renderer.
- CPU exact to the M-cycle with a pixel-FIFO PPU renderer (rules out RP2040, puts RP2350 at risk).

## Decision

CPU exact to the M-cycle with a scanline PPU renderer. Concretely (`docs/ARCHITECTURE.md`, code in M1):

- The unit of time is the T-cycle (4.194304 MHz). Every `read`, `write` and `idle` of the `Bus` trait is one
  M-cycle and advances the timer, the PPU and the serial port by 4 T-cycles ([[bus module]]).
- The PPU keeps mode timing, LY and STAT interrupts exact to the dot and draws a whole scanline at once when
  mode 3 ends (implemented in M3; see [[PPU timing]] and [[PPU rendering]]). Mid-line register writes therefore
  have no effect on the current line, which is accepted.
- The APU is not ticked; it catches up when one of its registers is accessed and at the end of a frame.
- A pixel-FIFO renderer can replace the scanline renderer inside `ppu` without touching other modules.

## Consequences

- The CPU is verified against SingleStepTests, which record every M-cycle ([[Test suites]]); M1 passes them
  all except the two skipped files, and since M2 the exact M-cycle accesses are also checked by blargg
  `mem_timing` and `instr_timing` and by the mooneye timer, interrupt and OAM DMA ROMs.
- Cost: every bus access ticks the peripherals (and the DMA unit). Since M2 the timer advances once per
  M-cycle instead of looping over T-cycles ([[timer module]]). At M1 the combined `cpu_instrs.gb` ran at about
  108 times real time on the development PC ([[Test results]]); that figure predates the M2 changes and has not
  been repeated. Whether the speed carries over to the MCUs is measured at M4.
- Games that depend on mid-scanline effects that a scanline renderer cannot show will differ from hardware.
  Open question: which mid-line effects matter for the target game list; not yet assessed.
