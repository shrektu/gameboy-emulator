---
tags: [research, mcu, performance]
updated: 2026-12-15
---

# MCU performance

Part of [[Home]]. Decision: [[ADR-0002 RP2350 as first handheld MCU]]. Gathered in the planning session of
2026-12-14.

## Candidates

| MCU | Facts | Role |
| --- | --- | --- |
| RP2350 (Raspberry Pi Pico 2) | two Cortex-M33 at 150 MHz, 520 KB SRAM | first target |
| STM32H7 | fast enough, pricier, single core, needs external flash for ROMs | second |
| RP2040 | | only if the M4 measurement shows it is fast enough |

## Evidence from C emulators on the RP2040

- Peanut-GB based Pico-GB needs an overclock to 266 MHz to hold about 60 fps, trades accuracy for speed, and
  drops to 55-60 fps with sound on.
- Game Boy Color support in pico-peanutGB exists only on RP2350: about 35 KB extra RAM and about two thirds more
  per-scanline work for colour.
- PicoDMG reports hitting 59.75 fps about 99 percent of the time.

Sources:

- https://github.com/deltabeard/peanut-gb
- https://github.com/YouMakeTech/Pico-GB
- https://github.com/fhoedemakers/pico-peanutGB
- https://github.com/dodger-one/PicoDMG
- https://github.com/karsten98/Pico-GB

## What it means for this project

- Those emulators are C, instruction-level in spirit, and accuracy-limited. This core is exact to the M-cycle
  ([[ADR-0003 M-cycle CPU and scanline PPU]]), so its cost per frame is expected to be higher than Peanut-GB's;
  by how much is unknown until M4.
- A pixel-FIFO renderer would rule out RP2040 and put RP2350 at risk, so the PPU is a scanline renderer.
- CGB adds RAM and per-scanline work (see above), which matters for M11 on RP2350.
- RP2350 has two cores: one emulates, the other pushes lines to the LCD by DMA and feeds an I2S DAC
  (`docs/ARCHITECTURE.md`).

## Measurements so far

Only a desktop number: the combined `cpu_instrs.gb` at about 108 times real time with no PPU and no APU
([[Test results]]).

## Open questions

- M4 protocol: which ROM, which clock, whether sound and full-frame rendering are included.
- Whether the per-M-cycle work of the bus (DMA, timer, serial, PPU ticks, see [[bus module]]) is a hotspot on the MCU. The timer's per-T-cycle loop of M1 no longer exists.
- Cost of a 16-bit-per-pixel line push by DMA relative to emulation time.
