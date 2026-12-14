---
tags: [project, roadmap, milestones]
updated: 2026-12-14
---

# Roadmap

Part of [[Home]]. Source of milestones and criteria: `README.md`. Status as of 2026-12-14.

## Milestones

| M | Scope | Exit criterion (README) | Status |
| --- | --- | --- | --- |
| M0 | Repository skeleton and CI | CI runs fmt, clippy, tests and three cross builds | Done (commit `208a179`) |
| M1 | Cartridge (ROM only, MBC1), bus, SM83 CPU, basic timer and serial | Passes blargg `cpu_instrs` and the SingleStepTests | Complete after six review rounds and a simplification pass; lands with the M1 commit on `feature/m1-cpu-bus-cartridge` (uncommitted when this note was written) |
| M2 | Exact timer and interrupt timing, joypad | Passes blargg `instr_timing`, `mem_timing` and the mooneye timer tests | Not started |
| M3 | DMG PPU | Passes `dmg-acid2` | Not started |
| M4 | Speed measurement of the headless core on RP2350 and RP2040 dev boards | Picks the handheld MCU | Not started |
| M5 | Desktop app with video, input and battery saves | (no explicit test criterion in README) | Not started |
| M6 | APU and audio-paced timing | Passes blargg `dmg_sound` | Not started |
| M7 | MBC2, MBC3 with RTC, MBC5 | (no explicit test criterion in README) | Not started |
| M8 | Browser build | (no explicit test criterion in README) | Not started |
| M9 | Debugger in the desktop app | (no explicit test criterion in README) | Not started |
| M10 | Handheld firmware on a dev board with LCD, I2S audio, SD card and ROM menu | (no explicit test criterion in README) | Not started |
| M11 | Game Boy Color | Passes `cgb-acid2` | Not started |
| M12 | Save states and link cable | (no explicit test criterion in README) | Not started |
| M13 | Handheld PCB | (no explicit test criterion in README) | Not started |

Open question: milestones without a measurable criterion need one before they start (for example frame
pacing, save round-trip, boot of a reference ROM list).

## M1 in detail

Done in code (see [[Test results]]): all SingleStepTests vectors except the skipped 0x10 and 0x76 files (the
test asserts 498 files and 498,000 cases), all twelve blargg `cpu_instrs` ROMs. The README ticks M1 because
this commit completes it.

Fixed during the M1 review rounds (each confirmed in code first):

- `EI; EI` no longer restarts a pending enable ([[SM83 CPU]]).
- Dispatch with the HALT bug armed pushes the HALT address, so HALT runs again after `RETI`.
- Dispatch where the PC push overwrote IE and nothing stays pending jumps to 0x0000
  (`CANCELLED_DISPATCH_VECTOR`) instead of panicking.
- A TIMA overflow from a DIV or TAC write raises TIMER on the next tick (`overflow_pending`, [[Timer]]).
- MBC1 takes its bank count from the header ROM size, rejects ROM above 2 MiB and RAM above 32 KiB; cartridges
  without a mapper accept ROM size code 0 and RAM up to 8 KiB; types 0x00 and 0x01 have no RAM chip, so their
  header RAM size code is ignored and RAM size is 0 (round 5; [[Cartridge header]], [[MBC1]]).
- A serial transfer runs only while SC bits 7 and 0 are both set ([[Serial port]]).
- Post-boot F is 0xB0, or 0x80 when the header checksum byte is 0x00 ([[ADR-0007 Post-boot state instead of a boot ROM]]).
- The fetch script installs each part atomically and keeps a `.pin` file per part; round 5 made it download,
  verify and extract before removing the old directory ([[Test suites]]).

Round 6 found nothing in the core and two script findings were rejected (a hand-deleted fixture with `.pin`
left in place fails the tests loudly; an interruption between `rm` and `mv` removes the `.pin` so the next run
refetches). The review loop ended there: six Codex rounds in total.

Review findings rejected for M1, now known gaps: STOP does not reset DIV and is modelled as HALT (real STOP
mode comes with the CGB speed switch in M11); MBC1M multicarts are not detected; SB changes only when the whole
transfer ends; the serial output is a single slot the host must drain after every step (a serial sink comes
with `run_frame` in M3).

Known out-of-scope gaps after M1 (belong to later milestones): no PPU rendering, no STAT modes, no LYC
compare, no OAM DMA, VRAM and OAM always accessible ([[PPU timing]]), no joypad, no APU, no MBC2/3/5
([[MBC1]]), no TIMA reload delay.

## Dependency graph

The ordering below is derived from the README criteria and from what each feature needs; it is not a
commitment from the owner. Open question: whether M4 can run before M5 and M6 (it needs only a headless
core that renders lines).

```mermaid
graph TD
    M0[M0 skeleton and CI]
    M1[M1 CPU bus cartridge]
    M2[M2 exact timing and joypad]
    M3[M3 DMG PPU]
    M4[M4 MCU speed measurement]
    M5[M5 desktop app]
    M6[M6 APU]
    M7[M7 MBC2 MBC3 MBC5]
    M8[M8 browser build]
    M9[M9 debugger]
    M10[M10 handheld firmware]
    M11[M11 Game Boy Color]
    M12[M12 save states and link cable]
    M13[M13 handheld PCB]
    M0 --> M1
    M1 --> M2
    M1 --> M3
    M2 --> M3
    M3 --> M4
    M3 --> M5
    M2 --> M5
    M1 --> M7
    M5 --> M6
    M5 --> M8
    M6 --> M8
    M7 --> M8
    M5 --> M9
    M4 --> M10
    M6 --> M10
    M7 --> M10
    M3 --> M11
    M5 --> M12
    M10 --> M13
```

Reasons for the edges: M2 and M3 need the M1 core; the PPU raises STAT and VBlank interrupts so exact
interrupt timing (M2) comes first; M4 needs a core that produces lines to measure; M5 needs video (M3) and
the joypad (M2); M6 uses the audio-paced timing of the desktop host; M8 and M10 need audio and mappers to run
real games; M11 builds on the DMG PPU; M13 follows a working dev-board handheld.

## How this note is maintained

When a milestone changes status, update the table, add a [[Changelog]] entry and adjust [[Home]] if a note
was added.
