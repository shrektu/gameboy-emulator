---
tags: [adr, decision, hardware, mcu]
updated: 2026-12-14
---

# ADR-0002 RP2350 as first handheld MCU

Status: accepted as a working choice (planning session 2026-12-14); to be confirmed by the M4 measurement
([[Roadmap]]). Part of [[Home]]. Evidence in [[MCU performance]].

## Context

The handheld host needs a microcontroller fast enough to emulate in real time with video and audio. Existing C
emulators on the RP2040 need an overclock and trade accuracy for speed, see [[MCU performance]].

## Options considered

- **RP2350** (Raspberry Pi Pico 2): two Cortex-M33 cores at 150 MHz, 520 KB SRAM.
- **STM32H7**: fast enough, but pricier, single core, and needs external flash for ROMs.
- **RP2040**: considered only if the M4 measurement shows it is fast enough.

## Decision

RP2350 first, STM32H7 second, RP2040 only if M4 shows it is fast enough. The firmware design assumes two
cores: one emulates, the other pushes lines to the LCD by DMA and feeds an I2S DAC (`docs/ARCHITECTURE.md`).

## Consequences

- The core must stay cheap per scanline: this is why the PPU is a scanline renderer
  ([[ADR-0003 M-cycle CPU and scanline PPU]]) and why the core holds no framebuffer
  ([[ADR-0005 No framebuffer in the core]]).
- The core takes ROM storage as `Deref<Target = [u8]>`, so the handheld can pass flash-mapped `&'static [u8]`
  without copying ([[machine module]]).
- Two builds guard the MCU families in CI: `thumbv6m-none-eabi` (RP2040 class) and `thumbv8m.main-none-eabihf`
  (RP2350 class) ([[Development]]). That mapping of target to chip is an inference from the target names, not
  stated in the repo.
- M4 decides. Open question: the measurement protocol (which ROM, which frame budget) is not yet written.
- A pixel-FIFO PPU would rule out RP2040 and put RP2350 at risk, so it is not planned.
