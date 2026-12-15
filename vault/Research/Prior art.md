---
tags: [research, prior-art]
updated: 2026-12-15
---

# Prior art

Part of [[Home]]. Gathered in the planning session of 2026-12-14.

## rustyboy

https://github.com/vbonduro/rustyboy has the same layout as this project: a `no_std` core, a wasm-bindgen web
client and Embassy firmware for the Pico 2W. It emulates DMG only, with MBC1 and MBC3. It is a comparison
reference, not a dependency.

## Peanut-GB family (C)

- Peanut-GB (https://github.com/deltabeard/peanut-gb): single-header C emulator, the base of several Pico ports.
- Pico-GB variants: https://github.com/YouMakeTech/Pico-GB, https://github.com/karsten98/Pico-GB.
- pico-peanutGB (https://github.com/fhoedemakers/pico-peanutGB): adds Game Boy Color on RP2350 only.
- PicoDMG (https://github.com/dodger-one/PicoDMG).

Numbers from these projects are in [[MCU performance]].

## Policy

The core is written in-house because it is the point of the project. Everything around it (windowing, audio,
HAL, wasm glue, SD card, tests) comes from libraries ([[Toolchain and crates]]). Comparing behaviour with
rustyboy or Peanut-GB is allowed when debugging, but no code is copied.
mooneye-gb (GPL-3.0) was not used for M3; see [[Licence hygiene]].
Open question: the licence of any code studied has to be respected if the project goes public (MIT OR
Apache-2.0 proposed, see [[Goals]]).
