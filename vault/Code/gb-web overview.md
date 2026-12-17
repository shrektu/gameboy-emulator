---
tags: [code, gb-web, host, web, wasm]
updated: 2026-12-17
---

# gb-web overview

Part of [[Home]]. The browser host, new in M8 ([[Roadmap]]): the crate `apps/gb-web` compiled to WebAssembly and the
page `apps/gb-web/www` around it. Decisions: [[ADR-0004 Browser host without egui]] and
[[ADR-0012 Browser pacing audio transport and saves]]. Shared code: [[gb-host overview]].

## Who does what

- Rust runs the core and decides: how many frames to emulate now, when a save is due, what a save contains.
- The page does everything that touches the browser: animation frames, canvas, audio output, keyboard and gamepad,
  files, IndexedDB.

```mermaid
graph LR
    raf[requestAnimationFrame: main.ts]
    input[input.ts]
    emu[Emulator: lib.rs and pacing.rs]
    core[gb-core GameBoy]
    audio[audio.ts]
    worklet[audio-processor.ts on the audio thread]
    storage[storage.ts]
    db[(IndexedDB)]
    canvas[canvas]
    input -->|setButton| emu
    audio -->|queued frames| raf
    raf -->|run: time, queued frames| emu
    emu --> core
    emu -->|RGBA frame| canvas
    emu -->|samples| audio
    audio -->|postMessage| worklet
    worklet -->|queue level| audio
    emu -->|save bytes| storage
    storage --> db
```

## Layout

| Path | Lines | Note |
| --- | --- | --- |
| `src/lib.rs` | 432 with tests | [[gb-web emulator module]]: the exported `Emulator` class |
| `src/pacing.rs` | 96 | [[gb-web emulator module]]: how many frames to run |
| `www/index.html`, `www/src/style.css` | 25, 63 | buttons, a 160 x 144 canvas scaled by CSS, one status line |
| `www/src/main.ts` | 533 | [[gb-web main module]]: frame loop, loading, pause, saves |
| `www/src/audio.ts` | 125 | [[gb-web audio module]]: audio context and queue estimate |
| `www/src/audio-processor.ts` | 93 | [[gb-web audio-processor module]]: the AudioWorklet |
| `www/src/input.ts` | 175 | [[gb-web input module]]: keyboard and gamepad |
| `www/src/storage.ts` | 33 | [[gb-web storage module]]: saves in IndexedDB |

`www/src/pkg` is the output of wasm-pack and `www/dist` the output of Vite; both are git-ignored.

## Build and run

From `apps/gb-web/www` ([[Development]] lists the tools and the CI job):

| Command | What it does |
| --- | --- |
| `pnpm install` | installs the page's dependencies |
| `pnpm build:wasm` | wasm-pack release build of the crate into `src/pkg`; needed before the other commands and after Rust changes |
| `pnpm dev` | Vite development server |
| `pnpm build` | type-checks the page and the worklet (two `tsconfig` files), then writes `dist/` |
| `pnpm format`, `pnpm format:check` | Prettier |

The page must be opened on `localhost` or over HTTPS. Elsewhere AudioWorklet and `crypto.subtle` do not exist, and the
page shows "This page needs HTTPS or localhost." and stays disabled.

`vite.config.ts` sets `base: "./"`, so the built page uses relative URLs and can be served from a subdirectory.

## Tests

Three native Rust tests ([[gb-web emulator module]]). The page has no automated tests. It was checked with a local
headless Chromium script that is not in the repository; what it covered, and what nobody has tried yet, is in
[[Test results]].

## Known gaps

- No human has played a game in the browser yet.
- No touch controls, so the page cannot be played on a phone.
- Not deployed: publishing to GitHub Pages waits until the repository is public.
- No volume control, no scaling menu and no debugger.
- Limits of single parts are in their notes: pacing and title in [[gb-web emulator module]], sound in
  [[gb-web audio module]], gamepads in [[gb-web input module]], saves in [[gb-web storage module]].
