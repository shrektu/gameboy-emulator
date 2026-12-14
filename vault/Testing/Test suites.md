---
tags: [testing, suites]
updated: 2026-12-14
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

## blargg cpu_instrs

- Twelve ROMs under `blargg/cpu_instrs/`: eleven individual (`01-special` to `11-op a,(hl)`) and the combined
  `cpu_instrs.gb`.
- Judged by the serial output: the harness runs `GameBoy::step` and collects bytes from
  `take_serial_output()`; the test passes when the text contains "Passed" and stops early when it contains
  "Failed". The limit is 60 seconds of emulated time (`60 * 4,194,304` T-cycles).
- File: `crates/gb-core/tests/blargg_cpu_instrs.rs`, one test function per ROM (12 tests).

## Planned suites ([[Roadmap]])

| Milestone | Suite | Judged by |
| --- | --- | --- |
| M2 | blargg `instr_timing`, `mem_timing`; mooneye timer tests | blargg: serial text; mooneye: register signature when `LD B,B` executes (`docs/ARCHITECTURE.md`) |
| M3 | `dmg-acid2` | frame compared with the reference image |
| M6 | blargg `dmg_sound` | serial text |
| M11 | `cgb-acid2` | frame compared with the reference image |

Open question: how the harness will compare images (pixel exact vs tolerance) is not designed.

## How to run

```sh
scripts/fetch-test-roms.sh
cargo test --workspace
cargo test -p gb-core --test blargg_cpu_instrs
cargo test -p gb-core sm83_single_step_tests
```

The dev profile uses `opt-level = 1` (`Cargo.toml`). A release run (`cargo test --release`) is what the speed
number in [[Test results]] used (a release build; the exact command is not recorded).
