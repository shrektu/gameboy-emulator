---
tags: [code, gb-web, web, saves]
updated: 2026-12-18
---

# gb-web storage module

Part of [[Home]]; see [[gb-web overview]]. File: `apps/gb-web/www/src/storage.ts`. Decision:
[[ADR-0012 Browser pacing audio transport and saves]].

## Responsibility

Keep battery saves in IndexedDB through the `idb-keyval` library.

## Keys

| Key | Value |
| --- | --- |
| `save:<sha256>` | the save of the ROM with this SHA-256 (hex), in the format of [[gb-host overview]] |
| `save:<sha256>.bak` | a stored save that could not be decoded |
| `save:<sha256>.before-load` | the last three battery saves kept before a state load or a restore: a list of `{ madeAt, data }`, newest first |
| `state:<sha256>:<n>` | the slot file of slot n (1 to 4) of the ROM with this SHA-256 |

The key comes from the content of the ROM, so renaming the file keeps the save, and another version of the same game
gets its own.

## Items

- `loadSave(hash)`: the stored bytes or nothing.
- `storeSave(hash, data)`: writes run one after another, in the order they were requested. A failed write is reported to
  its caller and does not block the next one.
- `whenWritesSettled()`: waits for the writes requested so far; used before an import.
- `backupSave(hash, data)`: writes the backup key directly (used for an unreadable save).
- `loadBackups(hash)`, `addBackup(hash, entry, isDuplicate)`: the before-load list. `addBackup` runs inside the write queue (read, skip if the newest is a duplicate, prepend, keep `BACKUP_COUNT` = 3). `swapBackup(hash, { chosen, current, isCurrent })` runs inside the queue: it finds `chosen` by time and bytes (an error when it is gone), removes it, puts `current` in front unless a remaining entry `isCurrent`, and writes the battery save and the list in one `setMany` transaction and returns the list it wrote. `loadSlot` and `loadBackups` wait for the queue first, so they never read an older value than a write that was already requested.
- `loadSlot(hash, slot)`, `storeSlot(hash, slot, data)`: the state slots, through the same queue; `SlotNumber` is the type `1 | 2 | 3 | 4` and `SLOT_NUMBERS` lists them.

## Known gaps

- Two tabs running the same ROM are not coordinated: both write the same key and the last write wins.
- A second unreadable save overwrites the first `.bak`, and the oldest before-load copy drops out when a fourth is added. The page restores one with the Backup 1 to 3 buttons; there is no button to download it.
- The browser can delete the data, for example when the user clears site data. Export is the only way to keep a copy
  elsewhere. Saves belong to one address: the development server and a deployed page do not share them.
