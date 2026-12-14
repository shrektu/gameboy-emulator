---
tags: [adr, decision, web, wasm]
updated: 2026-12-14
---

# ADR-0004 Browser host without egui

Status: accepted (planning session 2026-12-14). Part of [[Home]]. Related: [[Goals]], [[Toolchain and crates]],
[[Roadmap]] (M8).

## Context

The desktop host uses eframe/egui. egui can also run in the browser, so reusing it there is an option. The
browser host should stay small and use the browser's own facilities for audio, input and storage.

## Options considered

- eframe/egui compiled to WebAssembly, sharing the desktop UI.
- A wasm-bindgen library exporting one class, with a TypeScript and Vite page around it.

## Decision

The browser host is a wasm-bindgen 0.2 library built with wasm-pack 0.15, exporting one class. A TypeScript and
Vite page draws to a 2D canvas, plays audio through an AudioWorklet, reads the Gamepad API and keeps saves in
IndexedDB. No egui in the browser bundle (`docs/ARCHITECTURE.md`).

## Consequences

- Desktop and browser share only `gb-core`. Code that both need is moved to a `crates/gb-host` crate when the
  second host first needs it, not before (dependency rules in `docs/ARCHITECTURE.md`).
- Layout: `apps/gb-web` holds the WebAssembly library and the demo page.
- The browser passes `Vec<u8>` for ROM and RAM, like the desktop ([[machine module]]).
- wasm-pack is used although the rustwasm GitHub organisation was sunset in 2025: wasm-pack lives on under the
  wasm-bindgen organisation with releases in 2026 (checked 2026-12-14, see [[Toolchain and crates]]).
- CI already builds `gb-core` for `wasm32-unknown-unknown` ([[Development]]); the wasm host itself is M8.
