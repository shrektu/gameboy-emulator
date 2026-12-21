---
tags: [code, machine, api]
updated: 2026-12-18
---

# machine module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/machine.rs` (197 lines).

## Responsibility

`GameBoy` is the public entry point: it owns the `Cpu` and the `SystemBus` and exposes the host API.

## Types and functions

```rust
pub struct GameBoy<R, S> { cpu: Cpu, bus: SystemBus<R, S>, frame_cycles: u32 }

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> GameBoy<R, S> {
    pub fn new(rom: R, ram: S, sample_rate: u32) -> Result<GameBoy<R, S>, CartridgeError>;
    pub fn with_model(rom: R, ram: S, sample_rate: u32, model: Model) -> Result<GameBoy<R, S>, CartridgeError>;
    pub fn model(&self) -> Model;
    pub fn step(&mut self) -> u32;
    pub fn run_frame<V: VideoSink, A: AudioSink>(&mut self, video: &mut V, audio: &mut A) -> u32;
    pub fn skip_frame<A: AudioSink>(&mut self, audio: &mut A) -> u32;
    pub fn run_until<V: VideoSink, A: AudioSink, F: FnMut(CpuSnapshot) -> bool>(&mut self, video: &mut V, audio: &mut A, stop: F) -> RunOutcome;
    pub fn cpu_state(&self) -> CpuSnapshot;
    pub fn peek(&self, address: u16) -> u8;
    pub fn vram_byte(&self, bank: u8, offset: u16) -> u8;
    pub fn background_palette_ram(&self) -> [u8; PALETTE_RAM_BYTES];
    pub fn object_palette_ram(&self) -> [u8; PALETTE_RAM_BYTES];
    pub fn take_serial_output(&mut self) -> Option<u8>;
    pub fn cartridge_ram(&self) -> &[u8];
    pub fn set_buttons(&mut self, pressed: Buttons);
    pub fn rtc(&self) -> Option<RtcState>;
    pub fn set_rtc(&mut self, state: RtcState);
    pub fn advance_rtc(&mut self, seconds: u64);
}
```

- `new` builds a `Cartridge` (header validation, RAM size check, see [[cartridge module]]), then `Model::from_header` (Cgb only when the `cgb` feature is on and header byte 0x0143 has bit 7 set, otherwise Dmg) and `Cpu::new(model.spec())`.
  When the model data says a zero header checksum clears the carries (`checksum_zero_clears_carries`, Dmg only) and the
  header checksum byte (0x014D, kept by `CartridgeHeader`) is 0x00, it sets the CPU flags to `Flags::ZERO`
  (F = 0x80); otherwise F stays as the model's boot value (0xB0 on Dmg, 0x80 on Cgb). The CPU itself never sees the cartridge. Then `SystemBus::new`. The machine
  starts in the post-boot state ([[ADR-0007 Post-boot state instead of a boot ROM]]).
- `step` runs one stalled M-cycle while the bus has a stall pending, otherwise one CPU step (one instruction, one interrupt dispatch, or one read cycle while halted, or one idle cycle while locked)
  and returns the number of T-cycles it took, computed as the difference of the bus T-cycle counter before and
  after (`wrapping_sub`, cast to `u32`).
- `run_frame(&mut video, &mut audio) -> u32` emulates until the next VBlank entry and returns the T-cycles spent. With the LCD
  off it runs at least 70,224 T-cycles (`T_CYCLES_PER_FRAME`) instead. Each finished scanline goes to
  `VideoSink::line`. A line left pending by an earlier `step` is delivered first; the PPU clears a pending line
  on VBlank entry. The internal `run_frame_inner` takes an optional sink.
- `new(rom, ram, sample_rate)` passes the sample rate to the APU mixer, which clamps it to 8,000-192,000 Hz
  ([[audio module]]).
- `step` ends with `bus.advance_apu()`, so the APU never lags the bus clock between calls (a saved state always meets the lag bound of `Apu::is_valid`; found by a review with a `ldh (DIV),a` loop under bare `step`). Inside a frame call the machine hands the APU's buffered
  frames to the `AudioSink` (`deliver_audio`) after every step and once at the end of the frame. Samples produced by
  plain `step` calls reach the sink at the next `run_frame` or `skip_frame`, as far as the 512-frame buffer holds them; further samples are dropped ([[apu module]]).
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

## Debug API (M9)

Types in `src/debug.rs`, re-exported from the crate root: `CpuSnapshot { af, bc, de, hl, sp, pc, ime, mode }`,
`CpuMode { Running, Halted, Locked }` and `RunOutcome { cycles, frame_finished, stopped }`.

