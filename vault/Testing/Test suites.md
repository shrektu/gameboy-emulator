---
tags: [testing, suites]
updated: 2026-12-21
---

# Test suites

Part of [[Home]]. Results are in [[Test results]]. Policy: tests drive `GameBoy` through its public API with
test ROMs; the CPU alone is checked with the SingleStepTests vectors; a module gets its tests after it works as
a whole (`docs/ARCHITECTURE.md`).

## Sources and pins

| Suite | Source | Pin | Where it lands |
| --- | --- | --- | --- |
| Test ROM collection | https://github.com/c-sp/game-boy-test-roms (release `v7.0`, 2024-02-25) | zip SHA-256 `b9a9d7a1075aa35a3d07c07c34974048672d8520dca9e07a50178f5860c3832c`, checked by the script | `test-roms/game-boy-test-roms/` |
| SM83 CPU vectors | https://github.com/SingleStepTests/sm83 | commit `f9c30210245dd691661db39f5ace022c465ecc2f` | `test-roms/sm83/` (vectors in `v1/`) |

Both are downloaded by `scripts/fetch-test-roms.sh` and never committed ([[ADR-0006 Test ROMs downloaded never committed]]).
Each part is downloaded, verified (the ROM zip's SHA-256) and unpacked in a temp directory under `test-roms/`
first; only then is the old directory removed and the new one moved into place. Each part carries a `.pin`
file; a changed pin makes the next run refetch that part. An interruption between the `rm` and the `mv` removes
the `.pin` with the directory, so the next run refetches. A fixture file deleted by hand while `.pin` stays is
not repaired: the tests fail loudly (the exact 498-file assertion, or blargg naming the missing path and the
script); the fix is to delete `test-roms/` and rerun the script.
Directories seen in the collection on 2026-12-14: `blargg`, `mooneye-test-suite`, `mooneye-test-suite-wilbertpol`,
`dmg-acid2`, `cgb-acid2`, `cgb-acid-hell`, `age-test-roms`, `bully`, `gambatte`, `gbmicrotest`,
`little-things-gb`, `mbc3-tester`, `mealybug-tearoom-tests`, `rtc3test`, `same-suite`, `scribbltests`,
`strikethrough`, `turtle-tests`.

## SingleStepTests sm83 (CPU)

- One JSON file per opcode in `v1/`, 1000 cases each: file names `00.json` to `ff.json` for unprefixed opcodes and
  `cb 00.json` to `cb ff.json` for the CB prefix. 500 files exist locally (244 plain, 256 CB).
- Each case has an initial state (registers, IME, RAM bytes), a final state, and the list of M-cycles; each cycle
  is recorded as read `r-m`, write `-wm` or internal `---`.
- Judged by: registers, IME, RAM and the exact cycle sequence all equal (`cpu/tests.rs`, test
  `sm83_single_step_tests`). Runs in the normal `cargo test` (a unit test inside the crate, see [[cpu module]]).
- Skipped: `10.json` (STOP) and `76.json` (HALT), because the vectors model those two with two extra internal
  cycles that do not match hardware.
- The test asserts exactly 498 files and 498,000 cases ran, so a missing or truncated vector set fails.
- Not covered by the vectors: interrupt dispatch and HALT wake-up, because the test bus reports no pending
  interrupts.

## blargg

- 17 ROMs in `tests/blargg.rs`, one test function each: `blargg/cpu_instrs/` (eleven individual ROMs
  `01-special` to `11-op a,(hl)` and the combined `cpu_instrs.gb`), `blargg/instr_timing/instr_timing.gb`, and
  `blargg/mem_timing/` (three individual ROMs `01-read_timing`, `02-write_timing`, `03-modify_timing` and the
  combined `mem_timing.gb`).
- Judged by the serial output: the harness (`common::run_serial`) runs `GameBoy::step` and collects bytes from
  `take_serial_output()`; the test passes when the text contains "Passed" and stops early when it contains
  "Failed". The limit is 60 seconds of emulated time (`60 * 4,194,304` T-cycles).
- M1 had `tests/blargg_cpu_instrs.rs` with the 12 `cpu_instrs` tests; M2 replaced it with `tests/blargg.rs`.

## mooneye (acceptance)

- `tests/mooneye.rs` runs ROMs from `mooneye-test-suite/acceptance/` in seven tests (since M7 with a base directory per suite) and collects failures into
  one assertion naming the failed ROMs:
  - `timer`: the 13 ROMs `timer/div_write`, `rapid_toggle`, `tim00`, `tim00_div_trigger`, `tim01`,
    `tim01_div_trigger`, `tim10`, `tim10_div_trigger`, `tim11`, `tim11_div_trigger`, `tima_reload`,
    `tima_write_reloading`, `tma_write_reloading`.
  - `interrupts_and_instruction_timing`: 32 ROMs (30 until M2; M3 added `di_timing-GS` and `halt_ime1_timing2-GS`) (`ei_sequence`, `ei_timing`, `halt_ime0_ei`,
    `halt_ime0_nointr_timing`, `halt_ime1_timing`, `if_ie_registers`, `intr_timing`, `rapid_di_ei`,
    `reti_intr_timing`, `reti_timing`, `div_timing`, `pop_timing`, `push_timing`, `ret_timing`,
    `ret_cc_timing`, `rst_timing`, `add_sp_e_timing`, `ld_hl_sp_e_timing`, `call_timing`, `call_timing2`,
    `call_cc_timing`, `call_cc_timing2`, `jp_timing`, `jp_cc_timing`, `boot_regs-dmgABC`, `instr/daa`,
    `bits/mem_oam`, `bits/reg_f`, `bits/unused_hwio-GS`, `di_timing-GS`, `halt_ime1_timing2-GS`,
    `interrupts/ie_push`).
  - `ppu` (new in M3): 9 ROMs `ppu/hblank_ly_scx_timing-GS`, `ppu/intr_1_2_timing-GS`, `ppu/intr_2_0_timing`,
    `ppu/intr_2_mode0_timing`, `ppu/intr_2_mode3_timing`, `ppu/intr_2_oam_ok_timing`, `ppu/stat_irq_blocking`,
    `ppu/stat_lyc_onoff`, `ppu/vblank_stat_intr-GS`. Not included because they still fail and are not required:
    `ppu/intr_2_mode0_timing_sprites`, `ppu/lcdon_timing-GS`, `ppu/lcdon_write_timing-GS`.
  - `oam_dma`: `oam_dma/basic`, `oam_dma/reg_read`, `oam_dma_restart`, `oam_dma_start`, `oam_dma_timing` and, since M7, `oam_dma/sources-GS` (it needs MBC5).
- Judged by the serial port, not by a register signature: the ROM passes when the last six serial bytes are
  3, 5, 8, 13, 21, 34 and fails when they are 0x42 six times. The limit is 120 s of emulated time per ROM.
  (`docs/ARCHITECTURE.md` now states the same: the Fibonacci signature sent over the serial port.)

## Mapper suites (M7)

Test ROM sources: the mooneye test suite's `emulator-only` directory, `mbc3-tester` and `rtc3test`, all from the
pinned test ROM collection (see "Sources and pins" above). Judged as before: mooneye by the serial signature, the
screenshot ROMs by frame comparison.

- `tests/mooneye.rs`, base `mooneye-test-suite/emulator-only/...`:
  - `mbc1` (12 ROMs): `bits_bank1`, `bits_bank2`, `bits_mode`, `bits_ramg`, `ram_64kb`, `ram_256kb`, `rom_512kb`,
    `rom_1Mb`, `rom_2Mb`, `rom_4Mb`, `rom_8Mb`, `rom_16Mb` ([[MBC1]]).
  - `mbc2` (7 ROMs): `bits_ramg`, `bits_romb`, `bits_unused`, `ram`, `rom_512kb`, `rom_1Mb`, `rom_2Mb` ([[MBC2]]).
  - `mbc5` (8 ROMs): `rom_512kb`, `rom_1Mb`, `rom_2Mb`, `rom_4Mb`, `rom_8Mb`, `rom_16Mb`, `rom_32Mb`, `rom_64Mb`
    ([[MBC5]]).
- `tests/screenshots.rs::mbc3_tester`: `mbc3-tester/mbc3-tester.gb` against `mbc3-tester-dmg.png` ([[MBC3]]).
- `tests/rtc.rs` (new): `rtc3test_basic`, `rtc3test_range` and `rtc3test_sub_second_writes` run `rtc3test/rtc3test.gb`.
  The harness (`run_rtc3test`) skips 30 frames to the menu, presses Down the needed number of times (0, 1 and 2),
  presses A, then runs frames for up to 15, 10 and 28 emulated seconds until the screen equals `rtc3test-basic-tests-dmg.png`,
  `rtc3test-range-tests-dmg.png` and `rtc3test-sub-second-writes-dmg.png` ([[RTC]]).
  `advance_rtc_public_api` builds a 32 KiB MBC3 + timer ROM in memory, sets a clock, calls `advance_rtc` for a day,
  an hour, a minute and a second, then for 411 days (the day counter wraps to 0 with the carry flag set) and checks
  that a halted clock does not advance.
- `tests/common/mod.rs` gained `write_header_checksum` for ROMs built in tests; `tests/audio.rs` and
  `tests/joypad.rs` now use it instead of private copies.
- `apps/gb-desktop`: the emulator RTC round-trip test ([[gb-desktop emulator module]]). The footer test of M7 moved to
  `gb-host` in M8 (see below).

## blargg dmg_sound (M6)

Twelve ROMs `blargg/dmg_sound/rom_singles/01-registers` to `12-wave write while on` (registers, len ctr, trigger,
sweep, sweep details, overflow on trigger, len sweep period sync, len ctr during power, wave read while on, wave
trigger while on, regs after power, wave write while on), one test function each in `tests/blargg.rs`
(`run_blargg_ram_rom`, which calls `assert_blargg_ram_passes(path, model)` with `Model::Dmg`). They do not print over the serial port reliably, so the harness reads the result from
cartridge RAM: the signature bytes DE B0 61 at 0xA001-0xA003, the status at 0xA000 (0x80 while running, 0x00 =
passed) and the text from 0xA004 up to a zero byte. A test passes when the signature is present, the status was seen as 0x80 and has since become 0; the failure message includes the text. (Until M11 PR 3 the runner stopped at the first moment the signature was present with status 0, which happens for about 50 T-cycles at start-up before the ROM writes 0x80, so the dmg_sound tests passed without running; the check now waits for the running status first, and all twelve still pass.) The limit is the same 60 s of emulated time.


## blargg cgb_sound (M11, PR 3)

Twelve ROMs `blargg/cgb_sound/rom_singles/01-registers` to `12-wave` (the last is the CGB version of wave write while on), one test each in `tests/blargg.rs` (`cgb_sound_01_registers` to `cgb_sound_12_wave`, only with `--features cgb`), run on `Model::Cgb` through the same cartridge-RAM runner (`run_cgb_blargg_ram_rom(path)`, feature-gated, which calls `assert_blargg_ram_passes(path, Model::Cgb)`). Also in `tests/cgb.rs`: `pcm_registers_expose_the_channel_outputs_on_cgb_only` (a program fills wave RAM with 0xFF, starts channel 3 at full level and reads FF76 and FF77: 0x00 and 0x0F on `Model::Cgb`, 0xFF and 0xFF on `Model::Dmg`).

## Audio tests (M6)

`tests/audio.rs` builds tiny ROMs in memory and runs them through `run_frame` with a recording `AudioSink` at
48,000 Hz: with the APU powered off (NR52 = 0) the delivered samples are exactly zero; one frame delivers about
803 samples (803 within a tolerance of 1); a ROM that powers the APU on with NR51 = 0xFF, NR50 = 0x00 and NR12 = 0xF0 (DAC on, channel not triggered) must
produce audio that decays to 0 by the last of 300 frames ([[audio module]], [[apu module]]).

## Screenshot tests (M3)

`tests/screenshots.rs` runs `GameBoy::run_frame` into a `FrameSink` (in `tests/common/mod.rs`, collects the 160 x
144 frame as DMG shade indices) and compares the frame with a reference PNG (`png` 0.18.1 dev-dependency; the
reference's grey values are mapped to the nearest shade index). A test passes as soon as any frame within 20
emulated seconds equals the reference and otherwise fails naming the differing pixel count:

- `dmg_acid2`: `dmg-acid2/dmg-acid2.gb` against `dmg-acid2-dmg.png`; matches at frame 8.
- `blargg_halt_bug`: `blargg/halt_bug.gb` against `halt_bug-dmg-cgb.png`; matches at frame 104.
- `blargg_mem_timing_2`: `blargg/mem_timing-2/mem_timing.gb` against `mem_timing-dmg-cgb.png`; matches at
  frame 164.
- `skip_frame_keeps_state`: 60 `skip_frame` calls on dmg-acid2 followed by one `run_frame` still equals the
  reference.

The comparison was checked to be strict: mismatched ROM and reference pairs differ by thousands of pixels.

## gb-desktop unit tests (M5)

Two unit tests live inside the `gb-desktop` crate and run with `cargo test --workspace` (they need no test ROMs):

- `battery::tests::store_then_load_roundtrip_and_wrong_size_returns_zeros`: `save_path` gives `game.sav.sav` and
  `game.SAV.sav` for ROMs named `game.sav` and `game.SAV`; `store` then `load` round-trips; loading with a
  different expected size returns zeros and moves the old file to `game.sav.bak` ([[gb-desktop battery module]]).
- `emulator::tests::emulator_thread_writes_battery_save_on_stop`: a generated 32 KiB MBC1 + RAM + battery ROM
  stores 0x42 and 0xBE at 0xA000 and 0xA001; the thread is started without a UI context, stopped after the
  first frame, and the `.sav` must be 8 KiB with those bytes ([[gb-desktop emulator module]]).

Not covered automatically: the window, menus, drag-and-drop, keyboard and gamepad input, and pacing. Only a manual
check exists: on 2026-12-15 Sebastian ran the app on dmg-acid2 and the picture was correct ([[Test results]]).

## gb-host and gb-web unit tests (M8)

Native tests that run with `cargo test --workspace`. They need no test ROM files and pass the time in as numbers, so they
do not wait for real time.

- `gb-host` ([[gb-host overview]]): `autosave_and_pause_clock_behaviour`, `encode_then_decode_rtc_roundtrip` and
  `parse_44_byte_rtc_footer`.
- `gb-web` ([[gb-web emulator module]]): `wall_clock_pacing_renders_about_60_fps_and_caps_catchup`,
  `audio_governor_skips_when_full_and_refills_when_empty` and `mbc3_flush_save_roundtrip_advances_rtc`.

The page has no automated tests. CI only type-checks and builds it ([[Development]]). The headless browser script used for
the checks in [[Test results]] is local and not in the repository.

## Debugger tests (M9, PR 2)

All native, no test ROM files, run with `cargo test --workspace` ([[gb-desktop debugger overview]]):

- `disassembly.rs` ([[gb-desktop debugger disassembly module]]): `length_matches_cpu_for_every_straight_line_opcode`
  compares the wrapper's length with the PC movement of a real machine for every legal opcode that does not change control
  flow and all 256 CB opcodes; `renders_known_instructions` checks literals.
- `session_tests.rs`, through `EmulatorHandle` and a tiny ROM written to a temporary file, waiting for conditions with a
  deadline: `breakpoint_step_and_step_over_follow_the_call_stack` (a loop calling a subroutine: a breakpoint pauses at the
  literal PC, Step enters the subroutine, resume hits the breakpoint again, StepOver ends on the next instruction at the
  same SP, after Detach the game runs past it) and `breakpoint_after_halt_stops_once` (a breakpoint after HALT stops once,
  StepOver on the halted CPU stays at the same PC, and resume does not stop again).
- `gb-host` (`frame.rs`): `pieces_match_whole_frames_with_and_without_lines` renders frames in several `render_until`
  pieces and compares the pixels with `render_frame`, for a frame with lines and a frame without any.

The window itself is checked only by hand ([[Test results]]).

## Graphics viewer tests (M9, PR 3)

`apps/gb-desktop/src/debugger/graphics/tests.rs`, three native tests through the public functions of the decoding
([[gb-desktop debugger graphics module]]), each with a small ROM built in memory that writes VRAM, OAM and registers and
then leaves them constant:

- `background_and_window_match_the_rendered_frame`: three scenes (both tile addressing modes, both map selections, wrapping
  scroll, WX 47, 7 and 3); the decoded background and window, cropped by the scroll and window rules, equal every pixel
  the emulator renders.
- `sprites_match_the_rendered_frame`: four entries with each flip combination and OBP1, in 8 x 8 and 8 x 16, on an empty
  background; every rendered pixel equals the decoded sprites placed on white.
- `arbitrary_memory_never_panics`: memory filled with 0x00, 0xFF and a changing pattern, an empty slice and a short slice
  give images of the right sizes.

Added in M11, PR 4, on `Model::Cgb`:

- `color_background_and_window_match_the_rendered_frame`: two scenes with tile attributes (palette, bank, flips, priority)
  in VRAM bank 1, different tiles in both banks and both palette RAMs written through FF68 to FF6B; the decoded pictures
  equal every rendered pixel.
- `color_sprites_match_the_rendered_frame`: four objects with OAM palette, tile bank and flips, in 8 x 8 and 8 x 16.
- `cgb_acid2_tiles_show_bank_one_and_the_stable_rows_agree`: the tiles picture is 256 x 192, bank 1 holds tiles that differ
  from bank 0, and rows 7 to 39 of the `cgb-acid2` frame equal the viewer's background and window (the other rows are
  drawn with registers changed in the middle of the frame).

Added in the DMG compatibility mode change, on a monochrome ROM run on `Model::Cgb`:

- `compatibility_mode_pictures_match_the_rendered_frame`: the background and window scene and the sprite scene of the monochrome tests, run on the Color model; the snapshot says compatibility mode and not Color, the frame is not grey, and the decoded pictures (BGP and OBP0/OBP1 through the compatibility palettes, one bank, no attributes) equal every rendered pixel.

## Debug API tests (M9)

`crates/gb-core/tests/debug_api.rs`, four tests of the debug API through the public `GameBoy` entry points
([[machine module]]):

- `stopping_does_not_change_emulation`: two machines run dmg-acid2 from power-on for 120 frames, one with `run_frame`,
  the other with `run_until` stopping every 1,000 instructions. Pixels, audio samples and `cpu_state` must be equal,
  and the picture must equal the reference. It fails without the `frame_cycles` fix: the audio sample counts differ
  (96,835 against 102,461).
- `peek_has_no_side_effects_and_sees_through_blocking`: peeking at the whole address space after every frame changes
  nothing (pixels, audio, `cpu_state`). On a tiny generated ROM that stores bytes in WRAM, VRAM and HRAM, `peek` reads
  them back; then `run_until` stops at every instruction until `peek(0xFF41)` shows mode 3 (the search is bounded) and
  `peek` of VRAM must still return the stored byte. It fails if `peek` uses the blocked VRAM read.
- `run_until_stops_at_expected_pc`: on the tiny ROM the callback stops at PC 0x010A and `cpu_state().pc` agrees.
- `video_debug_api_on_dmg_reads_bank_zero_and_empty_palette_ram` (M11, PR 4; also with the `cgb` feature off): `vram_byte`
  reads the same byte from bank 1 as from bank 0 on the Dmg model, 0xFF beyond the bank, and both palette RAMs are zero.
  Its Color counterpart, `video_debug_api_reads_both_vram_banks_and_the_palette_ram`, is in `tests/cgb.rs`: the two banks
  keep their own bytes while VBK selects bank 1, and the palette RAMs hold what the BCPD and OCPD writes stored.

## Joypad tests

`tests/joypad.rs` builds tiny 32 KiB ROMs in memory (valid header checksum, a JOYPAD handler at 0x0060, a
serial send subroutine at 0x0200) and checks through the serial output, with a limit of 1/100 s of emulated
time:

- `p1_selects_dpad_and_buttons`: with LEFT and A pressed, P1 reads 0xED with directions selected and 0xDE with
  buttons selected.
- `pressing_button_requests_joypad_interrupt`: pressing START with the button group selected runs the handler
  (it sends 0x60).
- `pressing_button_with_no_group_selected_requests_no_interrupt`: the same press with no group selected sends
  nothing. Mutation-checked: making every key press raise the interrupt makes this test fail.

## Shared helpers

`tests/common/mod.rs`: `load_rom(relative)` (reads from `test-roms/game-boy-test-roms/` and names the fetch
script when a file is missing), `game_boy(rom)` (parses the header, allocates the RAM, builds `GameBoy`),
`run_serial(gb, max_t_cycles, done)` (steps until `done` accepts the collected bytes or time runs out) and
`T_CYCLES_PER_SECOND`; since M3 also `FrameSink` (a `VideoSink` that stores shade indices) and
`load_reference_png(relative)`.

## Planned suites ([[Roadmap]])

| Milestone | Suite | Judged by |
| --- | --- | --- |
| M11 | `cgb-acid2` | frame compared with the reference image (the M3 screenshot harness can be reused) |

The image comparison is exact on DMG shade indices. The three failing ppu ROMs (`intr_2_mode0_timing_sprites`,
`lcdon_timing-GS`, `lcdon_write_timing-GS`) have no milestone; they are not required. Open question: how CGB
colours will be compared at M11.

## How to run

```sh
scripts/fetch-test-roms.sh
cargo test --workspace
cargo test -p gb-core --test blargg
cargo test -p gb-core --test mooneye
cargo test -p gb-core --test joypad
cargo test -p gb-core --test screenshots
cargo test -p gb-core --test audio
cargo test -p gb-core --test rtc
cargo test -p gb-core --test model
cargo test -p gb-core --features cgb --test cgb
cargo test --workspace --features gb-core/cgb
cargo test -p gb-desktop
cargo test -p gb-host -p gb-web
cargo test -p gb-core sm83_single_step_tests
```

The dev profile uses `opt-level = 1` (`Cargo.toml`). A release run (`cargo test --release`) is what the speed
number in [[Test results]] used (a release build; the exact command is not recorded).

## Console model tests (M11, PR 1)

All through `GameBoy`. The DMG suites (blargg, mooneye, screenshots, audio, joypad, rtc) now build their machine through `common::game_boy`, which forces `Model::Dmg`, because ROMs such as blargg `cpu_instrs` carry the CGB flag; their expectations are unchanged and they pass with and without the feature. `common::assert_blargg_passes(path, model)` is shared by `tests/blargg.rs` and `tests/cgb.rs`.

- `tests/model.rs` (with and without the feature; the last test only with it): the header exposes the CGB flag for 0x80 and 0xC0; a monochrome ROM selects Dmg; a forced Dmg overrides the flag; a CGB-flagged ROM selects Cgb with the feature and Dmg without it.
- `tests/cgb.rs` (only with `--features cgb`, nine tests): blargg `cpu_instrs`, `instr_timing` and `mem_timing` pass on `Model::Cgb`; the post-boot registers (the ROM has header checksum 0, so it also checks that the zero-checksum rule is off); a hand-written ROM checks that WRAM banks (including echo RAM, bank 0 selecting 1) and VRAM banks keep separate contents and that SVBK, VBK, FF75, FF4C and an HDMA register read back with the right masks; after a speed switch twice as much CPU work fits in a frame while the reported frame length stays within 32 of 70,224, DIV runs twice as fast, and switching back restores both; with an armed STOP during visible drawing all 144 lines arrive in the frame and `run_until` calls `stop` once for that STOP; a held selected button leaves KEY1 armed and the speed unchanged; the AGE `spsw-div-cgbBCE` ROM passes (see the known-gaps fix below).
- M11 PR 2 added to `tests/cgb.rs`: `cgb_acid2_matches_the_reference_picture` (the milestone exit test: `common::ColorFrameSink` collects `to_rgba8888` pixels and `common::load_reference_rgba` decodes the reference picture; the run stops at the first matching frame, at most 600 frames), `same_suite_dma_passes` (`gbc_dma_cont`, `gdma_addr_mask`, `hdma_lcd_off`, `hdma_mode0`), `same_suite_palette_index_blocking_passes` (`ppu/blocking_bgpi_increase`) and `mealybug_hdma_during_halt_passes`, all with the Fibonacci check of `age_rom_passes`. Tried and failing: mealybug `dma/hdma_timing-C` ([[Test results]]).

- Known-gaps fix after M11 PR 4, in `tests/cgb.rs`: `age_speed_switch_roms_pass` (replaces `age_speed_switch_div_passes`; the four ROMs above) `hblank_dma_copies_inside_hblank_around_a_speed_switch` (an armed HBlank block is copied inside HBlank for 25 positions of STOP around the first HBlank, and FF55 ends finished) and `mooneye_cgb_boot_state_passes` (`boot_div-cgbABCDE`, `boot_regs-cgb`, both monochrome-header ROMs run on a forced `Model::Cgb`). `speed_switch_during_drawing_keeps_every_line_and_stops_once` runs two frames because the speed-switch pause now lasts most of a frame. In `apps/gb-desktop/src/debugger/session_tests.rs`, `breakpoint_after_halt_stops_once` uses a ROM that polls the joypad and halts after the test presses A once the debugger is attached, so the halted CPU can no longer be the debugger's starting state.

### AGE speed-switch ROMs tried

Run on `Model::Cgb` with the pass condition B, C, D, E, H, L = 3, 5, 8, 13, 21, 34 at `ld b,b` (10 s limit). Pass: `spsw-div-cgbBCE`, `spsw-tima-cgbBC`, `spsw-stop-prefetch-cgbBCE`, `spsw-ch2-lc-delay-cgbBCE` (`age_speed_switch_roms_pass`). Fail: `spsw-tima-cgbE` (the model is CGB C; the code was not bent for a revision-specific ROM) and `spsw-mode0-cgbBCE` ([[CGB speed switch]]). Each ROM keeps its result table in WRAM at 0xC000 (8 bytes per row) next to the expected table in ROM, which is how the first differing byte was found. The two ROMs in `speed-switch/caution` were not run.

## DMG compatibility mode tests (follow-up to M11)

In `tests/cgb.rs` (feature `cgb`), on `Model::Cgb`, with monochrome ROMs:

- `dmg_acid2_in_compatibility_mode_matches_the_reference_picture`: `dmg-acid2/dmg-acid2.gb` against `dmg-acid2-cgb.png`, pixel for pixel, the first matching frame within 600. The ROM's howto says the picture uses, for compatibility mode, background `#000000 #0063C6 #7BFF31 #FFFFFF` and objects `#000000 #943939 #FF8484 #FFFFFF` (darkest to lightest), converted from the 5-bit palette values by `(c << 3) | (c >> 2)`. That is exactly `to_rgba8888` of the RGB555 palettes (green 15, 31, 6 gives 0x7B, 0xFF, 0x31; blue 0, 12, 24 gives 0x00, 0x63, 0xC6; object 31, 16, 16 gives 0xFF, 0x84, 0x84; 18, 7, 7 gives 0x94, 0x39, 0x39), so no extra colour step is needed.
- `mooneye_compatibility_mode_roms_pass`: `misc/boot_hwio-C` and `misc/bits/unused_hwio-C`. `boot_hwio-C` fixed the power-up values (SC 0x7E, KEY1, RP, SVBK, FF74, OPRI and HDMA read 0xFF, VBK 0xFE, BCPS 0xC8, OCPS 0xD0, BCPD and OCPD 0xFF, FF72 and FF73 0, FF75 0x8F, FF76 and FF77 0); `unused_hwio-C` needed BCPD and OCPD to read 0xFF whatever is written. `misc/ppu/vblank_stat_intr-C` was tried and still fails.
- `tests/model.rs`: `only_a_monochrome_rom_on_the_color_model_runs_in_compatibility_mode`.
- Host tests: `colorize_option_runs_a_monochrome_rom_in_compatibility_mode` in `apps/gb-desktop/src/emulator.rs` and in `apps/gb-web/src/lib.rs` (the option selects `Model::Cgb`; without it the machine is the Dmg model).
- Existing tests that now run in the compatibility mode: mooneye `rapid_toggle`, `boot_div-cgbABCDE` and `boot_regs-cgb` (monochrome ROMs forced on `Model::Cgb`); all three still pass. Every other test that forces `Model::Cgb` uses a ROM with the CGB flag (the real ROMs have 0x80 or 0xC0; the hand-written ROMs of `tests/cgb.rs` set 0xC0). The synthetic ROM of the debugger's Color tests got the CGB flag through `build_rom_with_cgb_flag`.

### AGE `ncm` ROMs tried (model CGB C)

Pass condition as above (BC, DE, HL = 3, 5, 8, 13, 21, 34 at `ld b,b`). None of the `BC` variants passes and none is in a test; the PPU timing is not bent for them. Each ROM is run through the whole 10 s budget; the final registers are BC 0x006B and DE 0x1419 (0x1406 for `stat-mode-window`), HL 0x9810:

- `oam/oam-read-ncmBC`: fails; reads of OAM around the mode changes.
- `oam/oam-write-ncmBCE`: fails; writes to OAM around the mode changes.
- `vram/vram-read-ncmBCE`: fails; reads of VRAM around the mode changes.
- `ly/ly-ncmBC`: fails; the LY values around the line end.
- `stat-mode/stat-mode-ncmBC`: fails; the STAT mode bits over a line.
- `stat-mode-window/stat-mode-window-ncmBCE`: fails; the STAT mode with the window on.
- `stat-interrupt/stat-int-ncmBCE`: fails; the STAT interrupt dots.
- The `E` ROMs (`oam-read-ncmE`, `stat-mode-ncmE`) fail and `ly-ncmE` passes; the model is C, so none of them counts.
- Cause: not analysed per ROM. The compatibility mode uses the same PPU timing as the Color mode and the timing is not changed for these ROMs.

## Save state tests (M12, PR 1; merged as PR #18)

In `crates/gb-core/tests/save_state.rs` (feature `save-state`; the Color and compatibility cases also need `cgb`), through `GameBoy::save_state` and `GameBoy::load_state` only. A continuation test saves a machine, loads the state into a fresh machine of the same ROM, runs both for the same frames and compares a hash of every frame's video and audio, the re-saved bytes, the cartridge RAM and the clock. The save points are a frame boundary, four `run_until` stops inside a frame and three bare `step` points (for those the audio is compared from the second frame on: pending samples are dropped by design, see [[ADR-0014 Save state format and loading rules]]).

- `dmg_game_with_sound_continues_after_a_load`: blargg `dmg_sound`.
- `dmg_graphics_continue_after_a_load`: `dmg-acid2`.
- `a_long_run_of_bare_steps_still_saves_a_loadable_state`: a ROM that writes DIV in a tight loop, 60 000 bare steps, save, load, continue (the APU must not lag the bus clock).
- `mbc3_ram_and_clock_continue_after_a_load`: `rtc3test` (MBC3 with the clock).
- `color_game_continues_after_a_load`: `cgb-acid2` on `Model::Cgb`.
- `compatibility_mode_continues_after_a_load`: `dmg-acid2` on `Model::Cgb`.
- `speed_switch_hdma_sound_and_clock_continue_after_a_load`: a 112-byte synthetic ROM built in the test (MBC3 with RAM and clock, sound on, a speed switch, HBlank CGB DMA) so that every Color-only part of the state is non-trivial.
- `a_state_of_another_game_is_rejected`, `a_state_that_does_not_fit_the_machine_or_the_format_is_rejected` (patched header fields with a re-sealed checksum: `OtherModel`, `OtherBuild`, `OtherGame`, `WrongRamSize`, `UnsupportedVersion`, `NotASaveState`, truncated and header-only states as `Damaged`; the machine is unchanged afterwards), `a_buffer_that_is_too_small_is_reported_and_left_alone`.
- `damaged_and_hostile_states_never_panic_and_never_change_the_machine_on_error`: flips at a stride of 131 positions and 300 random flips; with the old checksum every state must be rejected, with a re-sealed checksum it must be rejected or load and run three frames; after an error the machine equals its state before the call.
- Outside the repository (not in CI): a field-level fuzzer replaces every leaf of the decoded state with extreme values and a byte-level fuzzer flips bytes; results in [[Test results]].

## Save state slot tests (M12, PR 2)

- `gb-host`: `slot_file_round_trip_advances_the_clock_by_the_elapsed_time` (an MBC3 machine with a clock is captured, loaded into a second machine 3605 s later, and its clock is exactly 3605 s on; with a clock that went backwards the clock is unchanged), `damaged_and_foreign_files_are_refused_with_a_reason` (a three-byte file is not a slot file, a truncated state and a flipped byte are `Damaged`, a state of another game is refused), `backup_follows_the_first_load_then_waits_for_a_minute_of_play` (first load, a quick second load with changed RAM, a load after a minute of play, a new load resets the count), `a_save_with_a_clock_footer_still_matches_its_ram`, `preview_is_a_complete_picture_also_for_a_state_saved_mid_frame` (a state captured 3000 steps into a frame gives an opaque pixel everywhere), `age_is_shown_in_the_largest_whole_unit`.
- `gb-desktop` (`emulator.rs`): `state_slots_restore_the_machine_and_keep_the_battery_backup` through `EmulatorHandle` with a ROM built in memory that writes 0x42, then waits for the A button before it writes 0xBE: save to slot 1, progress to 0xBE, a garbage slot file is refused and makes no `.sav.before-load`, the load of slot 1 leaves `.sav.before-load` with 0xBE and (after stop) `.sav` with 0x42, a second load keeps the backup. It waits for conditions with a timeout; messages from the thread mark when a command has run.
- `gb-web` (`lib.rs`): `state_slot_round_trip_through_the_exported_api`: save, backup offer, load an hour later with the clock moved on, no second backup offer, refusal of a state of the other colour mode with the core's text, refusal of a three-byte file.
- Round 2: the save-state rejection tests in `gb-core` also call `check_state` and expect the same error; `gb-host` checks that `slot::check` and `apply` agree on a damaged and a foreign state; the desktop slot test refuses a slot with a valid magic and a damaged state without making a backup; the rotation test also fills a free place.
- Not tested automatically: the menus, F2 and F4, the notice in the menu bar, the page controls, the audio drain, the picture after a load while paused, the debugger after a load.

## Link cable tests (M12, PR 3)

- `gb-core` (`tests/link.rs`, plain machines wired by the test itself: bytes taken with `take_link_transfer` are given to the other machine with `receive_link_transfer`, and its reply goes back through `receive_link_answer`; the programs are a few bytes written into a ROM): `master_and_slave_exchange_bytes` (the master ends with the slave's SB and the slave with the master's, no earlier than 4096 T-cycles), `roles_can_be_swapped`, `slave_that_is_not_ready_answers_with_disconnected_byte` (a partner that has not set SC bit 7 gives the master 0xFF, no hang), `detaching_releases_a_waiting_master`, `transfer_without_link_is_unchanged` (no link: the transfer ends with 0xFF, `take_serial_output` returns the byte, nothing goes to the host), and with `save-state` `loading_a_state_with_a_waiting_master_does_not_hang` (the state is saved after the transfer's cycles have run out, so none are left). `serial.rs` has two unit tests (the postcard bytes of a started transfer equal the old layout; a started transfer with no cycles ends after a restore) and `save_state.rs` `state_saved_before_the_link_port_still_loads` loads `tests/data/v1-serial-transfer.state`, written by the serializer of master `1de92fc` in the middle of a transfer. The unchanged serial behaviour without a link is also covered by every blargg and mooneye run, which read their text through `take_serial_output`.
- `gb-desktop` (`link/tests.rs`, real TCP on 127.0.0.1, ephemeral port, handles closed and threads joined at the end of each test): `partners_exchange_a_byte_both_ways_over_tcp` (also `Lost` and the status after the partner closes), `crossed_transfers_swap_bytes`, `two_consoles_exchange_data_through_the_link` (two `GameBoy` machines through `pump` and the whole network stack), `dropped_partner_completes_a_waiting_master_with_ff` and `silent_partner_times_out_a_waiting_master` (at least `LINK_TIMEOUT`, less than three times it), `a_second_transfer_before_an_answer_ends_the_link` (a raw TCP peer floods Transfer frames). `link/sessions.rs` `two_sessions_exchange_every_byte_in_order_without_substitutes`: two real `Session` loops over loopback; a master ROM sends 500 bytes with about 1 ms of emulated delay between them and logs the answers, a slave ROM re-arms SC=0x80 in its serial interrupt handler and logs what it receives; both logs must be exactly as expected (about 1.2 s). `link/throughput.rs` is an ignored measurement, not a CI test.
- `link/sessions.rs`, round 3: `far_behind_slave_recovers_after_one_late_transfer` (a `Pump` over a fake channel pair and a slave `Machine`: one transfer far beyond the bound is counted and delivered, the next twenty catch up with no 0xFF and the log is in order) and `paused_session_does_not_advance_while_link_traffic_arrives` (two real `Session` loops; the slave is paused while the master keeps sending and its debug snapshot, CPU and 64 KB of memory, is identical before and after).
- Not tested automatically: a breakpoint stopping a catch-up, focus of the dialog field, the menu and the dialogs, a real window, two real windows, the pacing sleep that waits on the link channel, a Hello with the wrong version, a connect to a dead address, Close during a connect.
