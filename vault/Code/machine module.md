---
tags: [code, machine, api]
updated: 2026-12-16
---

# machine module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/machine.rs` (105 lines).

## Responsibility

`GameBoy` is the public entry point: it owns the `Cpu` and the `SystemBus` and exposes the host API.

## Types and functions

```rust
pub struct GameBoy<R, S> { cpu: Cpu, bus: SystemBus<R, S> }

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> GameBoy<R, S> {
    pub fn new(rom: R, ram: S, sample_rate: u32) -> Result<GameBoy<R, S>, CartridgeError>;
    pub fn step(&mut self) -> u32;
    pub fn run_frame<V: VideoSink, A: AudioSink>(&mut self, video: &mut V, audio: &mut A) -> u32;
    pub fn skip_frame<A: AudioSink>(&mut self, audio: &mut A) -> u32;
    pub fn take_serial_output(&mut self) -> Option<u8>;
    pub fn cartridge_ram(&self) -> &[u8];
    pub fn set_buttons(&mut self, pressed: Buttons);
    pub fn rtc(&self) -> Option<RtcState>;
    pub fn set_rtc(&mut self, state: RtcState);
    pub fn advance_rtc(&mut self, seconds: u64);
}
```

- `new` builds a `Cartridge` (header validation, RAM size check, see [[cartridge module]]), then `Cpu::new_dmg()`.
  When the header checksum byte (0x014D, kept by `CartridgeHeader`) is 0x00 it sets the CPU flags to `Flags::ZERO`
  (F = 0x80); otherwise F stays 0xB0. The CPU itself never sees the cartridge. Then `SystemBus::new`. The machine
  starts in the post-boot state ([[ADR-0007 Post-boot state instead of a boot ROM]]).
- `step` runs one CPU step (one instruction, one interrupt dispatch, or one read cycle while halted, or one idle cycle while locked)
  and returns the number of T-cycles it took, computed as the difference of the bus T-cycle counter before and
  after (`wrapping_sub`, cast to `u32`).
- `run_frame(&mut video, &mut audio) -> u32` emulates until the next VBlank entry and returns the T-cycles spent. With the LCD
  off it runs at least 70,224 T-cycles (`T_CYCLES_PER_FRAME`) instead. Each finished scanline goes to
  `VideoSink::line`. A line left pending by an earlier `step` is delivered first; the PPU clears a pending line
  on VBlank entry. The internal `run_frame_inner` takes an optional sink.
- `new(rom, ram, sample_rate)` passes the sample rate to the APU mixer, which clamps it to 8,000-192,000 Hz
  ([[audio module]]).
- After every CPU step inside a frame call the machine calls `bus.advance_apu()` and hands the APU's buffered
  frames to the `AudioSink` (`deliver_audio`), and does the same once at the end of the frame. Samples produced by
  plain `step` calls therefore reach the sink at the next `run_frame` or `skip_frame` ([[apu module]]).
- `skip_frame(&mut audio) -> u32` runs the same frame with no pixel work (`set_ppu_render_enabled(false)`; a private
  no-op sink is used); timing, interrupts and the window line counter stay exact. Rendering is re-enabled when
  either function returns ([[video module]], [[ppu module]]).
- `take_serial_output` returns the pending serial byte once ([[serial module]]). The slot is single: the host
  drains it after every `step`.
- `set_buttons(pressed: Buttons)` replaces the pressed set; the JOYPAD interrupt follows the line-edge rule
  ([[joypad module]], [[Joypad]]).
- `rtc()` returns the real-time clock state of an MBC3 + timer cartridge and `None` otherwise; `set_rtc(state)`
  replaces it (masked, sub-second remainder cleared); `advance_rtc(seconds)` adds real time that passed while the
  emulator was not running and does nothing while the clock is halted. The core counts only emulated time: the bus
  ticks the clock every M-cycle and the machine never reads a wall clock ([[RTC]],
  [[ADR-0011 RTC on emulated time and BGB footer saves]]). `RtcState` and `RTC_REGISTER_COUNT` are public
  (re-exported from `lib.rs`).
- `cartridge_ram` returns the first `ram_size` bytes of the RAM buffer, for saving a battery RAM.

## Generics

`R` holds the ROM and `S` the cartridge RAM. Desktop and browser pass `Vec<u8>`; the handheld passes a
`&'static [u8]` mapped from flash and a static RAM buffer. The core never copies a ROM. The caller must size
`S` from `CartridgeHeader::parse(&rom)?.ram_size()`.

## Audio (M6)

Nothing for audio: the sink and the sample rate exist since M6.

## Tests

Driven through `GameBoy` by `tests/blargg.rs`, `tests/mooneye.rs`, `tests/joypad.rs` and `tests/screenshots.rs`
(which uses `run_frame` and `skip_frame`, [[Test suites]]).

## Known gaps

- No audio sink, no save-state API. Input is only the pressed set via `set_buttons`.
- `step` returns T-cycles as `u32`; the bus counter is `u64` and wraps.