- `cpu_state()` returns the registers, `ime` and the mode ([[cpu module]]).
- `peek(address)` reads the memory map with no side effects: no time passes and no register changes ([[bus module]]).
- `vram_byte(bank, offset)` (M11, PR 4) reads one byte of an 8 KiB VRAM bank whatever VBK selects (0xFF for an offset beyond 0x1FFF); `background_palette_ram()` and `object_palette_ram()` return the 64 bytes behind BCPD and OCPD. All three are read only, ignore the PPU blocking and exist for the debugger's snapshot ([[gb-desktop debugger overview]]). On the Dmg model and without the `cgb` feature bank 1 reads as bank 0 and the palette RAM is all zero. `PALETTE_RAM_BYTES` (64) is exported from the crate root.
- `run_until(video, audio, stop)` shares `run_frame_inner` with `run_frame` and `skip_frame`. After every CPU step,
  including the idle steps of a halted CPU, it calls `stop(CpuSnapshot)`, so the callback checks `mode` itself. It
  returns when the callback says stop (`stopped`) or the frame ends (`frame_finished`); `cycles` counts the T-cycles
  of this call. A later call continues the same frame. When the stop and the end of the frame fall on the same step
  both flags are set.
- `frame_cycles` is the length of the unfinished frame. It is added to on every step and reset in `take_frame_end`, the private helper that decides whether the frame has ended (the PPU's frame flag with the LCD on, 70,224 T-cycles of `frame_cycles` with it off). With
  the LCD off a frame ends at 70,224 T-cycles of `frame_cycles`, so stopping and resuming does not change emulation;
  before it, a stopped LCD-off frame ran a full 70,224 cycles after each resume. For callers that never stop early
  the behaviour is the same as before.
- `step` stays a low-level call for tests: it does not deliver lines and is not meant to be mixed into a frame driven
  by `run_until`.

## Generics

`R` holds the ROM and `S` the cartridge RAM. Desktop and browser pass `Vec<u8>`; the handheld passes a
`&'static [u8]` mapped from flash and a static RAM buffer. The core never copies a ROM. The caller must size
`S` from `CartridgeHeader::parse(&rom)?.ram_size()`.

## Audio (M6)

Nothing for audio: the sink and the sample rate exist since M6.

## Tests

Driven through `GameBoy` by `tests/blargg.rs`, `tests/mooneye.rs`, `tests/joypad.rs` and `tests/screenshots.rs`
(which uses `run_frame` and `skip_frame`) and, for the debug API, `tests/debug_api.rs` ([[Test suites]]).

## Known gaps

- No audio sink, no save-state API. Input is only the pressed set via `set_buttons`.
- `step` returns T-cycles as `u32`; the bus counter is `u64` and wraps.

## M11, PR 1

- `with_model` builds the machine with a forced model; `new` is `with_model` with the model chosen from the header. `model()` returns it ([[model module]]).
- `step` and the value it returns are in 4.194304 MHz units in both speeds, because the bus counts the fixed clock. `T_CYCLES_PER_FRAME` (70,224) therefore stays the frame length, also for the LCD-off frame, in double speed.
- `step` first calls `bus.begin_step()`, which starts a pending HBlank block ([[CGB DMA]]). A stall (the CGB speed switch pause, [[CGB speed switch]], and a CGB DMA block, [[hdma module]]) makes `step` run one stalled bus M-cycle instead of a CPU step, so `run_frame_inner` delivers lines, audio and the frame end during it. `run_until` calls `stop` only when no stall is pending, i.e. after the step that ends the stall (the CPU state does not change during it, so a breakpoint at the next PC would otherwise fire on every stalled cycle); a frame end inside a stall still ends the frame.

Known gaps added: with the feature on, a Dmg-model machine still allocates the CGB-sized RAM. (The DMG compatibility mode was added afterwards: `Model::Cgb` on a monochrome ROM runs in it; `is_compatibility_mode()` is the read-only public call that says so, and the desktop debugger uses it; see [[bus module]].)

## Save states (feature `save-state`)

`machine/state.rs` adds `GameBoy::save_state(&self, out) -> Result<usize, StateError>` and
`GameBoy::load_state(&mut self, data) -> Result<(), StateError>` and `GameBoy::check_state(&self, data) -> Result<(), StateError>` (the same validation, no change to the machine). The CPU and `frame_cycles` are part of the state; the rest comes
from `SystemBus::parts` and goes back through `SystemBus::restore_parts` and `restore_bulk`. See [[state module]].
