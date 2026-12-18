---
tags: [code, bus]
updated: 2026-12-18
---

# bus module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/bus.rs` (472 lines). Hardware:
[[Memory map]].

## Responsibility

`SystemBus<R, S>` owns the work RAM, high RAM, cartridge and every peripheral; implements `cpu::Bus`; advances
the peripherals by one M-cycle on every access; carries interrupt requests from peripherals to the controller.

## Type

```rust
pub(crate) struct SystemBus<R, S> {
    cartridge: Cartridge<R, S>,
    wram: [u8; WRAM_SIZE],   // 8 KiB, or 32 KiB with the `cgb` feature
    hram: [u8; 127],
    interrupts: InterruptController,
    timer: Timer,
    serial: Serial,
    ppu: Ppu,
    dma: Dma,
    apu: Apu,
    joypad: Joypad,
    cgb: CgbRegisters,
    model: Model,
    stall_m_cycles: u32,
    t_cycles: u64,
}
```

Methods: `new(cartridge, sample_rate, model)`, `model()`, `t_cycles() -> u64`, `take_serial_output() -> Option<u8>`,
`cartridge_ram() -> &[u8]`, `set_buttons(Buttons)` (forwards to the joypad and requests the JOYPAD interrupt when
a line fell), and the private `read_dma_source` and `tick_m_cycle`.

## Behaviour

- `ROM_END`, `RAM_START` and `RAM_END` are imported from `cartridge` (single definition); the other region
  constants are local to `bus.rs`.
- `tick_m_cycle` first asks `dma.next_transfer()`; when a byte is due it reads the source with `read_dma_source`
  and writes it into OAM through `ppu.write_oam_dma` (never blocked by the PPU). Then it adds 4 to `t_cycles`
  (wrapping), ticks the cartridge (`cartridge.tick(4)`, which advances the MBC3 real-time clock; a no-op for
  other mappers, [[RTC]]) and calls `timer.tick()`, which returns `TimerEvents { timer_interrupt, div_apu }` (TIMER interrupt in the reload
  cycle; at its start the bus releases a deferred frame sequencer step (`apu.release_deferred_frame_step`), and `div_apu` calls `apu.clock_frame_sequencer(t_cycles, double_speed)`), `serial.tick(4)` (SERIAL on
  transfer end) and `ppu.tick(4)`, which returns `PpuEvents`: `vblank` becomes a VBLANK request and `stat` a
  STAT request on the controller. The order is DMA, cartridge, timer, serial, PPU.
- A write in the PPU register range (0xFF40-0xFF4B, except 0xFF46) calls `ppu.write_register`, which returns
  true when the write itself raised a STAT interrupt (STAT, LYC and LCDC writes); the bus requests STAT then.
- `read_dma_source` reads VRAM through `ppu.read_vram_dma`, i.e. raw, without mode blocking (a Codex review
  finding: DMA from VRAM in mode 3).
- APU registers 0xFF10-0xFF3F (`APU_START..=APU_END`) go to `Apu::read` and `Apu::write` with the current T-cycle
  count; a DIV write that returns true (a DIV-bit-12 falling edge) also steps the frame sequencer
  ([[apu module]]). `advance_apu()` and `take_audio_samples()` forward to the APU for the machine.
- RTC plumbing (M7): `rtc() -> Option<RtcState>`, `set_rtc(state)` and `advance_rtc(seconds)` forward to the
  cartridge for the machine ([[machine module]]).
- Host plumbing for the machine: `set_ppu_render_enabled`, `is_lcd_on`, `take_frame_finished` and
  `take_ready_line` forward to the PPU ([[machine module]]).
- `read_dma_source` maps source addresses: cartridge for ROM and cartridge RAM, VRAM, WRAM, and everything from
  0xE000 upward as the WRAM mirror ([[OAM DMA]]).
- CPU reads and writes of OAM are first checked against `dma.is_active()` (0xFF and ignored) and then against the
  PPU mode (`ppu.read_oam`, `write_oam`; `read_vram` and `write_vram` for VRAM) ([[PPU timing]]).
- Register 0xFF46 is matched before the PPU range and goes to `Dma`; 0xFF00 goes to `Joypad`. Writes to P1
  request the JOYPAD interrupt when a line falls.
- `read`, `write` and `idle` each call `tick_m_cycle` first, then do the access (`idle` does nothing more).
- Address dispatch is one `match` per direction; regions in [[Memory map]]. Unmapped reads return 0xFF
  (`OPEN_BUS`), unmapped writes are ignored. 0xFEA0-0xFEFF reads 0x00.
- `pending_interrupts` and `acknowledge_interrupt` delegate to `InterruptController`.

## Debug read (M9)

`peek(address)` is a read without side effects, for `GameBoy::peek` ([[machine module]]). It does not call
`tick_m_cycle`, so no time passes. VRAM and OAM come from `ppu.read_vram_unblocked` and `ppu.read_oam_unblocked`: the
PPU mode and OAM DMA do not block them. Every other address goes through `read_mapped`, the mapping shared with the
bus `read`; APU registers use `apu.peek`, so they show the state of the last catch-up. `read` itself is `tick_m_cycle`
plus the blocked VRAM, OAM and APU cases plus `read_mapped`.

## Tests

No unit tests of its own; exercised through the blargg, mooneye and joypad tests ([[Test suites]]).

## Known gaps

