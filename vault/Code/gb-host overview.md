---
tags: [code, gb-host, host, saves]
updated: 2026-12-18
---

# gb-host overview

Part of [[Home]]. Crate: `crates/gb-host` (package `gb-host`, new in M8). It holds what the desktop and the browser
host would otherwise both implement: the save format, the autosave timing, the pause clock, the RGBA frame sink and the save state slots (M12, PR 2 of 3).
Used by [[gb-desktop overview]] and [[gb-web overview]].

## Rules

- Depends on `gb-core` only ([[gb-core overview]]). It uses `std` (`Vec`, `Duration`), unlike the core.
- It reads no clock and does no I/O. `Instant::now` and `SystemTime::now` do not work on `wasm32-unknown-unknown`, so
  every function that needs the time takes it as a `Duration` or as Unix seconds
  ([[ADR-0012 Browser pacing audio transport and saves]]).
- Code moves here when both hosts need it, not before (`docs/ARCHITECTURE.md`).

## Files

| File | Lines | Content |
| --- | --- | --- |
| `src/save.rs` | 173 | `.sav` encoding and decoding |
| `src/autosave.rs` | 57 | `AutoSave` |
| `src/clock.rs` | 90 | `PauseState`, `restore_rtc` |
| `src/slot.rs` | 219 | `Slot`, the slot file, `capture`, `apply` |
| `src/backup.rs` | 42 | `BackupRule` |
| `src/age.rs` | 39 | `age_text` |
| `src/frame.rs` | 180 | `RgbaVideoSink`, `FRAME_BYTE_LEN` |
| `src/test_rom.rs` | 27 | `build_rom(cart_type, ram_size)`, a small ROM for tests; compiled only for this crate's tests or with the feature `test-rom`, which `gb-web` enables in its dev-dependencies |
| `src/lib.rs` | 77 | module list and the module test |

## save: the save format

- `encode(ram, rtc, timestamp) -> Vec<u8>`: the RAM alone, or the RAM followed by the 48-byte clock footer when the
  cartridge has a clock.
- `decode(bytes, ram_len, has_rtc) -> Result<SaveData, SaveError>`: accepts exactly the RAM length (no clock stored:
  the clock starts at zero), and for a cartridge with a clock also the RAM length plus 44 or plus 48. Any other
  length gives `SaveError { actual_len, expected_len }`; what happens then is up to the host.
- `SaveData { ram, rtc: Option<SavedRtc> }`, `SavedRtc { state: RtcState, timestamp: u64 }`.

The footer is the layout used by BGB and VBA-M ([[ADR-0011 RTC on emulated time and BGB footer saves]]):

| Part | Size |
| --- | --- |
| current registers (seconds, minutes, hours, day low, day high) | 5 x u32 little endian |
| latched registers (same order) | 5 x u32 little endian |
| Unix timestamp of the save | u64 little endian (48-byte form) or u32 (44-byte form, read only) |

Registers are truncated to `u8` and masked by `RtcState::from_registers`. The sub-second counter is not stored and
restarts at 0 ([[RTC]]).

## autosave: when to save

`AutoSave` remembers the last saved RAM and decides; the host does the writing.

- `due(now, ram, rtc)`: at most one check every `SAVE_INTERVAL` (2 s). True when the RAM differs from the last saved
  copy, or when the cartridge has a clock and `RTC_SAVE_INTERVAL` (60 s) has passed since the last save.
- `dirty(ram, rtc, force_rtc)`: the same question without the timer. With `force_rtc` it is always true for a
  cartridge with a clock; both hosts use that on pause and when a game is closed.
- `saved(now, ram, rtc_present)`: records a save.
- `invalidate()`: the last save failed after `saved` was called, so the next check is true whatever the RAM holds. Only
  the browser host needs it, because its write finishes later.

## clock: time that passes outside emulation

- `PauseState::set_paused(paused, now, gb)`: remembers when the pause started and, on resume, adds the paused time to
  the cartridge clock in whole seconds. The remainder below one second is kept for the next pause. Without a clock,
  or with a halted one, nothing is added and the remainder is dropped. A second pause request does not move the start.
- `PauseState::advance_rtc(now, gb)` does the same when the host closes a game during a pause.
- `PauseState::sync_rtc(now, gb)`: while paused, adds the time so far and restarts the pause at `now`; hosts call it before they save a state or an export, so the clock in the file is current.
- `PauseState::restart(now)`: after a state load, the pause (if any) starts again at `now` and the sub-second remainder is dropped, so the time before the load is not added a second time on resume.
- `restore_rtc(gb, saved, now_unix)`: restores the stored clock and adds the time since its timestamp. A timestamp in
  the future adds nothing.

