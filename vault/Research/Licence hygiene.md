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

mooneye-gb, the reference emulator of the test author, is GPL-3.0 and was **not** used for M3.

## Decision for M2 (2026-12-15, Sebastian)

mooneye-gb was used only as a behaviour reference for the M2 timer, interrupt dispatch and OAM DMA. No code was
copied from it. The implementation was written from the observed hardware behaviour and the MIT-licensed test
ROM sources. This closes the open question that was recorded here earlier.

## Rule going forward

- GPL emulators are behaviour references only, never code sources, and their code is never shown to the
  implementer.

## Practical checks

- Do not copy code from any emulator, and do not paste or show GPL code to the implementer; behaviour is taken from the documentation and the test sources, and the
  core is written in-house ([[Prior art]]).
- Any timing constant must trace to Pan Docs, a test source comment or a measurement with a test ROM; the
  calibrations in [[PPU timing]] each name their test.

## Open questions

None. (The M2 question about mooneye-gb was closed by the decision above.)
