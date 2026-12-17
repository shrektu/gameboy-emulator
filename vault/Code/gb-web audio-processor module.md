---
tags: [code, gb-web, web, audio, worklet]
updated: 2026-12-17
---

# gb-web audio-processor module

Part of [[Home]]; see [[gb-web overview]]. File: `apps/gb-web/www/src/audio-processor.ts`. It runs on the browser's audio
thread and is fed by the [[gb-web audio module]].

## Responsibility

`GbAudioProcessor` is an `AudioWorkletProcessor` that keeps a ring of stereo samples and plays it.

## Behaviour

- The ring holds 1 s of audio. Samples that do not fit are dropped.
- Messages from the page are either a `Float32Array` of interleaved samples or `{ type: "clear", gen }`, which empties
  the ring and stores the generation number.
- `process` copies queued samples to the left and right output and writes silence when the ring is empty (an underrun).
- About every 20 ms it posts a report: `queued` (frames in the ring), `received` (frames accepted since the last clear),
  `gen`, and `frame` (the audio clock at the end of the block).

## Build

Vite builds this file as a separate script (`audio-processor.ts?worker&url`) because the worklet runs outside the page.
It is type-checked with `tsconfig.worklet.json`, which has the AudioWorklet types instead of the DOM types.

## Known gaps

- Underruns are not counted or reported.
