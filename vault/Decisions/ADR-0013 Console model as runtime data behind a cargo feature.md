---
tags: [adr, decision, cgb]
updated: 2026-12-18
---

# ADR-0013 Console model as runtime data behind a cargo feature

Status: accepted (M11, PR 1). Part of [[Home]]. Related: [[model module]], [[cgb module]], [[ADR-0007 Post-boot state instead of a boot ROM]].

## Context

The handheld has little RAM, and the CGB needs four times the WRAM and twice the VRAM. The core must also keep running DMG
games exactly as before, and a later console should not scatter conditions through the code.

## Options considered

- A separate CGB core: duplicates the CPU, timer and bus.
- Runtime data only: every machine pays the CGB RAM, which the handheld cannot afford.
- A cargo feature for the memory and code, plus a runtime `Model` for the behaviour.

## Decision

The `cgb` cargo feature (off by default) sizes the banked arrays (`WRAM_BANKS`, `VRAM_BANKS`) and adds the `Model::Cgb` variant.
Everything else is runtime data: `ModelSpec` carries the values that differ and `Model::is_cgb()` gates the CGB registers.
`GameBoy::new` picks the model from header byte 0x0143 bit 7 (only `Dmg` without the feature); `GameBoy::with_model` forces
it. A DMG game keeps the grey palettes; no colourisation is planned. `size_of GameBoy` is 19,488 bytes without the feature and
52,376 with it (PR 2 added the palettes and the DMA state). The desktop and browser hosts enable the feature from PR 2.

## Consequences

- Without the feature the build is the DMG core and the handheld firmware keeps its RAM budget.
- With the feature a Dmg-model machine still allocates the larger arrays.
- A new console is one variant and one spec constant. The existing DMG tests force `Model::Dmg`, because ROMs such as blargg
  `cpu_instrs` carry the CGB flag.
- CI runs clippy, the tests and the three cross builds with and without the feature. Because the apps now turn the feature on, a workspace build always has it; the DMG-only steps use `-p gb-core`, which does not build the apps.
