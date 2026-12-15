---
tags: [research, licence]
updated: 2026-12-15
---

# Licence hygiene

Part of [[Home]]. Related: [[Prior art]], [[Goals]] (the repository is private for now; MIT OR Apache-2.0 is
proposed for when it goes public).

## Rule for M3

The M3 PPU was written from specification sources only:

- Pan Docs (hardware documentation);
- the sources of the mooneye-test-suite, which are MIT-licensed; their comments state the expected hardware
  timing and the measured values the ROMs assert.

mooneye-gb, the reference emulator of the test author, is GPL-3.0 and was **not** used for M3. No code was
copied from it and it was not read as a design source for the PPU. (M2 took its timer, interrupt dispatch and OAM
DMA design from mooneye-gb, as recorded in [[Changelog]] and [[Development]]; that licence question is open, see
below.)

## Practical checks

- Do not copy code from any emulator; behaviour is taken from the documentation and the test sources, and the
  core is written in-house ([[Prior art]]).
- Any timing constant must trace to Pan Docs, a test source comment or a measurement with a test ROM; the
  calibrations in [[PPU timing]] each name their test.

## Open questions

- M2's notes name mooneye-gb files as design sources (`core/src/hardware.rs`, `core/src/hardware/timer.rs`,
  `core/src/cpu.rs`). The M2 facts do not say whether code or only behaviour was taken; the repository is not
  public yet. Before it goes public the M2 timer, dispatch and DMA code should be reviewed against that
  GPL-3.0 source, or the notes should state that only behaviour was used.