- PCM (FF76-FF77) is read on the Cgb model only: `read_model_register` returns `apu.peek` for the peek path and `Bus::read` catches the APU up first; the Dmg model reads open bus.
- Mid-line register writes and the other PPU gaps are listed in [[ppu module]].
- Each access happens after its cycle's tick. The passing blargg `mem_timing` and mooneye timer, interrupt and
  OAM DMA ROMs are the evidence that this order is right for the covered cases.

## M11, PR 1: model, banks, two clocks, stall

- `tick_m_cycle` is now `step_oam_dma`, `advance_fixed_clock`, `step_cpu_clocked_peripherals` (timer, serial) and `step_ppu`. `advance_fixed_clock` adds `cgb.units_per_m_cycle()` to `t_cycles` (4 in normal speed, 2 in double speed) and ticks the cartridge with it; `step_ppu` ticks the PPU with the same number. The timer and serial port tick 4 per M-cycle on every access, so in double speed they run twice as fast relative to the fixed clock. The APU follows `t_cycles`, and the frame sequencer follows DIV bit 13 in double speed ([[timer module]]).
- WRAM is `WRAM_BANKS` banks of 4 KiB (2 without the feature, 8 with it). `wram_index` maps an offset in 0xC000-0xDFFF or the echo range: offsets below 4 KiB are bank 0, the rest the bank selected by SVBK (0 selects 1). The same mapping serves CPU access, echo RAM, `peek` and the OAM DMA source. VRAM banking is in the PPU ([[ppu module]]).
- Unmatched addresses go to `read_model_register` and `write_model_register`: FF4F to the PPU's VBK, FF51-FF55 to `Hdma`, FF68-FF6C to the PPU's palettes and OPRI and everything else to `CgbRegisters` ([[cgb module]]), all only when `model.is_cgb()`; on Dmg they stay open bus.
- `step_ppu` forwards the PPU's new `hblank` event to `Hdma::hblank_started` unless the CPU is halted: the CPU tells the bus through `Bus::set_halted` when HALT is entered and left, so the flag is the CPU state at the M-cycle of the HBlank. `begin_step`, called by `GameBoy::step`, starts a pending HBlank block, and a pending block counts as stalled (`Hdma::is_busy`), so `run_until` calls `stop` once, after the copy. A write to FF55 passes `Ppu::is_hblank()` so a transfer started in HBlank or with the LCD off copies one block at once.
- `switch_speed()` (the `cpu::Bus` method used by STOP) returns false unless the model is Cgb, no selected button is held ([[joypad module]]) and KEY1 is armed. Otherwise `perform_speed_switch` clears the upper counter bits (`Timer::clear_high_counter_bits`), runs one M-cycle, toggles the speed and clears the arm bit, flips the APU's `frame_sequencer_lag` when the new speed is double, clears the lower counter bits (`Timer::clear_low_counter_bits`), switches the timer's frame-sequencer bit and sets `stall_m_cycles` to `SPEED_SWITCH_PAUSE_M_CYCLES` (0x8000 M-cycles of the new speed, both directions; [[CGB speed switch]]). A falling edge of the frame sequencer bit found by the upper clear steps the sequencer at once; the lower clear never touches that bit.
- `is_stalled()` and `step_stall()`: `GameBoy::step` calls `step_stall` instead of a CPU step while `is_stalled()` ([[machine module]]). There are two kinds. The speed switch stall (the `else` branch of `step_stall`) runs a normal `tick_m_cycle`, and every stalled M-cycle then decrements the counter (`step_ppu` queues no HDMA block while the counter is above 0, like while halted; `begin_step` starts a block queued before the pause and `step_stall` runs the DMA stall while the HDMA is busy, and every stalled M-cycle, copying or not, decrements the pause counter, so the block is copied in parallel with the pause), so the timer, serial port, OAM DMA, PPU and APU keep running and only the CPU waits. The CGB DMA stall (`step_dma_stall`, PR 2) is the same normal `tick_m_cycle`; it also moves `units_per_m_cycle / 2` bytes of the current block (2 in normal speed, 1 in double speed) from `read_hdma_source` (ROM, cartridge RAM, WRAM, else 0xFF) into VRAM through the blocking `Ppu::write_vram`, after one handshake M-cycle ([[hdma module]], [[CGB DMA]]).

## DMG compatibility mode (follow-up to M11)

- `SystemBus::new` computes `ColorMode` from the model and the header ([[model module]]) and keeps it; `is_compatibility_mode()` is what `GameBoy::is_compatibility_mode()` returns ([[machine module]]). The PPU gets the mode, `CgbRegisters::new(locked)` is locked in the compatibility mode, and the serial port is built from the Dmg `ModelSpec` values there (SC reads 0x7E).
- `read_model_register` and `write_model_register` dispatch HDMA1-5 only in the Color mode; in the compatibility mode they read 0xFF and ignore writes, so no HDMA starts. VBK goes to the PPU, which keeps bank 0 and reads 0xFE; the palette index and data registers go to the PPU too ([[ppu module]]).

## Save states (feature `save-state`)

`bus/state.rs` holds `SystemBus::parts` (the borrowed state for `save_state`), `is_valid_parts` (the bus-level rules: stall length,
halted flag equal to the CPU mode, DIV-APU mask equal to the speed, the Color registers and CGB DMA idle where the mode has none,
the APU no further than 65 536 T-cycles behind the bus clock (always 0 for a machine that is driven through the public API, because `step` catches the APU up; the bound only limits the catch-up loop of a hostile file), and every module's own `is_valid`), `restore_parts` and the byte runs
HRAM, WRAM, VRAM and cartridge RAM (`bulk_sections`, `restore_bulk`). See [[state module]].
