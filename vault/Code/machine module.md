---
tags: [code, machine, api]
updated: 2026-12-15
---

# machine module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/machine.rs` (44 lines).

## Responsibility

`GameBoy` is the public entry point: it owns the `Cpu` and the `SystemBus` and exposes the host API.

## Types and functions

```rust
pub struct GameBoy<R, S> { cpu: Cpu, bus: SystemBus<R, S> }

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> GameBoy<R, S> {
    pub fn new(rom: R, ram: S) -> Result<GameBoy<R, S>, CartridgeError>;
    pub fn step(&mut self) -> u32;
    pub fn take_serial_output(&mut self) -> Option<u8>;
    pub fn cartridge_ram(&self) -> &[u8];
    pub fn set_buttons(&mut self, pressed: Buttons);
}
```

- `new` builds a `Cartridge` (header validation, RAM size check, see [[cartridge module]]), then `Cpu::new_dmg()`.
  When the header checksum byte (0x014D, kept by `CartridgeHeader`) is 0x00 it sets the CPU flags to `Flags::ZERO`
  (F = 0x80); otherwise F stays 0xB0. The CPU itself never sees the cartridge. Then `SystemBus::new`. The machine
  starts in the post-boot state ([[ADR-0007 Post-boot state instead of a boot ROM]]).
- `step` runs one CPU step (one instruction, one interrupt dispatch, or one idle cycle while halted or locked)
  and returns the number of T-cycles it took, computed as the difference of the bus T-cycle counter before and
  after (`wrapping_sub`, cast to `u32`).
- `take_serial_output` returns the pending serial byte once ([[serial module]]). The slot is single: the host
  drains it after every `step`.
- `set_buttons(pressed: Buttons)` replaces the pressed set; the JOYPAD interrupt follows the line-edge rule
  ([[joypad module]], [[Joypad]]).
- `cartridge_ram` returns the first `ram_size` bytes of the RAM buffer, for saving a battery RAM.

## Generics

`R` holds the ROM and `S` the cartridge RAM. Desktop and browser pass `Vec<u8>`; the handheld passes a
`&'static [u8]` mapped from flash and a static RAM buffer. The core never copies a ROM. The caller must size
`S` from `CartridgeHeader::parse(&rom)?.ram_size()`.

## Planned (not in code)

`run_frame` (emulate to the next VBlank, hand lines to a `VideoSink`, samples to an `AudioSink`), a
run-without-rendering mode, fixed integer audio sample rate ([[ADR-0005 No framebuffer in the core]]).

## Tests

Driven through `GameBoy` by `tests/blargg.rs`, `tests/mooneye.rs` and `tests/joypad.rs` ([[Test suites]]).

## Known gaps

- No `run_frame`, no save-state API. Input is only the pressed set via `set_buttons`.
- `step` returns T-cycles as `u32`; the bus counter is `u64` and wraps.