The caller chooses the time source for `now`: the desktop passes time from an `Instant`, the browser passes Unix time.

## frame: the RGBA frame

`RgbaVideoSink::render_until(gb, audio, stop) -> RunOutcome` runs `GameBoy::run_until`: it collects the lines as RGBA8888
(`FRAME_BYTE_LEN` is 160 x 144 x 4 bytes) and returns the core's `RunOutcome` (cycles, whether the frame finished,
whether the callback stopped it). `render_frame(gb, audio) -> u32` is the same call with a callback that never stops
and returns the T-cycles. The question "was any line delivered" survives a stop in the middle of a frame: the frame turns
white only when it finishes with no line delivered (the LCD is off), and the flag is reset only then. `pixels()` gives the
bytes, also for a partly drawn frame ([[video module]]). The desktop debugger uses `render_until` ([[gb-desktop debugger overview]]).

## slot, backup, age: save state slots (M12, PR 2 of 3)

Decision and format of the core state: [[ADR-0014 Save state format and loading rules]], [[state module]]. The crate enables the `save-state` feature of `gb-core`.

- `Slot`: the numbers 1 to 4 as a type (`Slot::ALL`, `Slot::new(n) -> Option<Slot>`, `number()`, `index()`, default slot 1); `SLOT_COUNT` is 4.
- Slot file: the magic `GBSL`, the Unix time of saving as u64 little endian, then the core state (which has its own header and CRC). `capture(gb, now_unix) -> Result<Vec<u8>, SlotError>`, `SlotFile::parse(bytes)` (magic and length only), `saved_at(bytes)` (the first 12 bytes are enough). `SlotError` is `NotASlotFile` or the core's `StateError`, and its text is the core's text.
- `check(gb, file)`: `GameBoy::check_state` on the slot's state; both hosts call it before they write a battery backup (check, backup, apply), so a refused load changes no backup.
- `apply(gb, sink, file, now_unix)`: `load_state`, two frames with no audio (the first finishes a frame that was saved midway, the second draws a complete picture, also with the LCD off) through the host's `RgbaVideoSink` (so the picture belongs to the loaded machine), `load_state` again (the frame must not advance the game), then `restore_rtc` with the saved time: the clock moves on by the time that has passed; a clock that went backwards adds nothing. The first `load_state` is all or nothing, so a damaged or foreign file leaves the machine as it was.
- `BackupRule`: the first load after a ROM is opened always backs up; a later load backs up only when the RAM differs from the last loaded one and the game has run at least a minute (emulated time, reported by the host with `ran`) since that load, so a game that touches its RAM all the time cannot push out the good copy by loading twice. `needs_backup(ram)`, `loaded(ram)` (records the RAM, restarts the play counter), `ran(t_cycles)`. `same_ram(saved, ram)` tells whether a stored copy (with or without the clock footer) already holds this RAM, so an identical copy is not added; `BACKUP_COUNT` is 3, the number of copies a host keeps. No file access. The memory lives as long as the host session, not on disk.
- `age_text(saved_at, now)`: "just now" below a minute and for a clock that went backwards, then "N min ago", "N h ago", "1 day ago", "N days ago".

## Tests

Ten unit tests: the four below, `preview_is_a_complete_picture_also_for_a_state_saved_mid_frame`, `a_save_with_a_clock_footer_still_matches_its_ram`, `slot_file_round_trip_advances_the_clock_by_the_elapsed_time` and `damaged_and_foreign_files_are_refused_with_a_reason` (`slot.rs`), `backup_follows_the_first_load_then_waits_for_a_minute_of_play` (`backup.rs`) and `age_is_shown_in_the_largest_whole_unit` (`age.rs`). Earlier: four unit tests, native, no test ROM files ([[Test suites]]):

- `autosave_and_pause_clock_behaviour` (the module test): changed RAM is due at 2 s but not at 1 s; the clock is due
  60 s after a save; a 5 s pause adds 5 s; a pause with a halted clock adds nothing.
- `encode_then_decode_rtc_roundtrip` and `parse_44_byte_rtc_footer` for the save format.
- `pieces_match_whole_frames_with_and_without_lines` (`frame.rs`, M9): four frames rendered in `render_until` pieces equal
  four rendered with `render_frame`, for a ROM that draws and for one that switches the LCD off.

## Known gaps

- The desktop's own pacing constants and loop stay in `gb-desktop`, the browser's in `gb-web`: they work differently
  ([[ADR-0012 Browser pacing audio transport and saves]]).
