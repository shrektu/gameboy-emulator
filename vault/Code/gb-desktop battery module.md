---
tags: [code, gb-desktop, battery, saves]
updated: 2026-12-18
---

# gb-desktop battery module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/battery.rs` (219 lines with tests). The core only
exposes `GameBoy::cartridge_ram()` and the header's `has_battery()`; the host decides where saves live.

## Responsibility

Find, load and store the battery save of a cartridge safely. The contents of the file are encoded and decoded by
`gb_host::save` since M8, shared with the browser host ([[gb-host overview]]); this module owns paths, files and
backups.

## Items

- `save_path(rom_path)`: the ROM path with its extension replaced by `sav`; a ROM whose extension is `sav` in
  any case gets `.sav` appended instead (`game.sav` becomes `game.sav.sav`, `game.SAV` becomes `game.SAV.sav`) so
  the ROM is never overwritten.
- `LoadedSave { data, rtc: Option<SavedRtc>, can_save, warning, resolved_path }`; `SavedRtc` comes from
  `gb_host::save`.
- `load(path, expected_len, has_rtc)`: resolves a symlinked `.sav` once (`resolve_save_path`) so stores go to its target;
  reads the file and passes it to `decode`; right size gives the data; a missing file gives zeros; a wrong size or a read error moves the
  file aside with `backup_corrupt_save` and starts from zeros.
- `backup_corrupt_save(path)`: only regular files are moved, to `path.bak` or `path.bak.1`, `.bak.2`, ... so an
  existing backup is never overwritten; a non-regular file or a failed rename disables saving for the session
  and returns a warning text.
- `store_with_rtc(path, ram, rtc, timestamp)`: stores the result of `encode`, which is the RAM alone, or the RAM and
  the 48-byte footer when the cartridge has a clock.
- `unix_timestamp_now()`: the host clock in seconds (the only place the desktop reads wall time for saves).
- `store(path, data)`: creates a temporary file next to the target with `create_new` (name includes the process
  id and a counter), writes it, renames it over the target, and removes the temporary file on failure.

## RTC footer (M7)

For MBC3 + timer cartridges the `.sav` carries the clock after the RAM in the layout used by BGB and VBA-M
([[ADR-0011 RTC on emulated time and BGB footer saves]]). The code moved to `gb_host::save` in M8; the layout and the
accepted lengths are described in [[gb-host overview]]. What stays here: a file whose length `decode` rejects goes
through the `.bak` path, and a cartridge with a clock but no RAM (type 0x0F) is loaded with an expected RAM length
of 0 and saves only the footer.

## When it is called

From `EmulatorHandle::start` (load, when the header has a battery and either RAM or a clock) and `BatteryState` in the
emulation thread: on stop, on pause and every 2 s when the RAM differs from the last saved copy
([[gb-desktop emulator module]]). Problems are shown as a warning line in the window, also after the ROM is
closed ([[gb-desktop app module]]).

## Tests

- `store_then_load_roundtrip_and_wrong_size_returns_zeros`: the two `.sav`/`.SAV` ROM-name cases, a store and load
  round trip, and a load with the wrong expected size returning zeros while the old file lands in `game.sav.bak`.
- The footer test `parse_44_byte_rtc_footer` moved to `gb-host` with the code.
- The emulator-level round trip test is in [[gb-desktop emulator module]] ([[Test suites]]).

## Paths for the state slots (M12, PR 2 of 3)

`sibling_path(rom, extension)` is the old `save_path` logic for any extension (a ROM that already has the extension gets it appended); `save_path` calls it with `sav`, and [[gb-desktop slots module]] with `ss1` to `ss4`. `before_load_path(save_path, rank)` is the `.before-load` (rank 1), `.before-load.2` and `.before-load.3` names; `rotate_backup(save_path, encoded, ram)` adds a copy (see [[gb-desktop session module]]). They are the names of the backup a state load makes; it is separate from the `.bak` names the battery code gives an unreadable save, so neither can overwrite the other. To use it, rename it to `.sav` while the app is closed.

## Known gaps

- Same-stem `.gb` and `.gbc` ROMs share one `.sav` (convention, rejected in review); two app instances on one ROM;
  FIFO or device paths; filename length limits; a ROM symlinked to its own `.sav`.
- Saving is not fsync'd; a power cut right after a rename could lose the newest save (not assessed; open question).
