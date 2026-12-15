---
tags: [code, gb-desktop, battery, saves]
updated: 2026-12-15
---

# gb-desktop battery module

Part of [[Home]]; see [[gb-desktop overview]]. File: `apps/gb-desktop/src/battery.rs` (182 lines). The core only
exposes `GameBoy::cartridge_ram()` and the header's `has_battery()`; the host decides where saves live.

## Responsibility

Find, load and store the battery save of a cartridge safely.

## Items

- `save_path(rom_path)`: the ROM path with its extension replaced by `sav`; a ROM whose extension is `sav` in
  any case gets `.sav` appended instead (`game.sav` becomes `game.sav.sav`, `game.SAV` becomes `game.SAV.sav`) so
  the ROM is never overwritten.
- `LoadedSave { data, can_save, warning, resolved_path }`.
- `load(path, expected_len)`: resolves a symlinked `.sav` once (`resolve_save_path`) so stores go to its target;
  reads the file; right size gives the data; a missing file gives zeros; a wrong size or a read error moves the
  file aside with `backup_corrupt_save` and starts from zeros.
- `backup_corrupt_save(path)`: only regular files are moved, to `path.bak` or `path.bak.1`, `.bak.2`, ... so an
  existing backup is never overwritten; a non-regular file or a failed rename disables saving for the session
  and returns a warning text.
- `store(path, data)`: creates a temporary file next to the target with `create_new` (name includes the process
  id and a counter), writes it, renames it over the target, and removes the temporary file on failure.

## When it is called

From `EmulatorHandle::start` (load, only when the header has a battery and RAM) and `BatteryState` in the
emulation thread: on stop, on pause and every 2 s when the RAM differs from the last saved copy
([[gb-desktop emulator module]]). Problems are shown as a warning line in the window, also after the ROM is
closed ([[gb-desktop app module]]).

## Tests

`store_then_load_roundtrip_and_wrong_size_returns_zeros`: the two `.sav`/`.SAV` ROM-name cases, a store and load
round trip, and a load with the wrong expected size returning zeros while the old file lands in `game.sav.bak`
([[Test suites]]).

## Known gaps

- Same-stem `.gb` and `.gbc` ROMs share one `.sav` (convention, rejected in review); two app instances on one ROM;
  FIFO or device paths; filename length limits; a ROM symlinked to its own `.sav`.
- Saving is not fsync'd; a power cut right after a rename could lose the newest save (not assessed; open question).
