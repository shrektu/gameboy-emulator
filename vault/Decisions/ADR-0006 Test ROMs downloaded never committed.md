---
tags: [adr, decision, testing]
updated: 2026-12-14
---

# ADR-0006 Test ROMs downloaded never committed

Status: accepted (README and planning session 2026-12-14). Part of [[Home]]. Related: [[Test suites]],
[[Development]].

## Context

The test ROMs and the CPU vectors are large and come from third parties, and the repository will be public. The
repository must not contain commercial ROMs or the Nintendo boot ROM.

## Options considered

- Commit the test ROMs and vectors.
- Git submodules.
- A script that downloads pinned releases and checks them.

## Decision

`scripts/fetch-test-roms.sh` downloads everything into `test-roms/` (ignored by git):

- c-sp/game-boy-test-roms release `v7.0` (2024-02-25), the zip verified against SHA-256
  `b9a9d7a1075aa35a3d07c07c34974048672d8520dca9e07a50178f5860c3832c`.
- SingleStepTests/sm83 pinned at commit `f9c30210245dd691661db39f5ace022c465ecc2f` (fetched as a tarball of
  that commit; the script does not verify a checksum of it, the commit hash is the pin).

Each part is downloaded, verified and unpacked into a temp directory inside `test-roms/` first; only then is the
old directory removed and the new one moved into place, so a failed download or checksum leaves the previous
install untouched. Each installed part has a `.pin` file (ROMs: version and
SHA-256; vectors: commit) and the script refetches a part when its `.pin` is missing or differs, so changing a
pin in the script is enough. `.gitignore` lists `/test-roms`,
`/roms`, `*.gb`, `*.gbc` and `*.sav`.

## Consequences

- Tests panic with a "run scripts/fetch-test-roms.sh" message when data is missing (`tests/blargg_cpu_instrs.rs`,
  `cpu/tests.rs`).
- CI caches `test-roms` keyed on the hash of the script, so changing a pin invalidates the cache.
- Updating a pin means editing the script (version, checksum or commit) and noting it in [[Changelog]]; local
  copies refetch automatically on the next run.
- Open question: the sm83 tarball has no checksum check. Adding one would match the treatment of the ROM zip.
