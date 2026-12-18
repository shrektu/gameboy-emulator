---
tags: [workflow, development, ci]
updated: 2026-12-17
---

# Development

Part of [[Home]].

## Setup

`rust-toolchain.toml` pins the toolchain and the cross targets; `rustup toolchain install` fetches them. Test
data comes from the fetch script:

```sh
scripts/fetch-test-roms.sh
```

## Build and test commands

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p gb-core --target thumbv6m-none-eabi
cargo build -p gb-core --target thumbv8m.main-none-eabihf
cargo build -p gb-core --target wasm32-unknown-unknown
```

These are the commands in `README.md` and, in this order, the steps of the CI job `check`.

CI also runs clippy and the `gb-core` tests with `--features save-state` and `--features cgb,save-state` (after the `cgb` ones),
and builds `gb-core` with `--features cgb,save-state` for the three cross targets (M12).

## Building the desktop app

`apps/gb-desktop` uses gilrs, which needs the libudev headers on Linux (`libudev-dev` on Debian-based systems).
CI installs it (`sudo apt-get update && sudo apt-get install -y libudev-dev` before the build steps). A local
build without that package and without sudo works with a pkg-config shim: a `libudev.pc` file plus a
`libudev.so` symlink to the system `libudev.so.1`, in a directory pointed to by `PKG_CONFIG_PATH`.

Audio (M6): cpal needs the ALSA development headers on Linux (`libasound2-dev` on Debian-based systems). CI
installs it together with `libudev-dev` (`sudo apt-get install -y libudev-dev libasound2-dev`). When only the
runtime `libasound.so.2` is present and there is no sudo, a pkg-config shim works the same way as for libudev: an
`alsa.pc` file plus a `libasound.so` symlink to the system `libasound.so.2`, in a directory pointed to by
`PKG_CONFIG_PATH`.

Run: `cargo run --release -p gb-desktop -- path/to/rom.gb`.

Build time: the workspace release profile (`lto = true`, `codegen-units = 1`) makes the final link of
`gb-desktop` take several minutes (eframe and wgpu). For quick UI checks use the dev profile
(`cargo run -p gb-desktop -- path/to/rom.gb`; `[profile.dev]` has `opt-level = 1`). A lighter release profile for
the app (for example thin LTO) is a possible later improvement; open question, not done.

UI code: the implementer first wrote against an older egui API (`update`, `TopBottomPanel`). eframe 0.38 uses
`App::ui`, `egui::Panel::top`, a one-argument `on_exit` and `DroppedFile::path()`. Check the registry sources of
the pinned version before writing UI code ([[gb-desktop app module]]).

## Building the browser page

Tools: the pinned Rust toolchain (it includes `wasm32-unknown-unknown`), wasm-pack 0.15 (CI uses 0.15.1), Node in the
version of `apps/gb-web/www/.node-version` (24), and pnpm in the version of the `packageManager` field in
`apps/gb-web/www/package.json` (12.14.0).

```sh
cd apps/gb-web/www
pnpm install
pnpm build:wasm
pnpm dev
```

`pnpm build:wasm` has to run before `pnpm dev` and `pnpm build`, because the page imports the generated `src/pkg`, and
again after every Rust change. What each command does: [[gb-web overview]]. GitHub Pages deploy is not set up; it waits
until the repository is public.

## CI (`.github/workflows/ci.yml`)

Triggers: push to `master` and every pull request. Two jobs on `ubuntu-latest`. The job `check`:

1. checkout, `rustup toolchain install`, `Swatinem/rust-cache`, install `libudev-dev` (added in M5) and `libasound2-dev` (added in M6);
2. `cargo fmt --all --check`;
3. `cargo clippy --workspace --all-targets -- -D warnings`;
4. cache `test-roms` keyed on the hash of `scripts/fetch-test-roms.sh`, then run the script;
5. `cargo test --workspace`;
6. the three cross builds of `gb-core`.

The job `web` (M8), in `apps/gb-web/www`:

1. checkout, Rust toolchain and cache, wasm-pack, pnpm and Node in the versions above;
2. `pnpm install --frozen-lockfile`;
3. `pnpm build:wasm`;
4. `pnpm build`, which includes the TypeScript type check;
5. `pnpm format:check`.

The native tests of `gb-host` and `gb-web` run in `check` with the rest of the workspace.

## Why three cross builds

The core must stay portable ([[ADR-0001 Rust with one no_std core]]). Each build guards one host:

- `wasm32-unknown-unknown`: the browser host; fails if the core pulls in `std` or an OS API.
- `thumbv6m-none-eabi`: Cortex-M0+ class, the RP2040 family.
- `thumbv8m.main-none-eabihf`: Cortex-M33 with hardware floating point ABI, the RP2350 family.

The target-to-chip mapping is inferred from the target names. The core itself uses no floating point. Tests
are not built for the cross targets (only `gb-core` is built, not its tests).

## Conventions

- No comments and no doc comments in code; knowledge goes in this vault and in `docs/`.
- Named constants for addresses, masks and timing; `bitflags` or enums for register layouts.
- Dev profile: `[profile.dev] opt-level = 1` exists because the ROM tests are too slow unoptimised; the whole
  suite runs in about 3 s.
- Tests only after a module works as a whole, through its public entry points; no per-method edge-case tests.
- A new dependency of `gb-core` needs a reason in the PR ([[gb-core overview]]).
- Never commit commercial ROMs or a boot ROM ([[ADR-0006 Test ROMs downloaded never committed]]).

## Review process

Every change goes through a bug-review loop until no confirmed findings remain (each finding is reproduced in
code before a fix is routed; rejected findings are recorded as known gaps in the relevant notes), then a
simplification pass, then the quality gates (clippy with `-D warnings`, aislop, dupehound), and only then the
commit. The M1 work went through six Codex review rounds (round 6 found nothing in the core) the M2 work through three (round 3 clean) and the M3 work through six (13 accepted fixes); each simplification pass ended at dupehound 0.0 percent
and aislop 100/100.

## Planning a milestone

Before planning a milestone, run the current core against the candidate test ROMs with a throw-away probe
program outside the repository, then scope the milestone by what actually fails. Check the hardware behaviour
in the reference emulator and in the test ROM sources instead of guessing. M2 followed this: the recon showed
which timer, interrupt and instruction-timing ROMs failed, and the fixes were written from the observed
behaviour and the MIT-licensed mooneye-test-suite sources (`acceptance/interrupts/ie_push.s`, `acceptance/timer/rapid_toggle.s`, `acceptance/di_timing-GS.s`,
`acceptance/halt_ime1_timing2-GS.s`). Root causes were found with the failing ROMs (for example the late
interrupt sampling with `rapid_toggle`). mooneye-gb was a behaviour reference only ([[Licence hygiene]]). See [[Roadmap]] and [[Changelog]].

## Debugging method used in M3

- The first Gemini implementer session died twice on a model generation error; a fresh session continued from the
  partial tree with small edits (small edits survive such failures better than one large generation).
- Remaining timing failures were diagnosed by the orchestrator on a scratch copy of the crate with a register
  trace (register B at `ld d,b` and `ld e,b`), comparing the measured loop counts with the values asserted in
  the MIT-licensed test sources. Every result was one M-cycle short, which pointed at the HALT exit and not at
  the PPU ([[ADR-0008 HALT exit without an extra fetch cycle]]).
- Six Codex review rounds produced 13 accepted fixes, including a debug-build panic when the object size
  switched from 8x16 to 8x8 during mode 3, object and background priority, OAM DMA from VRAM in mode 3, and the
  `run_frame`, `skip_frame` and `step` interplay. Then the code-simplifier split `ppu.rs` into `ppu/mod.rs` and
  `ppu/render.rs`.
- Specification sources for the PPU were Pan Docs and the MIT test sources, not mooneye-gb ([[Licence hygiene]]).
- Experiments on scratch copies keep the repository clean; a failing ROM is read through the register values it
  leaves, then compared with the numbers its source asserts.

## Branch model

- Main branch: `master`. Work branches `feature/*` from `master` (for example `feature/m1-cpu-bus-cartridge`, merged as PR #1; `feature/m2-timing-dma-joypad`, merged as PR #2; `feature/m3-ppu`, merged as PR #3; later `feature/m8-browser`, merged as PR #8, and `feature/m9-*` for the three M9 pull requests, PR 1 merged as PR #9).
- Pull requests run CI. Repository is private for now; licence proposal MIT OR Apache-2.0 ([[Goals]]).
- Open question: merge policy (squash vs merge commit) is not decided.

## Keeping this vault current

The vault is the project's long-term memory and grows with every commit.

1. Every commit adds an entry at the top of [[Changelog]] (or updates the `Unreleased` entry of the current
   branch until the commit exists): date, short hash, subject, what changed and why, linked to the notes it
   touched.
2. Every note the change touches is updated in the same commit: Code notes for changed modules, Hardware notes
   when behaviour is added or corrected, [[Test results]] when a suite status changes, [[Roadmap]] when a
   milestone moves, an ADR for each new decision (a superseded ADR is marked, not deleted).
3. New notes are linked from [[Home]]; front matter keeps `tags` and the `updated:` date (set to the date of the
   commit).
4. Statements are backed by the repo or a cited source; unknowns are written as open questions in the note.
5. Mermaid diagrams (module graph in [[gb-core overview]], milestone graph in [[Roadmap]]) are updated when
   modules or milestones change.
6. The vault is plain Markdown with Obsidian wiki-links. `.obsidian/workspace*.json` and `.obsidian/cache` are
   git-ignored; the rest of `.obsidian/` may be committed when it exists.
