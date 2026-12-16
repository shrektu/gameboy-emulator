---
tags: [research, toolchain, crates]
updated: 2026-12-16
---

# Toolchain and crates

Part of [[Home]]. Versions below were checked on 2026-12-14 in the planning session. They are the planned
stack for hosts that do not exist yet; only `bitflags`, `serde` and `serde_json` are in `Cargo.lock` today.

## Pinned today (repo)

| Item | Value | Where |
| --- | --- | --- |
| Rust toolchain | channel `1.100.1`, components rustfmt and clippy | `rust-toolchain.toml` |
| Cross targets | `wasm32-unknown-unknown`, `thumbv6m-none-eabi`, `thumbv8m.main-none-eabihf` | `rust-toolchain.toml` |
| Edition, resolver | 2024, 3 | `Cargo.toml` |
| `rust-version` | 1.100 | `Cargo.toml` |
| bitflags | 2.13 (locked 2.13.2) | `crates/gb-core/Cargo.toml` |
| serde, serde_json (dev) | 1.0.230, 1.0.157 | `crates/gb-core/Cargo.toml` |
| CI actions | `actions/checkout@v5`, `Swatinem/rust-cache@v2`, `actions/cache@v6` | `.github/workflows/ci.yml` |

## Planned crates (checked 2026-12-14)

| Crate or tool | Version | Used for |
| --- | --- | --- |
| eframe / egui | 0.38 (in use in `gb-desktop`) | desktop window, picture, debugger |
| cpal | 0.18.2 (0.18 in use; needs ALSA headers on Linux) | desktop audio |
| rtrb | 0.4 (in use) | lock-free ring buffer between the emulation thread and the audio callback |
| gilrs | 0.11.2 (0.11 in use; needs libudev headers on Linux) | gamepads |
| rfd | 0.18 | file dialogs (used by `gb-desktop`) |
| wasm-bindgen | 0.2.130 | browser library |
| wasm-pack | 0.15.1 | builds the wasm package |
| embassy-rp | 0.10 | RP2350 and RP2040 HAL |
| embassy-stm32 | 0.6 | STM32 HAL |
| embassy-executor | 0.10 | async executor |
| embedded-hal | 1.0 | HAL traits |
| mipidsi | 0.10 | LCD driver |
| embedded-sdmmc | 0.10 | SD card, FAT |
| defmt | 1.2 | logging |
| probe-rs-tools | 0.32 | flashing and debugging |
| embedded-graphics | 0.8.2 | menu drawing |
| bitflags | 2.13 | register layouts |

Notes:

- The rustwasm GitHub organisation was sunset in 2025, but wasm-pack lives on under the wasm-bindgen
  organisation with releases in 2026 ([[ADR-0004 Browser host without egui]]).
- `gb-console` is planned to depend on `embedded-hal`, `embedded-hal-async` and `embedded-graphics` traits and
  never on a HAL crate; board crates depend on `gb-console` and one HAL.
- Library-first policy: everything around the core comes from libraries ([[Prior art]]).

Sources: crates.io and the projects' GitHub pages (URLs not recorded per crate). Open question: record the exact
source URL per crate when each host starts.
