---
tags: [code, gb-web, web, saves]
updated: 2026-12-17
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

The key comes from the content of the ROM, so renaming the file keeps the save, and another version of the same game
gets its own.

## Items

- `loadSave(hash)`: the stored bytes or nothing.
- `storeSave(hash, data)`: writes run one after another, in the order they were requested. A failed write is reported to
  its caller and does not block the next one.
- `whenWritesSettled()`: waits for the writes requested so far; used before an import.
- `backupSave(hash, data)`: writes the backup key.

## Known gaps

- Two tabs running the same ROM are not coordinated: both write the same key and the last write wins.
- A second unreadable save overwrites the first backup, and the page has no button to get a backup out.
- The browser can delete the data, for example when the user clears site data. Export is the only way to keep a copy
  elsewhere. Saves belong to one address: the development server and a deployed page do not share them.
