---
tags: [code, gb-desktop, battery, saves]
updated: 2026-12-16
---

# gb-desktop battery module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/battery.rs` (about 330 lines with tests). The core only
exposes `GameBoy::cartridge_ram()` and the header's `has_battery()`; the host decides where saves live.

## Responsibility

Find, load and store the battery save of a cartridge safely.

## Items

- `save_path(rom_path)`: the ROM path with its extension replaced by `sav`; a ROM whose extension is `sav` in
  any case gets `.sav` appended instead (`game.sav` becomes `game.sav.sav`, `game.SAV` becomes `game.SAV.sav`) so
  the ROM is never overwritten.
- `LoadedSave { data, rtc: Option<LoadedRtc>, can_save, warning, resolved_path }` and `LoadedRtc { state:
  RtcState, timestamp: u64 }`.
- `load(path, expected_len, has_rtc)`: resolves a symlinked `.sav` once (`resolve_save_path`) so stores go to its target;
  reads the file; right size gives the data; a missing file gives zeros; a wrong size or a read error moves the
  file aside with `backup_corrupt_save` and starts from zeros.
- `backup_corrupt_save(path)`: only regular files are moved, to `path.bak` or `path.bak.1`, `.bak.2`, ... so an
  existing backup is never overwritten; a non-regular file or a failed rename disables saving for the session
  and returns a warning text.
- `store_with_rtc(path, ram, rtc, timestamp)`: without an RTC it is `store`; with one it appends the 48-byte
  footer to the RAM and stores the whole buffer.
- `unix_timestamp_now()`: the host clock in seconds (the only place the desktop reads wall time for saves).
- `store(path, data)`: creates a temporary file next to the target with `create_new` (name includes the process
  id and a counter), writes it, renames it over the target, and removes the temporary file on failure.

## RTC footer (M7)

For MBC3 + timer cartridges the `.sav` carries the clock after the RAM in the layout used by BGB and VBA-M, so the
save can move between emulators ([[ADR-0011 RTC on emulated time and BGB footer saves]]):

| Part | Size |
| --- | --- |
| current registers (seconds, minutes, hours, day low, day high) | 5 x u32 little endian |
| latched registers (same order) | 5 x u32 little endian |
| Unix timestamp of the save | u64 little endian (48-byte form) |

`parse_rtc_footer` also accepts the 44-byte form whose timestamp is a u32. `load` accepts a file of exactly the RAM
length (clock missing: the clock starts at zero), the RAM length plus 44 or plus 48; other lengths count as
unusable and go through the `.bak` path. A cartridge with a clock but no RAM (type 0x0F) is loaded with an expected
RAM length of 0 and saves only the footer. Registers are truncated to `u8` and masked by
`RtcState::from_registers`; the sub-second counter is not stored (it restarts at 0).

## When it is called

From `EmulatorHandle::start` (load, when the header has a battery and either RAM or a clock) and `BatteryState` in the
emulation thread: on stop, on pause and every 2 s when the RAM differs from the last saved copy
([[gb-desktop emulator module]]). Problems are shown as a warning line in the window, also after the ROM is
closed ([[gb-desktop app module]]).

## Tests

- `store_then_load_roundtrip_and_wrong_size_returns_zeros`: the two `.sav`/`.SAV` ROM-name cases, a store and load
  round trip, and a load with the wrong expected size returning zeros while the old file lands in `game.sav.bak`.
- `parse_44_byte_rtc_footer`: the 44-byte footer parses to the same state and timestamp as the 48-byte one.
- The emulator-level round trip test is in [[gb-desktop emulator module]] ([[Test suites]]).

## Known gaps

- Same-stem `.gb` and `.gbc` ROMs share one `.sav` (convention, rejected in review); two app instances on one ROM;
  FIFO or device paths; filename length limits; a ROM symlinked to its own `.sav`.
- Saving is not fsync'd; a power cut right after a rename could lose the newest save (not assessed; open question).
