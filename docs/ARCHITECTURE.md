# Architecture

Status: approved on 2026-12-14. Only `crates/gb-core` exists.

## Goals

- One emulation core and three hosts: desktop, browser (WebAssembly), handheld on a microcontroller
  (RP2350 first, STM32H7 second, RP2040 only if M4 shows it is fast enough).
- The core is `no_std` with no allocator, no `unsafe`, no floating point, no I/O and no clock. The same
  inputs always give the same outputs.
- Original Game Boy (DMG) first. Game Boy Color (CGB) arrives behind a cargo feature and does not change
  the host API.

## Layout

```
crates/gb-core         emulation core
apps/gb-desktop        desktop app and debugger
apps/gb-web            WebAssembly library and demo page
firmware/gb-console    board-independent handheld firmware
firmware/boards/<mcu>  one thin binary crate per board
hardware/              handheld PCB (KiCad)
```

`firmware/` is its own Cargo workspace, excluded from the root workspace, because it builds for a
different target with different profiles. It depends on `gb-core` by path.

## gb-core

| Module | Responsibility |
| --- | --- |
| `machine` | `GameBoy`, the only public entry point: construction, `run_frame`, `step`, input, save RAM |
| `cpu` | SM83 interpreter, generic over a `Bus` trait (`read`, `write`, `idle`, pending interrupts); knows nothing else |
| `bus` | memory map and I/O register dispatch; owns the peripherals; implements `cpu::Bus` |
| `cartridge` | header parsing and mappers (ROM only, MBC1, MBC2, MBC3 with RTC, MBC5) |
| `ppu` | LCD mode state machine, scanline renderer, STAT and VBlank interrupts |
| `apu` | four sound channels, frame sequencer, integer downsampling to the host sample rate |
| `timer` | DIV and TIMA with the falling-edge behaviour of the hardware |
| `joypad`, `serial` | P1 register and button state; serial port |
| `interrupts` | IF and IE |
| `dma` | OAM DMA transfer: start delay, one byte per M-cycle, OAM blocked while active |
| `video` | pixel type (`u16`, RGB555), DMG palettes, conversions to RGBA8888 and RGB565 |

### Host API

- `GameBoy<R, S>` is generic over its storage: `R: Deref<Target = [u8]>` holds the ROM and
  `S: DerefMut<Target = [u8]>` holds the cartridge RAM. Desktop and browser pass `Vec<u8>`; the handheld
  passes `&'static [u8]` mapped from flash and a static RAM buffer. The core never copies a ROM.
- `run_frame` emulates until the next VBlank. It hands each finished scanline to a `VideoSink`
  (`line(y, &[u16; 160])`) and batches of stereo `i16` samples to an `AudioSink`. The core holds no
  framebuffer: a host that needs one builds it in its sink, and the handheld streams lines straight to
  the LCD.
- A frame can be run without rendering via `skip_frame`. Timing and interrupts stay exact and no pixel work
  is done. This is how a slow host skips frames. With the LCD off, `run_frame` (and `skip_frame`) returns
  after one frame's worth of T-cycles (70 224).
- `step` runs one instruction and is what the debugger uses.
- The sample rate is an integer fixed at construction.

### Timing

- The unit of time is the T-cycle (4.194304 MHz). The CPU works in M-cycles: every `read`, `write` and
  `idle` of the `Bus` is one M-cycle and advances the timer, the PPU and the serial port by 4 T-cycles.
- The PPU keeps mode timing, LY and STAT interrupts exact to the dot, and draws a whole scanline at once
  when mode 3 ends. A pixel-FIFO renderer can later replace the scanline renderer inside `ppu` without
  touching any other module.
- The APU is not ticked. It catches up when one of its registers is accessed and at the end of a frame.
- A halted CPU performs the opcode read every M-cycle, so leaving HALT costs no extra cycle; with IME=1 the
  interrupt dispatch starts right after it (checked by the mooneye `halt_ime0_nointr_timing`,
  `halt_ime1_timing2-GS` and `di_timing-GS` ROMs).
