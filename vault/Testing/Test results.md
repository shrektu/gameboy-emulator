---
tags: [testing, results]
updated: 2026-12-21
---

# Test results

Part of [[Home]]. Suite descriptions: [[Test suites]]. Status for the M3 work (`feature/m3-ppu`,
merged as PR #3, 2026-12-15), as reported by the coordinator; the tests were not re-run while updating this
vault. M1, M2 and M3 are merged (PR #1, #2, #3).

## Status per suite

| Suite | Status | Detail |
| --- | --- | --- |
| SingleStepTests sm83 | Pass | All 498,000 vectors (498 files; `10.json` and `76.json` skipped); the test asserts the exact counts |
| blargg cpu_instrs | Pass | 12 of 12 (11 individual and the combined ROM) |
| blargg instr_timing | Pass | 1 of 1 (new in M2) |
| blargg mem_timing | Pass | 4 of 4: three individual ROMs and the combined ROM (new in M2) |
| mooneye timer | Pass | 13 of 13 (9 passed before M2, the TIMA reload ROMs need the M2 timer) |
| mooneye interrupts and instruction timing | Pass | 32 ROMs, list in `tests/mooneye.rs` ([[Test suites]]), including `interrupts/ie_push`, `di_timing-GS` and `halt_ime1_timing2-GS` (the last two moved here from the Not targeted rows when M3 fixed VBlank timing and the HALT exit) |
| mooneye OAM DMA | Pass | 6 of 6 since M7 (5 from M2 plus `oam_dma/sources-GS`) |
| joypad (own ROMs) | Pass | 3 of 3 |
| mooneye ppu | Pass | 9 of 9 (new in M3): `hblank_ly_scx_timing-GS`, `intr_1_2_timing-GS`, `intr_2_0_timing`, `intr_2_mode0_timing`, `intr_2_mode3_timing`, `intr_2_oam_ok_timing`, `stat_irq_blocking`, `stat_lyc_onoff`, `vblank_stat_intr-GS` |
| mooneye ppu (not required) | Fail | `ppu/intr_2_mode0_timing_sprites`, `ppu/lcdon_timing-GS`, `ppu/lcdon_write_timing-GS` |
| screenshot dmg-acid2 | Pass | matches the reference at frame 8 (new in M3) |
| screenshot blargg halt_bug | Pass | matches at frame 104 |
| screenshot blargg mem_timing-2 | Pass | matches at frame 164 |
| `skip_frame` test | Pass | 60 skipped frames then a rendered frame equals the dmg-acid2 reference |
| mooneye `oam_dma/sources-GS` | Pass | needs MBC5; added to the `oam_dma` test in M7 |
| mooneye emulator-only mbc1 | Pass | 12 of 12 (new in M7) |
| mooneye emulator-only mbc2 | Pass | 7 of 7 (new in M7) |
| mooneye emulator-only mbc5 | Pass | 8 of 8 (new in M7) |
| screenshot mbc3-tester | Pass | matches the DMG reference (new in M7) |
| rtc3test basic, range, sub-second writes | Pass | 3 of 3 screens (new in M7) |
| `advance_rtc` API test | Pass | `tests/rtc.rs` (new in M7) |
| mooneye `boot_div-*`, `boot_hwio-*`, `boot_regs` for dmg0, mgb, sgb | Not targeted | APU register reads (M6) or other models; the core models the DMG ABC post-boot state |
| mooneye `boot_div-cgbABCDE`, `boot_regs-cgb` | Pass | on `Model::Cgb`, since the known-gaps fix after M11 PR 4; they run in the compatibility mode since the change after it ([[Test suites]]) |
| mooneye `boot_hwio-C`, `unused_hwio-C` | Pass | on `Model::Cgb` in the compatibility mode ([[Test suites]]) |
| dmg-acid2 on `Model::Cgb` | Pass | against `dmg-acid2-cgb.png`, pixel for pixel |
| blargg dmg_sound | Pass | 12 of 12 (`01-registers` to `12-wave write while on`) through the cartridge-RAM result runner (new in M6) |
| audio tests (`tests/audio.rs`) | Pass | silence exactly zero, about 803 samples per frame at 48 kHz, DAC decay (new in M6) |
| blargg cgb_sound | Pass | 12 of 12 on `Model::Cgb` (M11 PR 3); five of them (08, 09, 10, 11, 12) failed on the DMG behaviour before the CGB differences were added |
| cgb-acid2 | Pass | matches `cgb-acid2.png` pixel for pixel on `Model::Cgb` (M11 PR 2, PR #13) |

Quality gates for M3: aislop 100/100, dupehound 0.0 percent duplicates. The suite runtime after M3 was not
reported (it was about 4 s after M2). CI was green for M1 (PR #1); the M2 PR #2 merged. Open question: CI state
of the M3 branch (record after the first push).

Recon before M2 (M1 core against candidate ROMs, probe program outside the repo): passing already were blargg
`instr_timing` and `mem_timing`, 9 of 13 mooneye timer ROMs and most mooneye interrupt ROMs; failing were the
TIMA reload delay (4 timer ROMs), `ie_push` and about 12 instruction-timing ROMs that rely on OAM DMA.
`di_timing-GS` and `halt_ime1_timing2-GS` passed before M2 only because two errors cancelled (VBlank requested
too early, interrupts sampled too late).

M3 calibrations, each with its test (details in [[PPU timing]] and [[ADR-0008 HALT exit without an extra fetch cycle]]):
the HALT exit without an extra fetch cycle (fixed `di_timing-GS`, `halt_ime1_timing2-GS`, all `intr_2_*` and
`intr_1_2_timing-GS`); the STAT line and LYC flag frozen while the LCD is off (`stat_lyc_onoff`); the CPU-visible
LY reading the next line from dot 452 (`hblank_ly_scx_timing-GS`). The screenshot comparison was checked to be
strict: mismatched pairs differ by thousands of pixels.

## gb-desktop (M5)

Two unit tests (battery store and load including the wrong-size `.bak` case and the `.sav`/`.SAV` ROM names; the
emulation thread writing the `.sav` of a generated MBC1 + RAM + battery ROM on stop) pass, as reported by the
coordinator on `feature/m5-desktop` (2026-12-15). The window is not tested automatically. Manual check passed
on 2026-12-15: Sebastian ran `cargo run -p gb-desktop -- .../dmg-acid2.gb` and the window showed the correct
dmg-acid2 picture (the "Hello World!" face). Gates: aislop 100/100, dupehound 0 percent. The core suites are unchanged.

## M6 (APU and desktop audio)

As reported for `feature/m6-apu` (2026-12-16; the tests were not re-run while updating this vault): blargg
`dmg_sound` 01-12 and `tests/audio.rs` pass. The desktop audio path (cpal output, ring, pacing governor) has no
automatic test and no manual listening result is recorded; the previous manual check covered only the picture.
Review: 13 Codex rounds.

## M7 (mappers and RTC)

As reported for `feature/m7-mbc` (2026-12-16, merged as PR #7; the tests were not re-run while updating this
vault): the mapper suites, `rtc3test`, `mbc3-tester` and the desktop RTC tests listed above pass. The desktop
RTC footer is tested only by unit tests; no manual check with another emulator's save is recorded.

## M9 (debug API, PR 1 of 3)

Merged as PR #9 (merge `f8de162`). The three tests in `debug_api.rs` pass with the workspace tests, clippy and fmt
([[Test suites]]). Speed check on the development PC: 12 alternating runs on dmg-acid2, median 528 frames per second on
`master` and 520 with PR 1, spread 405 to 694 on a busy machine; no measurable slowdown.

## M9 (debugger window, PR 2 of 3)

Merged as PR #10 (merge `51592f8`). On `feature/m9-debugger-window` (2026-12-17): `cargo fmt --all --check`, `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo test --workspace` and `cargo build -p gb-host --target wasm32-unknown-unknown`
pass, as reported by the implementer; the new tests ran repeatedly without a failure ([[Test suites]]). The window was
driven by hand on a virtual X display (Xvfb): menu, F5, F11, F10 on a plain instruction, run one frame, a click to set a
breakpoint, hitting it twice, removing it, both "Go to" fields, wheel scrolling, a narrow window and closing. Not
checked: Windows, macOS and a native Wayland session. There is no speed measurement for this PR; detached, a frame
runs through `render_until` with a callback that never stops, which `render_frame` was already defined as.

## M9 (graphics viewer, PR 3 of 3)

On `feature/m9-graphics-viewer` (2026-12-17, merged as PR #11, merge `5333e4e`): `cargo fmt --all --check`, `cargo clippy --workspace
--all-targets -- -D warnings` and `cargo test --workspace` pass, as reported by the implementer; the three new tests
compare the decoded images with rendered frames ([[Test suites]]). The four sub-views were driven by hand on a virtual X
display (Xvfb) with dmg-acid2: tiles with hover, background with its outline and hover, window, and the scrolled sprite
grid, also at the minimum window size, and Go to from the Graphics tab. Not checked: a commercial game, Windows, macOS and a native Wayland session. dmg-acid2 changes registers in the
middle of a frame, so the maps shown at a pause do not look like the final picture; that is the documented limit.

## M8 (browser build)

On `feature/m8-browser` (2026-12-17, merged as PR #8): `cargo test --workspace` ran in full after the simplification pass
with 0 failures, as reported by the coordinator. That includes the `gb-desktop` tests, the three `gb-host` tests and the
three native `gb-web` tests. The development machine has no ALSA headers, so the build there uses the pkg-config shim from
[[Development]]. Review: the Codex loop ended with PASS.

The page was checked with a local headless Chromium script (reported results; the script is not in the repository):

| Check | Result |
| --- | --- |
| Picture, with and without permission to play sound | Pass |
| Save written to IndexedDB, exported, and loaded again after a page reload | Pass |
| Keyboard focus: game keys against toolbar buttons | Pass |
| Simulated standard gamepad (`navigator.getGamepads` replaced by a stub) | Pass: all eight mapped buttons, press and release |
| ROM file dropped on the page (synthetic drop event) | Pass: the ROM loads |
| Sound pacing | about 1.00x speed and no underruns in the last three runs of 8 s each, on a loaded machine |

Not checked:

- No human has played a game in the browser yet, so nobody has judged the sound or the controls.
- A real gamepad and the left stick were not tried.
- Browsers other than Chromium were not reported as checked.

## M11 (known-gaps fix after PR 4)

On `bugfix/m11-known-gaps` (2026-12-18, from master `fd7065a`; merged as PR #16, merge `aa97056`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p gb-core --all-targets -- -D warnings` (with and without `--features cgb`), `cargo test --workspace --no-fail-fast`, `cargo test -p gb-core` (with and without the feature) pass; `gb-core` builds for the three cross targets with and without the feature.

AGE speed-switch ROMs on `Model::Cgb` (before / after the pause was rebuilt, [[CGB speed switch]]):

| ROM | Before | After | Remark |
| --- | --- | --- | --- |
| `spsw-div-cgbBCE` | Pass | Pass | |
| `spsw-tima-cgbBC` | Fail | Pass | the timer runs during the pause; reset edges in two steps |
| `spsw-tima-cgbE` | Fail | Fail by design | CGB E delays the 65 and 16 KHz reset edges by one M-cycle; the model is CGB C |
| `spsw-stop-prefetch-cgbBCE` | Fail | Pass | the second byte is read before the pause; TIMA is 0x80 after it |
| `spsw-ch2-lc-delay-cgbBCE` | Fail | Pass | the APU runs during the pause; the frame sequencer lag bit |
| `spsw-mode0-cgbBCE` | Fail | Fail | the STAT mode-0 edge in normal speed (before any switch) and a CPU to LCD phase after switches; section 3 of 5 LY reads is one M-cycle off |

Mooneye boot ROMs on `Model::Cgb` (all are monochrome-header ROMs):

| ROM | Before | After | Remark |
| --- | --- | --- | --- |
| `boot_div-cgbABCDE` | Fail | Pass | DIV counter 0x2674 |
| `boot_div-cgb0` | Fail | Fail | needs 0x2880 (another revision) |
| `boot_regs-cgb` | Fail | Pass | DE 0x0008 and HL 0x007C for a cartridge without the CGB flag |
| `boot_hwio-C` | Fail | Fail | nine registers differ, all in the compatibility-mode form: SC 0x7E (we read 0x7F), KEY1, RP, FF70 and FF74 read 0xFF, BCPS 0xC8, OCPS 0xD0, OCPD 0xFF, OPRI 0xFF |
| `unused_hwio-C` | Fail | Fail | same compatibility-mode cause, not analysed per bit |
| `ppu/vblank_stat_intr-C` | Fail | Fail | no start line and dot of the PPU (scanned in 4-dot steps) makes it pass |

Mealybug `dma/hdma_timing-C` was run again with the new counter: unchanged (it needs a different LCD start phase, not boot data), still not in the suite. The flaky `breakpoint_after_halt_stops_once` was reproduced with a 300 ms sleep between starting the emulator and attaching the debugger (it failed with the 10 s timeout every time), then fixed in the test: the ROM polls the joypad and the test presses A after the attach is visible in the snapshot. With the same sleep it passes; 400 consecutive runs under six busy loops (60 s) passed. `speed_switch_during_drawing_keeps_every_line_and_stops_once` hard-coded the old pause (the frame ended inside the new, longer pause) and now runs two frames.

## M11 (the Color in the debugger, PR 4 of 4)

On `feature/m11-cgb-debugger` (2026-12-18, merged as PR #15, merge `fd7065a`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p gb-core --all-targets -- -D warnings` (with and without `--features cgb`), `cargo test --workspace`, `cargo test -p gb-core` and `cargo test -p gb-core --features cgb` pass; `gb-core` builds for the three cross targets with and without the feature. New tests: `video_debug_api_reads_both_vram_banks_and_the_palette_ram` (`tests/cgb.rs`), `video_debug_api_on_dmg_reads_bank_zero_and_empty_palette_ram` (`tests/debug_api.rs`, runs with and without the feature) and in `graphics/tests.rs` `color_background_and_window_match_the_rendered_frame`, `color_sprites_match_the_rendered_frame` and `cgb_acid2_tiles_show_bank_one_and_the_stable_rows_agree`. The viewer pictures of the synthetic Color scenes equal the rendered frame pixel for pixel; on `cgb-acid2` rows 7 to 39 agree and the rest differs because the ROM changes registers in the middle of the frame. `breakpoint_after_halt_stops_once` timed out once under load in `cargo test --workspace` and passed when run alone.

## M11 (CGB machine base, PR 1 of 4)

On `feature/m11-cgb-core` (2026-12-17, merged as PR #12, merge `4faa526`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass with and without `--features gb-core/cgb`; `gb-core` builds for `thumbv6m-none-eabi`, `thumbv8m.main-none-eabihf` and `wasm32-unknown-unknown`, each with and without `--features cgb`. With the feature blargg `cpu_instrs`, `instr_timing` and `mem_timing` pass on `Model::Cgb`. AGE speed-switch ROMs: one of six passes (`spsw-div-cgbBCE`), see [[Test suites]]. `size_of GameBoy<&[u8], &mut [u8]>`: 19,472 bytes without the feature, 52,240 with it. Speed was not measured.

## M11 (CGB colour, CGB DMA and hosts, PR 2 of 4)

On `feature/m11-cgb-color` (2026-12-18, merged as PR #13, merge `5c33499`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p gb-core --all-targets -- -D warnings` (with and without `--features cgb`), `cargo test --workspace`, `cargo test -p gb-core` and `cargo test -p gb-core --features cgb` pass; `gb-core` builds for the three cross targets with and without the feature. New tests in `tests/cgb.rs`: `cgb-acid2` matches `cgb-acid2.png` pixel for pixel (colours compared through `to_rgba8888`), and the Fibonacci check passes for same-suite `dma/gbc_dma_cont`, `dma/gdma_addr_mask`, `dma/hdma_lcd_off`, `dma/hdma_mode0`, `ppu/blocking_bgpi_increase` and mealybug `dma/hdma_during_halt-C` (mealybug ROMs report through the same Fibonacci registers at `ld b,b` and also print a result table with FAILED or PASSED; there are no reference pictures for the two DMA ROMs).

Mealybug `dma/hdma_timing-C` fails: 44 of the 56 result bytes match. All DIV duration checks (single and double speed) match; the STAT and FF55 reads taken a few M-cycles after the FF55 write do not (for example STAT reads 3 where hardware reads 0 one M-cycle later, FF55 reads 00 where hardware reads FF). Best reason: the whole pattern moves by about two dots when the LCD start phase is changed in an experiment (it reached 54 of 56 with a two-dot earlier LCD start on the Cgb model), so it looks like the LCD-on and HBlank phase against the CPU and not the DMA logic; not fixed because the PPU timing is shared and no other ROM asks for it. `size_of GameBoy<&[u8], &mut [u8]>`: 19,488 bytes without the feature, 52,376 with it. Speed was not measured.

The extra M-cycle of an HBlank block (9 instead of Pan Docs' 8 in normal speed) is the one place where hardware-verified ROMs and Pan Docs disagree: with 8, `hdma_during_halt-C` and the DIV measurements of `hdma_timing-C` fail, with 9 they pass. General-purpose DMA keeps 8.

## M11 (CGB sound differences, PR 3 of 4)

On `feature/m11-cgb-sound` (2026-12-18; merged as PR #14, merge `152a05f`): the same format and cross-target checks as PR 2 pass. blargg `cgb_sound` 01-12 on `Model::Cgb`: after the runner fix (below) and before the CGB differences 08 (len ctr during power), 09 (wave read while on), 10 (wave trigger while on), 11 (regs after power) and 12 (wave) failed and 01-07 passed; after them all twelve pass. `dmg_sound` 01-12 still pass on the Dmg model. PCM12 and PCM34 are checked by one test in `tests/cgb.rs`; no ROM here checks their values over time.

The cartridge-RAM runner used to stop as soon as it saw the signature with status 0, which is the state for about 50 T-cycles before the ROM writes 0x80, so every `dmg_sound` test passed without running the ROM. The runner now waits for the status 0x80 and then for the end of the run; the twelve `dmg_sound` ROMs pass honestly.

No disagreement between Pan Docs and a hardware-verified ROM turned up in this PR.

## Speed measurement

Measured at M1 (before the M2 and M3 changes; not repeated since, and the M3 renderer now adds pixel work): combined `cpu_instrs.gb` on the development PC, release build: 53.48 s of emulated time finished in 0.49 s,
about 108 times real time. This includes no PPU rendering and no APU. It is the first data point for
[[MCU performance]]; it does not transfer to a microcontroller (M4 measures that on RP2350 and RP2040 boards).
The harness limit is 60 s of emulated time, so the combined ROM uses about 89 percent of its budget in
emulated time (derived: 53.48 / 60).

## Known failing behaviour (not caught by any test)

- CGB: two of the six AGE speed-switch ROMs fail: `spsw-tima-cgbE` (the model is CGB C) and `spsw-mode0-cgbBCE` (the STAT mode-0 phase in normal speed and after a switch). The mooneye `boot_div-cgb0` and `vblank_stat_intr-C` fail, and the seven AGE `ncm` ROMs of the C model (compatibility-mode PPU timing; [[Test suites]]). Mealybug `hdma_timing-C` fails.
Behaviour that no test covers (the dispatch and timer paths are now checked by mooneye ROMs, see above):

- Dispatch with the HALT bug armed (the vectors report no pending interrupts; no mooneye ROM is known to cover it).
- Timer registers in isolation (no unit test).
- Mid-line register changes, the DMG STAT-write quirk and the other [[ppu module]] gaps (decided out of scope).
- OAM DMA from source pages 0xFE and 0xFF (the WRAM mirror choice; no ROM is known to check it).
- The `RomOnly` mapper path and MBC1 RAM (the blargg ROMs are MBC1 without RAM).
- Serial transfer cancellation.

Open question: add module-level regression tests for these through the public API (tests only after a module
works as a whole, see [[Development]]).

## History

- 2026-12-14: first run of all M1 suites on the development PC (entry in [[Changelog]]).
- 2026-12-14: after six review rounds the suites still pass; the whole test suite runs in about 3 s (the dev
  profile uses `opt-level = 1` because the ROM tests are too slow unoptimised).
- 2026-12-15: M2 suites added (blargg `instr_timing`, `mem_timing`, mooneye timer, interrupt and OAM DMA ROMs, joypad tests); all pass; suite runtime about 4 s.
- 2026-12-15: M3 suites added (mooneye `ppu` suite, `di_timing-GS`, `halt_ime1_timing2-GS`, screenshot tests); all required ones pass.
- 2026-12-15: M5 added two `gb-desktop` unit tests; manual check of the app passed (dmg-acid2 picture correct).
- 2026-12-16: M6 added blargg `dmg_sound` 01-12 and `tests/audio.rs`; all pass.
- 2026-12-16: M7 added the mooneye mbc1, mbc2 and mbc5 suites, `mbc3-tester`, `rtc3test` and the RTC API test; all pass.
- 2026-12-17: M8 added three `gb-web` tests and the `gb-host` tests; all pass. The page was checked with a headless browser script only.
- 2026-12-18: M11 PR 2 added `cgb-acid2` and six DMA and palette ROMs to `tests/cgb.rs`; all pass except mealybug `hdma_timing-C`, which was tried and is not in the suite.
- 2026-12-18: M11 PR 3 added blargg `cgb_sound` 01-12 and the PCM test; all pass; the cartridge-RAM runner was fixed to wait for the running status.
- 2026-12-18: the known-gaps fix after M11 PR 4 rebuilt the speed-switch pause: four of six AGE ROMs pass, plus mooneye `boot_div-cgbABCDE` and `boot_regs-cgb`; the flaky debugger test was fixed.
- 2026-12-18: the DMG compatibility mode: dmg-acid2 on the Color model matches `dmg-acid2-cgb.png`; mooneye `boot_hwio-C` and `unused_hwio-C` pass; the AGE `ncm` ROMs and `vblank_stat_intr-C` fail.
- 2026-12-17: M11 PR 1 added `tests/model.rs`, `tests/cgb.rs` and the CGB runs of the DMG-forced suites; all pass with and without the feature.

## M11 (DMG compatibility mode)

On `feature/cgb-compatibility-mode` (2026-12-18, from master `aa97056`; merged as PR #17, merge `577abf7`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p gb-core --all-targets -- -D warnings` (with and without `--features cgb`), `cargo test --workspace --no-fail-fast`, `cargo test -p gb-core` (with and without the feature) pass; `gb-core` builds for the three cross targets with and without the feature; the web job's `pnpm install --frozen-lockfile`, `pnpm build:wasm`, `pnpm build` and `pnpm format:check` pass.

Monochrome ROMs on `Model::Cgb` (before: full Color mode, after: compatibility mode):

| ROM | Before | After | Remark |
| --- | --- | --- | --- |
| dmg-acid2 against `dmg-acid2-cgb.png` | not run | Pass | pixel for pixel; the default compatibility palettes and the DMG renderer |
| mooneye `boot_hwio-C` | Fail | Pass | nine registers (SC, KEY1, RP, FF70, FF74, VBK, BCPS, OCPS, OCPD and OPRI as in the compatibility mode) |
| mooneye `bits/unused_hwio-C` | Fail | Pass | BCPD and OCPD read 0xFF whatever is written |
| mooneye `ppu/vblank_stat_intr-C` | Fail | Fail | PPU timing; unchanged |
| mooneye `boot_regs-cgb`, `boot_div-cgbABCDE`, `rapid_toggle` | Pass | Pass | now run in the compatibility mode |
| AGE `ncm` ROMs (BC variants) | not run | Fail | seven ROMs, see [[Test suites]]; the PPU timing is not bent |

## M12 (save states, PR 1 of 3)

On `feature/save-states` (2026-12-18, from master `577abf7`; merged as PR #18, merge `9d043dc`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo clippy -p gb-core --all-targets -- -D warnings` with no features, `cgb`, `save-state` and `cgb,save-state` are clean; `cargo test --workspace --no-fail-fast` and `cargo test -p gb-core` with the four feature sets pass (`save-state`: 7 save-state tests, `cgb,save-state`: 10; the test file takes about 10 s, the hostile-data test about half of it). `gb-core` builds for `thumbv6m-none-eabi`, `thumbv8m.main-none-eabihf` and `wasm32-unknown-unknown` with no features, `cgb` and `cgb,save-state`.

| Check | Result |
| --- | --- |
| Continuation after a load (dmg_sound, dmg-acid2, rtc3test, cgb-acid2, dmg-acid2 in compatibility mode, a synthetic Color ROM with speed switch, HDMA, sound and clock), save points at a frame boundary, inside a frame (`run_until`) and after bare `step`s | Pass: video and audio hashes of every frame, the re-saved state bytes, cartridge RAM and clock are identical |
| State size (release, 30 frames in) | 50 329 bytes for a DMG ROM and 50 331 for a Color ROM with the `cgb` feature (about 17.5 KB without it), plus the cartridge RAM; `MAX_STATE_BYTES` is 181 915 with the feature |
| ROM identifier | CRC-32 over the ROM: 6.7 ms for a 2 MiB ROM on the desktop (about 2 ms per MiB with the `crc` crate, 17 ms for 8 MiB; 3.4 ms with its `Table<16>`), paid on every save and load; save and load of a 32 KiB ROM take about 0.3 ms |
| Speed | `run_frame` over 1500 frames of dmg-acid2, cgb-acid2 and cgb_sound: master and this branch with `save-state` on are equal within the noise of the machine (about 2.3 to 2.8 s each) |

Fuzz campaigns (outside the repository, on a copy of `gb-core` built with overflow checks, 4 threads; the copy derives `Serialize` for the state so a field-level fuzzer can edit it):

- Field-level sweep: every leaf of the decoded state of 196 seed states (14 ROM and model combinations, 7 save points each, plus a variant of each with CGB DMA mid-transfer) replaced by 85 extreme values, then re-sealed with a correct checksum: 488 089 cases of 4.09 million possible in 580 s (about 12 %), 91 087 accepted, 351 581 not decodable, 0 panics, 0 hangs. Random combinations of the same edits: 501 894 cases in 300 s, 0 panics. Accepted states are run for two frames and re-saved; the re-saved state is loaded again (idempotence).
- Byte-level mutation (flips, inserts, truncation, resealed): 55 263 cases in 150 s, 23 539 accepted, 0 panics, 0 hangs. This fuzzer cannot reach large varint values and did not find a deliberately removed validator, so it is only a smoke test.
- Checking the fuzzer: the sweep was run on copies with one validator removed. It reported a panic (add with overflow) for the CGB DMA destination, the PPU line number and the mixer accumulator range, an index out of bounds for the VRAM bank, and a hang for the APU catch-up distance. It did not report the RTC T-cycle remainder (the loop that consumes it runs at most about a thousand times, a cost in time and not a panic; the validator only keeps the state meaningful). A first version of the sweep missed the CGB DMA destination because no seed had a transfer in progress; the seed variants were added after that.
- Largest re-saved state seen: 83 131 bytes, far below `MAX_STATE_BYTES` (a ROM with 32 KiB cartridge RAM).

## M12 (save state slots, PR 2 of 3)

On `feature/save-state-slots` (2026-12-18, from master `9d043dc`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo clippy -p gb-core --all-targets -- -D warnings` with no features, `cgb`, `save-state` and `cgb,save-state` are clean; `cargo test --workspace --no-fail-fast` and `cargo test -p gb-core` with the four feature sets pass; `gb-core` builds for the three cross targets with no features, `cgb` and `cgb,save-state`. The web job's commands pass: `pnpm install --frozen-lockfile`, `pnpm build:wasm`, `pnpm build` (type checks and Vite build) and `pnpm format:check`. The desktop slot test passed six runs in a row (it takes about 0.1 s).

| Check | Result |
| --- | --- |
| `gb-host` tests | 10 pass (6 new: slot round trip with the clock, damaged and foreign files, backup rule, age text) |
| `gb-desktop` tests | 17 pass (2 new: the slot test through `EmulatorHandle` and `backups_rotate_to_three_newest_first_and_skip_a_repeat`) |
| `gb-web` tests | 5 pass (1 new: `state_slot_round_trip_through_the_exported_api`) |
| Menus, F2 and F4, notice in the menu bar, page controls, audio drain, picture after a load while paused, debugger after a load | not run: no window or browser was opened in this change |

Final results of the branch (2026-12-21):

| Check | Result |
| --- | --- |
| verify script | 20/20 OK: fmt, clippy for the workspace and gb-core in 4 feature sets, workspace tests, gb-core tests in 4 feature sets, cross builds thumbv6m, thumbv8m.main and wasm32 in 3 configs |
| web job | passes |
| aislop | 100 |
| dupehound | no new clusters in the tree; `check --diff` reports two moved bodies, not copies: `save_path` to `sibling_path`, `battery_snapshot` to `export_save` |
| Headless Chromium, slots | F2, F4, F2 then F4 at once, an empty slot, a load while paused, a reload |
| Headless Chromium, restore | a swap with [3,2,1] and current 9 gives [9,2,1], then restoring 3 gives [3,9,2]; a double click and two buttons at once keep the first status; restoring the current save is refused; three F4 on a damaged state leave the backups unchanged |
| Desktop window on Xvfb | Shift+F2/F4 ignored, a held F4 loads once, a paused load shows the picture and stays paused, the notice sits in the menu bar |
| Desktop backups | a damaged state three times leaves [3,2,1]; a gap at rank 2 fills without dropping rank 3 |
| Reviews | Opus PASS in rounds 4 and 5 (Codex was out of its spend limit) |

## M12 (link cable, PR 3 of 3)

On `feature/link-cable` (2026-12-21, from master `1de92fc`): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p gb-core --all-targets -- -D warnings` with no features, `cgb`, `save-state` and `cgb,save-state`, `cargo test --workspace`, `cargo test -p gb-core` in the same four feature sets, and the cross builds of `gb-core` for thumbv6m-none-eabi, thumbv8m.main-none-eabihf and wasm32-unknown-unknown (three feature sets each) all exit 0; the web job (`pnpm install --frozen-lockfile`, `build:wasm`, `build`, `format:check`) exits 0.

| Check | Result |
| --- | --- |
| `gb-core` link tests | 6 pass with `save-state` (5 without it), plus two unit tests in `serial.rs` and one state test of the previous format; the existing blargg (41) and mooneye (7) runs, which read text through `take_serial_output`, pass unchanged |
| `gb-desktop` tests | 26 pass and 1 ignored (9 new in `link/`: `tests.rs` has 6, the whole file takes about 1 s because one test waits for the 1 s timeout; `sessions.rs` has 3: two real sessions exchanging every byte, the far-behind recovery and the paused session, together about 1.2 s; the ignored one is the throughput measurement) |
| `link/sessions.rs` repeated | 20 of 20 alone, 24 of 24 with 8 copies in parallel on 8 cores (16 session threads); with 16 copies in parallel about half fail, from consoles more than two frames behind (counted, answered 0xFF) |
| `gb-host` and `gb-web` tests | 10 and 5 pass, unchanged |
| Save state | `FORMAT_VERSION` stays 1; a state written by master's serializer (`1de92fc`) in the middle of a transfer is byte-identical to the one this branch writes and loads; a state saved with a waiting master loads and the transfer ends with 0xFF |
| Throughput (`link/throughput.rs`, ignored; two real session loops over loopback, back-to-back transfers) | before: 65 and 66 per second; first version: master about 1000, slave received 300 to 530 (the rest answered 0xFF); with time synchronisation: master 988 to 1002 and slave 1000 to 1006 per second (hardware 1024) |
| Menu, dialogs, two real windows, a real game over the link, pause of one window, closing a window while linked | not run: no window was opened in this change |
