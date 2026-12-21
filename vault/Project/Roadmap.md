---
tags: [project, roadmap, milestones]
updated: 2026-12-21
---

# Roadmap

Part of [[Home]]. Source of milestones and criteria: `README.md`. Status as of 2026-12-21 (M0 to M3 and M5 to M9 merged, M4 deferred, M11 complete: PR 1 to PR 4 of 4 merged; the known-gaps fix merged as PR #16; the DMG compatibility mode merged as PR #17, merge `577abf7`; M12 done: PR 1 of 3 merged as PR #18, merge `9d043dc`; PR 2 of 3, the save state slots in both apps, merged as PR #19, merge `1de92fc`; PR 3 of 3, the link cable, on `feature/link-cable`).

## Milestones

| M | Scope | Exit criterion (README) | Status |
| --- | --- | --- | --- |
| M0 | Repository skeleton and CI | CI runs fmt, clippy, tests and three cross builds | Done (commit `208a179`, 2026-12-14) |
| M1 | Cartridge (ROM only, MBC1), bus, SM83 CPU, basic timer and serial | Passes blargg `cpu_instrs` and the SingleStepTests | Done: merged into `master` as PR #1 (commit `bdbc16d`, merge `064b81f`, 2026-12-14, CI green) after six review rounds |
| M2 | Exact timer and interrupt timing, OAM DMA, joypad | Passes blargg `instr_timing`, `mem_timing` and the mooneye timer, interrupt and OAM DMA tests | Done: merged into `master` as PR #2 (merge `17d3d68`, 2026-12-15) |
| M3 | DMG PPU (also exact VBlank timing) | Passes `dmg-acid2`; mooneye `di_timing-GS` and `halt_ime1_timing2-GS` moved here from M2 | Done: merged into `master` as PR #3 (merge `c1dd823`, 2026-12-15). Passes dmg-acid2 (frame 8), blargg halt_bug and mem_timing-2 screenshots, `di_timing-GS`, `halt_ime1_timing2-GS` and a 9-ROM mooneye `ppu` suite |
| M4 | Speed measurement of the headless core on RP2350 and RP2040 dev boards | Picks the handheld MCU | Deferred: there are no dev boards yet |
| M5 | Desktop app with video, input and battery saves | (no explicit test criterion in README) | Done: merged into `master` as PR #5 (merge `940bb43`); manual check passed (Sebastian ran the app on dmg-acid2 and the window showed the correct picture); the README ticks M5 |
| M6 | APU and audio-paced timing | Passes blargg `dmg_sound` | Done: merged into `master` as PR #6 (merge `8785114`, 2026-12-16); blargg `dmg_sound` 01-12 pass; the desktop app plays audio with the audio-governed pacing ([[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]); the desktop audio itself has no automatic test |
| M7 | MBC2, MBC3 with RTC, MBC5 | mooneye `oam_dma/sources-GS` (needs MBC5, moved here from M2; covered and passing since M7); otherwise no explicit test criterion in README | Done: merged into `master` as PR #7 (merge `48bc9c9`, 2026-12-16); mooneye mbc1, mbc2 and mbc5 suites, `mbc3-tester` and `rtc3test` pass; `oam_dma/sources-GS` is covered and passes; the desktop app saves the RTC in the BGB/VBA-M footer ([[ADR-0011 RTC on emulated time and BGB footer saves]]) |
| M8 | Browser build | (no explicit test criterion in README) | Done: merged into `master` as PR #8 (merge `e3e24db`); the page runs ROMs with sound, keyboard, gamepad and battery saves ([[gb-web overview]]); checked with native tests and a headless browser script, not yet played by a person; GitHub Pages deploy deferred until the repository is public |
| M9 | Debugger in the desktop app | (no explicit test criterion in README) | Done: three pull requests, all merged. PR 1 (core debug API and desktop thread refactor) merged as PR #9 (merge `f8de162`); PR 2 (the debugger window) merged as PR #10 (merge `51592f8`) ([[gb-desktop debugger overview]], [[Using the debugger]]); PR 3 (graphics viewer, [[gb-desktop debugger graphics module]]) merged as PR #11 (merge `5333e4e`) |
| M10 | Handheld firmware on a dev board with LCD, I2S audio, SD card and ROM menu | (no explicit test criterion in README) | Not started |
| M11 | Game Boy Color | Passes `cgb-acid2` | Done in four pull requests: PR 1 merged as PR #12 (merge `4faa526`), PR 2 as PR #13 (merge `5c33499`; colour picture, CGB DMA, hosts; `cgb-acid2` passes), PR 3 as PR #14 (merge `152a05f`; CGB sound differences, PCM12 and PCM34; blargg `cgb_sound` 01-12 pass), PR 4 as PR #15 (merge `fd7065a`; the Color in the debugger's Graphics tab); see M11 in detail |
| M12 | Save states and link cable | (no explicit test criterion in README) | Done in three pull requests. PR 1 of 3, merged as PR #18 (merge `9d043dc`): the save-state core in `gb-core` (`save_state`, `load_state`, feature `save-state`; [[state module]], [[ADR-0014 Save state format and loading rules]]). PR 2 of 3, merged as PR #19 (merge `1de92fc`): four slots per game in the desktop app (menu, F2 and F4, files `.ss1` to `.ss4`, backup `.sav.before-load`) and in the browser page (slot buttons, F2 and F4, IndexedDB, Restore backup); shared code in `gb-host` (`slot`, `backup`, `age`; [[gb-host overview]], [[gb-desktop slots module]], [[gb-web main module]]). PR 3 of 3, on `feature/link-cable`: the link cable, a link port in the core (`set_link_attached`, `take_link_transfer`, `receive_link_transfer`, `receive_link_answer`; [[serial module]]) and a TCP link between two desktop windows with a Link cable menu ([[gb-desktop link module]], [[ADR-0015 Link cable over TCP]]); not in the browser. Criteria used for PR 3: two consoles wired by a test exchange data both ways, and a dropped link does not hang the game. Criterion used for PR 1: a machine that loads a state continues exactly like the original on real test ROMs, and no state, however damaged, panics the core |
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
- A TIMA overflow from a DIV or TAC write raises TIMER on the next tick (`overflow_pending`; replaced by the M2 reload model, see [[Timer]]).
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
([[MBC1]]), no TIMA reload delay. M2 closed the OAM DMA, joypad and TIMA reload gaps.

## M2 in detail

Scoped by a recon run of the M1 core against candidate ROMs (see [[Development]]): the failures were the TIMA
reload delay (4 timer ROMs), `ie_push` and about 12 instruction-timing ROMs that rely on OAM DMA.

Implemented (details in [[Changelog]]): per-M-cycle timer with the reload cycle ([[Timer]]); interrupt sampling
during the opcode fetch and the new dispatch order ([[SM83 CPU]], [[Interrupts]]); OAM DMA ([[OAM DMA]]);
joypad with the line-edge interrupt ([[Joypad]]).

Results ([[Test results]]): all 498,000 vectors; 17 blargg ROMs; mooneye: 13 timer, 30 interrupt and
instruction timing, 5 OAM DMA ROMs; 3 joypad tests; about 4 s for the whole suite. Review: three Codex rounds
and a simplification pass; aislop 100/100, dupehound 0.0 percent.

Moved out of M2:

- `di_timing-GS` and `halt_ime1_timing2-GS` passed before M2 only because two errors cancelled (VBlank requested
  too early by the M1 line counter, interrupts sampled too late); they need exact VBlank timing, so they move
  to M3.
- `oam_dma/sources-GS` needs MBC5: M7 (added to the `oam_dma` test in M7 and passing).
- `boot_div-*`, `boot_hwio-*` (APU register reads, M6) and the `boot_regs` variants for dmg0, mgb and sgb are not
  targeted; the core models the DMG ABC post-boot state.

## M3 in detail

Implemented (details in [[Changelog]]): the dot-accurate mode state machine with STAT, LYC, LCD on and off and
access blocking ([[PPU timing]], [[ppu module]]); the scanline renderer ([[PPU rendering]]); the public `video`
module and `GameBoy::run_frame` and `skip_frame` ([[video module]], [[machine module]]); the HALT exit change
([[ADR-0008 HALT exit without an extra fetch cycle]]).

Results ([[Test results]]): dmg-acid2 matches at frame 8; blargg halt_bug at frame 104 and mem_timing-2 at frame
164; the mooneye `ppu` suite (9 ROMs), `di_timing-GS` and `halt_ime1_timing2-GS` pass; all earlier suites still
pass. Not passing and not required: `ppu/intr_2_mode0_timing_sprites`, `ppu/lcdon_timing-GS`,
`ppu/lcdon_write_timing-GS`. Known gaps decided out of scope are listed in [[ppu module]]. Review: six Codex rounds
with 13 accepted fixes, then a simplification pass; aislop 100/100, dupehound 0.0 percent.

M4, the speed measurement of the headless core on RP2350 and RP2040 dev boards (which picks the handheld MCU,
[[MCU performance]]), is deferred because there are no boards yet. M5, the desktop app, is done (see below). Open question for M4 when boards exist: the protocol; the core has a renderer and `skip_frame`, so
the measurement can include or exclude pixel work.

## M5 in detail

Implemented on `feature/m5-desktop` ([[Changelog]], [[gb-desktop overview]]): an eframe window with menus,
drag-and-drop, scaling 1 to 6, keyboard and gamepad input, `.sav` battery saves and wall-clock pacing
([[ADR-0009 Wall-clock pacing until the APU exists]]). Two unit tests; the window itself is not tested
automatically (checked manually, see below). Review: 4 Codex rounds, 17 accepted fixes; aislop 100/100, dupehound 0 percent.

Manual check passed on 2026-12-15: Sebastian ran `cargo run -p gb-desktop -- .../dmg-acid2.gb` and the window
showed the correct dmg-acid2 picture (the "Hello World!" face). The README ticks M5 and its status line says M5;
merged as PR #5. M4 stays deferred (no boards). M6 merged as PR #6; M7 (MBC2, MBC3, MBC5) followed.

## M6 in detail

Implemented on `feature/m6-apu` ([[Changelog]]): the four-channel APU with the DMG quirks, the mixer and the
`AudioSink` API in `gb-core` ([[apu module]], [[audio module]], [[APU]]); cpal output, a 1 second ring and the
audio-governed pacing in `gb-desktop` ([[gb-desktop audio module]]). `GameBoy::new` now takes a sample rate and
`run_frame` and `skip_frame` take an audio sink.

Results ([[Test results]]): blargg `dmg_sound` 01-12 pass; `tests/audio.rs` passes; all earlier suites are
unchanged as far as reported. Review: 13 Codex rounds. The desktop audio path has no automatic test; a manual
listening check is not recorded.

## M7 in detail

Implemented on `feature/m7-mbc` ([[Changelog]]): [[MBC2]], [[MBC3]] with the [[RTC]], and [[MBC5]]; header
validation by a per-type limits table ([[Cartridge header]]); the shared `Mbc` trait with MBC1 and ROM-only moved
onto it ([[cartridge module]]); the RTC saved by the desktop app in the BGB/VBA-M footer
([[ADR-0011 RTC on emulated time and BGB footer saves]]).

Results ([[Test results]]): mooneye `emulator-only` mbc1 (12), mbc2 (7) and mbc5 (8) ROMs, `oam_dma/sources-GS`, `mbc3-tester` and the three
`rtc3test` screens pass. Notes: `oam_dma/sources-GS` (named for M7 earlier) is in the `oam_dma` test and passes; rumble is
not modelled; there is no cross-emulator check of the desktop `.sav` footer.

## M8 in detail

Implemented on `feature/m8-browser`, merged as PR #8 ([[Changelog]]): the WebAssembly crate and its page ([[gb-web overview]]), and
`crates/gb-host` with the code both hosts need ([[gb-host overview]]), which the desktop app now uses too. Decisions:
[[ADR-0012 Browser pacing audio transport and saves]]. A `web` CI job builds both parts ([[Development]]).

Results ([[Test results]]): the full `cargo test --workspace` passes, including three native `gb-web` tests and three in
`gb-host`; a headless Chromium run covered the picture, sound pacing, saves, key focus, a simulated gamepad and a dropped
ROM file. Review: the Codex loop ended with PASS after the simplification pass.

Left open:

- a person playing a game in a browser; a real gamepad and the left stick have not been tried;
- touch controls;
- the GitHub Pages deploy, which waits until the repository is public.

## M9 in detail

Three pull requests ([[Changelog]]):

1. Merged as PR #9 (merge `f8de162`): the debug API in the core (`cpu_state`, `peek`, `run_until`, [[machine module]]) and the
   move of the desktop emulator thread to `session.rs` ([[gb-desktop session module]]). No visible change.
2. Merged as PR #10 (merge `51592f8`): the debugger window of the desktop app, `render_until` in `gb-host` and the `gb-disass-rs` dependency
   ([[gb-desktop debugger overview]], [[Using the debugger]]). Results in [[Test results]]; known limitations in the
   overview note; checked by hand on a virtual X display, not on Windows, macOS or a native Wayland session.
3. Merged as PR #11 (merge `5333e4e`): the graphics viewer, a Graphics tab in the debugger window with tiles, background, window and
   sprites ([[gb-desktop debugger graphics module]], [[Using the debugger]]). Checked on a virtual X display with dmg-acid2,
   not with a commercial game, on Windows, macOS or a native Wayland session. With this PR M9 is complete.

## M11 in detail

Four pull requests ([[Changelog]]); all behind the `cgb` cargo feature, which hosts enable from PR 2 ([[ADR-0013 Console model as runtime data behind a cargo feature]]):

1. Merged as PR #12 (merge `4faa526`): the machine base in `gb-core`: `Model`, WRAM and VRAM banks, KEY1 and the speed switch with its stall, double
   speed, the serial fast clock, the small CGB registers and the CGB post-boot registers ([[model module]], [[cgb module]],
   [[CGB speed switch]]). No colour and no visible change. One of six AGE speed-switch ROMs passed then; four pass after the known-gaps fix ([[Test results]]).
2. Merged as PR #13 (merge `5c33499`): colour PPU, CGB DMA and the hosts: tile and object attributes from VRAM bank 1, palettes, OPRI, GDMA and HDMA, and the host changes that enable the feature ([[CGB palettes]], [[CGB DMA]]). `cgb-acid2` passes; `hdma_timing-C` does not ([[Test results]]).
3. Merged as PR #14 (merge `152a05f`): the CGB sound differences: length counters cleared on power off and NRx1 writes ignored while off, wave RAM readable and writable at any time while channel 3 plays, no wave RAM corruption on a retrigger, and PCM12 and PCM34 ([[APU]], [[apu module]]). blargg `cgb_sound` 01-12 pass ([[Test results]]).
4. Merged as PR #15 (merge `fd7065a`): debugger support for the CGB state: a read-only debug API for the VRAM banks and the palette RAMs, and a Graphics tab that shows both banks, the CGB palettes and the tile attributes ([[gb-desktop debugger graphics module]]).

Known-gaps fix after PR 4: merged as PR #16 (merge `aa97056`). The DMG compatibility mode (a monochrome game on the Color model, an option in both hosts) is merged as PR #17 (merge `577abf7`).

Open gaps after M11: no per-title compatibility palettes for monochrome games on the Color model (every game gets the default palettes; the only public table found does not allow automated access); no colour correction; mid-scanline palette and attribute changes are not seen; a CGB DMA byte written during mode 3 is dropped; `hdma_timing-C` fails; two of the six AGE speed-switch ROMs fail (`spsw-tima-cgbE` by design, the model is CGB C, and `spsw-mode0`, see [[CGB speed switch]]); `vblank_stat_intr-C` and the AGE `ncm` ROMs of the C model fail; the debugger shows one moment of the registers, not mid-frame effects ([[Test results]], [[Changelog]]).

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
