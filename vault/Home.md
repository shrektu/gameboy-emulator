---
tags: [home, index]
updated: 2026-12-21
---

# Game Boy emulator knowledge base

Long-term memory of the project: what the real hardware does, what this code models, why each decision was
made, what the tests say, and what is still missing. Every commit updates the [[Changelog]] and the notes it
touches (see [[Development]]). Code carries no comments, so the explanations live here and in `docs/`.

Current state (2026-12-21): M0 to M3 and M5 to M7 are merged (PR #1 to #3 and #5 to #7); M4 (speed measurement) is
deferred until dev boards exist; M8 (browser build) and M9 (debugger, PR #9 to PR #11) are merged; M11 (Game Boy Color) is complete in four pull requests: PR 1 of 4, the machine base behind the `cgb` cargo feature, is merged (PR #12, merge `4faa526`); PR 2 (colour picture, CGB DMA, hosts with the feature) is merged (PR #13, merge `5c33499`); PR 3 (CGB sound differences, PCM12 and PCM34) is merged (PR #14, merge `152a05f`); PR 4 (the Color in the debugger's Graphics tab) is merged (PR #15, merge `fd7065a`); a follow-up fix of the known gaps (speed-switch pause, Color power-up state, a flaky debugger test) is merged (PR #16, merge `aa97056`); the DMG compatibility mode (a monochrome game on the Color model, switched on by an option of both hosts) is merged (PR #17, merge `577abf7`); M12 (save states and link cable) is done in three pull requests: PR 1 of 3, the save-state core of `gb-core` behind the `save-state` feature, is merged (PR #18, merge `9d043dc`; [[state module]]); PR 2 of 3, four save state slots per game in both apps ([[gb-host overview]], [[gb-desktop slots module]], [[gb-web main module]]), is merged (PR #19, merge `1de92fc`); PR 3 of 3, the link cable (a link port in the core, [[serial module]], and a TCP link between two desktop windows, [[gb-desktop link module]], [[ADR-0015 Link cable over TCP]]), is on `feature/link-cable`. See
[[Roadmap]].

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
- [[ADR-0008 HALT exit without an extra fetch cycle]] - why a halted CPU reads the opcode every M-cycle.
- [[ADR-0009 Wall-clock pacing until the APU exists]] - how the desktop app was paced in M5 (pacing superseded in M6).
- [[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]] - the APU model and the desktop audio pacing.
- [[ADR-0011 RTC on emulated time and BGB footer saves]] - the clock counts emulated time; desktop saves use the BGB/VBA-M footer.
- [[ADR-0012 Browser pacing audio transport and saves]] - hosts pass time in, postMessage audio, IndexedDB saves by ROM hash.
- [[ADR-0013 Console model as runtime data behind a cargo feature]] - `Model`, `ModelSpec` and the `cgb` feature.
- [[ADR-0014 Save state format and loading rules]] - the `save-state` feature, the file layout, all-or-nothing load and the validation of hostile states.

## Hardware reference (as this project models it)

- [[Memory map]] - address space, regions, echo RAM, open bus behaviour.
- [[SM83 CPU]] - registers, flags, timing rules, EI delay, HALT and the HALT bug, STOP, illegal opcodes, interrupt dispatch.
- [[Interrupts]] - IF, IE, the five sources, vectors and priority, sampling during the fetch.
- [[Cartridge header]] - header fields, checksum, ROM and RAM size codes.
- [[MBC1]] - the mapper: registers, banking modes, wrapping.
- [[MBC2]] - built-in 512 half-byte RAM, register select by address bit 8.
- [[MBC3]] - banking, RAM or RTC select, MBC30 sizing.
- [[MBC5]] - 9-bit ROM bank, rumble masks.
- [[RTC]] - the MBC3 real-time clock: 32,768 Hz steps, latch, halt, day counter.
- [[Timer]] - the 16-bit counter, DIV, TIMA, falling-edge rule, the reload cycle.
- [[Serial port]] - SB and SC, the transfer as modelled, how test ROMs print.
- [[APU]] - registers, frame sequencer, channels, DMG quirks, mixing.
- [[OAM DMA]] - the transfer timeline, OAM blocking, sources, FF46.
- [[CGB registers]] - KEY1, VBK, RP, SVBK and the plain CGB registers.
- [[CGB speed switch]] - double speed, the two clocks and the stall.
- [[CGB palettes]] - colour palettes, tile and object attributes, priorities.
- [[CGB DMA]] - general-purpose and HBlank DMA, FF51-FF55.
- [[Joypad]] - P1, buttons, the line-edge JOYPAD interrupt.
- [[PPU timing]] - modes and dot counts, STAT line, LY quirks, LCD on and off, access blocking, mode-3 length.
- [[PPU rendering]] - background, window line counter, objects, DMG priority, palettes.

## Code (crates/gb-core)

- [[gb-core overview]] - module graph, dependency rules, public API.
- [[machine module]] - `GameBoy`, the entry point (`step`, `run_frame`, `skip_frame`, the debug API `run_until`, `cpu_state` and `peek`, `set_buttons`).
- [[cpu module]] - interpreter, `Bus` trait, ALU, CB prefix.
- [[bus module]] - `SystemBus`, memory map dispatch, per-M-cycle ticking.
- [[cartridge module]] - header parsing, `Cartridge`, the `Mbc` trait and the mappers, RTC wiring.
- [[timer module]] - `Timer`.
- [[serial module]] - `Serial`.
- [[ppu module]] - `ppu/mod.rs` state machine and `ppu/render.rs` renderer.
- [[video module]] - public `Pixel`, shades, conversions and `VideoSink`.
- [[apu module]] - four channels, envelope, length, mixer, catch-up.
- [[audio module]] - public `AudioSink`, `NullAudio`, sample-rate limits.
- [[interrupts module]] - `InterruptController`.
- [[dma module]] - `Dma` state machine for OAM DMA.
- [[model module]] - `Model` and `ModelSpec`, the per-console data.
- [[cgb module]] - `CgbRegisters`: KEY1, SVBK, RP and FF72-FF75.
- [[hdma module]] - the CGB DMA state machine.
- [[joypad module]] - `Joypad` and the public `Buttons`.
- [[state module]] - `save_state` and `load_state`, the file format and the validation of loaded states (feature `save-state`).

## Code (crates/gb-host)

- [[gb-host overview]] - code shared by the desktop and browser hosts: save format, autosave, pause clock, RGBA frame with `render_until`.

## Code (apps/gb-desktop)

- [[gb-desktop overview]] - crate layout, threads, data flow between the UI and the emulation thread.
- [[gb-desktop app module]] - `GbApp`: window, menus, drag-and-drop, texture.
- [[gb-desktop emulator module]] - `EmulatorHandle` and the start-up code.
- [[gb-desktop session module]] - the emulation thread: commands, pacing, battery and audio state, debugger commands.
- [[gb-desktop debugger overview]] - the debugger window: layout, snapshot flow, known limitations.
- [[gb-desktop debugger control module]] - stop rules on the emulator thread.
- [[gb-desktop debugger disassembly module]] - the wrapper over `gb-disass-rs`.
- [[gb-desktop debugger window module]] - the second window, its toolbar, tabs and panels.
- [[gb-desktop debugger graphics module]] - the Graphics tab: decoding the snapshot into tiles, maps and sprites.
- [[gb-desktop input module]] - keyboard and gamepad bindings.
- [[gb-desktop battery module]] - `.sav` load and store.
- [[gb-desktop slots module]] - the four save state files and the notice mailbox.
- [[gb-desktop audio module]] - cpal output, ring buffer, audio-queue pacing.

## Code (apps/gb-web)

- [[gb-web overview]] - crate and page layout, data flow, commands.
- [[gb-web emulator module]] - the exported `Emulator` class and the pacing in Rust.
- [[gb-web main module]] - page start-up, frame loop, loading, pause, export and import.
- [[gb-web audio module]] - audio context and queue estimate.
- [[gb-web audio-processor module]] - the AudioWorklet that plays the samples.
- [[gb-web input module]] - keyboard and gamepad bindings.
- [[gb-web storage module]] - saves in IndexedDB.

## Testing

- [[Test suites]] - sources, pins, how each suite is judged, how to run.
- [[Test results]] - current status per suite and the speed measurement.

## Research

- [[MCU performance]] - evidence for the handheld MCU choice.
- [[Prior art]] - rustyboy and the Peanut-GB family.
- [[Licence hygiene]] - which sources the PPU was written from and the GPL caution.
- [[Toolchain and crates]] - crate versions checked on 2026-12-14, with sources.

## Workflow

- [[Development]] - commands, CI, branch model, keeping this vault current.
- [[Using the debugger]] - opening the debugger window, the keys, breakpoints, the go-to fields and the Graphics tab.
