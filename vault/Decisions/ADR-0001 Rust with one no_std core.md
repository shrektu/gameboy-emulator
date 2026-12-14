---
tags: [adr, decision, language]
updated: 2026-12-14
---

# ADR-0001 Rust with one no_std core

Status: accepted (planning session 2026-12-14). Part of [[Home]]. Related: [[Goals]], [[gb-core overview]],
[[Toolchain and crates]].

## Context

The project wants one emulation core that runs on three hosts: desktop, browser (WebAssembly) and a handheld on
a microcontroller. The core must be `no_std`, allocator-free and deterministic ([[Goals]]). The language has to
make all three targets routine and keep that property checked from the first commit.

## Options considered

- **Rust.** `wasm32-unknown-unknown` and the `thumbv*` targets are ordinary targets of the same compiler, so one
  crate serves all three hosts. CI can enforce portability from the first commit by building the core for
  those targets. Workspace, type system and async HALs (Embassy) come with it.
- **C.** The most portable option, but it loses the workspace, the types and the async HALs.
- **Zig.** Its embedded ecosystem is too thin.

## Decision

Write the project in Rust. The core is a single `no_std` crate (`crates/gb-core`) with no allocator, no
`unsafe` and no dependencies on other crates of the repository. Portability is enforced by CI: every push
builds `gb-core` for `thumbv6m-none-eabi`, `thumbv8m.main-none-eabihf` and `wasm32-unknown-unknown`
(`.github/workflows/ci.yml`, see [[Development]]).

## Consequences

- The three cross builds are a permanent CI gate; any `std` use or OS dependency in the core fails the build.
- `unsafe_code = "forbid"` is set in the workspace lints; the core is safe Rust.
- Unit tests may use `std` (`#![cfg_attr(not(test), no_std)]` in `lib.rs`), and dev-dependencies (`serde`,
  `serde_json`) are allowed for tests only.
- `firmware/` will be its own Cargo workspace because it builds for a different target with different
  profiles (`docs/ARCHITECTURE.md`).
- Compared with a C core such as Peanut-GB there is no existing code to reuse ([[Prior art]]); the core is
  written in-house on purpose, since it is the point of the project.
