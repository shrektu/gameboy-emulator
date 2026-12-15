---
tags: [home, index]
updated: 2026-12-15
---

# Game Boy emulator knowledge base

Long-term memory of the project: what the real hardware does, what this code models, why each decision was
made, what the tests say, and what is still missing. Every commit updates the [[Changelog]] and the notes it
touches (see [[Development]]). Code carries no comments, so the explanations live here and in `docs/`.

Current state (2026-12-15): M0 and M1 done (M1 merged as PR #1), M2 implemented on
`feature/m2-timing-dma-joypad` and pending commit and merge. See [[Roadmap]].

## Project

- [[Goals]] - what the project is for, the three hosts, scope and non-goals.
- [[Roadmap]] - milestones M0-M13 with status, exit criteria and a dependency graph.
- [[Changelog]] - one dated entry per commit, newest first.
- [[Glossary]] - DMG, CGB, SM83, T-cycle, M-cycle, MBC, PPU, APU, LY, STAT, IME, HALT bug, VBlank and more.

## Decisions

- [[ADR-0001 Rust with one no_std core]] - why Rust, and why one crate serves desktop, browser and handheld.
- [[ADR-0002 RP2350 as first handheld MCU]] - MCU ranking and the evidence behind it.
- [[ADR-0003 M-cycle CPU and scanline PPU]] - the accuracy level the core targets.
- [[ADR-0004 Browser host without egui]] - wasm-bindgen library plus a TypeScript page.
- [[ADR-0005 No framebuffer in the core]] - scanline sinks instead of a frame buffer.
- [[ADR-0006 Test ROMs downloaded never committed]] - pinned downloads with a checksum.
- [[ADR-0007 Post-boot state instead of a boot ROM]] - registers start as after the boot ROM.

## Hardware reference (as this project models it)

- [[Memory map]] - address space, regions, echo RAM, open bus behaviour.
- [[SM83 CPU]] - registers, flags, timing rules, EI delay, HALT and the HALT bug, STOP, illegal opcodes, interrupt dispatch.
- [[Interrupts]] - IF, IE, the five sources, vectors and priority, sampling during the fetch.
- [[Cartridge header]] - header fields, checksum, ROM and RAM size codes.
- [[MBC1]] - the mapper: registers, banking modes, wrapping.
- [[Timer]] - the 16-bit counter, DIV, TIMA, falling-edge rule, the reload cycle.
- [[Serial port]] - SB and SC, the transfer as modelled, how test ROMs print.
- [[OAM DMA]] - the transfer timeline, OAM blocking, sources, FF46.
- [[Joypad]] - P1, buttons, the line-edge JOYPAD interrupt.
- [[PPU timing]] - what M1 models (LY, 154 lines, VBlank) and what is missing.

## Code (crates/gb-core)

- [[gb-core overview]] - module graph, dependency rules, public API.
- [[machine module]] - `GameBoy`, the entry point.
- [[cpu module]] - interpreter, `Bus` trait, ALU, CB prefix.
- [[bus module]] - `SystemBus`, memory map dispatch, per-M-cycle ticking.
- [[cartridge module]] - header parsing, `Cartridge`, MBC1 mapper.
- [[timer module]] - `Timer`.
- [[serial module]] - `Serial`.
- [[ppu module]] - `Ppu` stub: line counter, VRAM, OAM, registers.
- [[interrupts module]] - `InterruptController`.
- [[dma module]] - `Dma` state machine for OAM DMA.
- [[joypad module]] - `Joypad` and the public `Buttons`.

## Testing

- [[Test suites]] - sources, pins, how each suite is judged, how to run.
- [[Test results]] - current status per suite and the speed measurement.

## Research

- [[MCU performance]] - evidence for the handheld MCU choice.
- [[Prior art]] - rustyboy and the Peanut-GB family.
- [[Toolchain and crates]] - crate versions checked on 2026-12-14, with sources.

## Workflow

- [[Development]] - commands, CI, branch model, keeping this vault current.