- Reason: this is the accuracy the timing test ROMs check, at a cost a Cortex-M33 can pay. Drawing dot
  by dot is not affordable on the handheld.

### Behaviour on bad input

The core never panics on anything a guest program or a ROM file can do. An illegal opcode locks the CPU
as on hardware. A bank number out of range wraps to the banks that exist. A ROM with a bad header, an
unsupported mapper, or a RAM buffer smaller than the header asks for is rejected at construction with a
`CartridgeError`.

## Dependency rules

- Everything a real Game Boy does lives in `gb-core` and nowhere else. Hosts do presentation, pacing,
  input mapping and storage.
- `gb-core` depends on no crate of this repository. Its only external dependency is `bitflags`; every
  further one needs a reason written in the pull request.
- Inside `gb-core`: `cpu` imports nothing but its own `Bus` trait. The peripherals (`cartridge`, `ppu`,
  `apu`, `timer`, `joypad`, `serial`, `dma`) do not import each other; `bus` wires them and carries interrupt
  requests between them. Only `GameBoy` (from `machine`), the input type `Buttons`, the cartridge header
  types `CartridgeHeader` and `CartridgeError`, and the `video` module (pixel type, screen size, DMG shades,
  conversions, `VideoSink`) are public.
- Hosts depend on `gb-core` and never on each other.
- `gb-console` depends on `gb-core` and on the `embedded-hal`, `embedded-hal-async` and
  `embedded-graphics` traits, never on a HAL crate. Board crates depend on `gb-console` and one HAL.
- Code shared between the desktop and the browser host is moved to a `crates/gb-host` crate when the
  second host first needs it, not before.

## Hosts

| Host | Stack |
| --- | --- |
| Desktop | eframe/egui 0.38 for the window, the picture and the debugger; cpal 0.18 for audio; gilrs 0.11 for gamepads; rfd for file dialogs. Emulation runs on its own thread and is paced by the fill level of the audio buffer (until the APU exists in M6, it is paced by the wall clock, one frame per 70 224 T-cycles). |
| Browser | wasm-bindgen 0.2 built with wasm-pack 0.15, exporting one class. A TypeScript and Vite page draws to a 2D canvas, plays audio through an AudioWorklet, reads the Gamepad API and keeps saves in IndexedDB. No egui in the browser bundle. |
| Handheld | Embassy (embassy-rp 0.10 or embassy-stm32 0.6), embedded-hal 1.0, defmt and probe-rs. One core emulates; the other pushes lines to the LCD by DMA and feeds an I2S DAC. embedded-sdmmc reads ROMs and saves from an SD card; a ROM is copied to flash and executed in place. embedded-graphics draws the menu. |

## Tests

- Tests drive `GameBoy` through its public API with test ROMs: blargg (text from the serial port),
  mooneye (the Fibonacci signature 3, 5, 8, 13, 21, 34 sent over the serial port), and screenshot ROMs such as
  `dmg-acid2` and `cgb-acid2` (each frame is compared with the reference PNG shipped with the test ROMs; DMG
  frames as shade indices). The ROMs come from the `c-sp/game-boy-test-roms` release and are downloaded by
  `scripts/fetch-test-roms.sh`.
- The CPU alone is checked against the SingleStepTests `sm83` JSON vectors, using a `Bus` that records
  every cycle.
- A module gets its tests after it works as a whole.

## Conventions

- Rust edition 2024. The toolchain and the cross targets are pinned in `rust-toolchain.toml`.
- CI runs `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, and builds `gb-core` for
  `thumbv6m-none-eabi`, `thumbv8m.main-none-eabihf` and `wasm32-unknown-unknown`. Those three builds are
  what keep the core portable.
- No comments in code. Register addresses, bit masks and timing constants are named constants; register
  layouts are `bitflags` types or enums.
- A new mapper is one module in `cartridge` and one enum variant. A new host is one crate under `apps/`
  or `firmware/boards/`. A new console model is one `Model` variant and one cargo feature.
