---
tags: [code, model, cgb]
updated: 2026-12-18
---

# model module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/model.rs` (121 lines). Decision:
[[ADR-0013 Console model as runtime data behind a cargo feature]].

## Responsibility

Say which console the core emulates and hold every value that differs between consoles, so that a new model is one
`Model` variant and one `ModelSpec` constant.

## Types

```rust
pub enum Model { Dmg, #[cfg(feature = "cgb")] Cgb }
pub(crate) struct ModelSpec {
    cgb_mode, boot_af, checksum_zero_clears_carries, boot_bc, boot_de, boot_hl,
    monochrome_cart_de, monochrome_cart_hl, timer_counter, serial_control, serial_fast_clock, dma_register,
    sound: SoundQuirks,
}
#[derive(Copy, Clone)]
pub(crate) struct SoundQuirks { length_follows_power: bool, wave_access_window: bool }
pub(crate) enum ColorMode { Monochrome, Compatibility, Color }
pub(crate) const WRAM_BANKS: usize; // 2, or 8 with the feature
pub(crate) const VRAM_BANKS: usize; // 1, or 2 with the feature
pub(crate) const CRAM_BYTES: usize; // 1, or 64 with the feature (one colour palette memory)
```

- `Model` is public and re-exported from `lib.rs`. `Model::spec()` returns the `ModelSpec` constant, `Model::is_cgb()` is
  `spec().cgb_mode` and so constant false without the feature.
- `Model::from_header(header)` returns `Cgb` when `CartridgeHeader::supports_cgb()` and the feature is on, otherwise `Dmg`
  (through the `CGB_CARTRIDGE_MODEL: Model` constant, which is `Cgb` with the feature and `Dmg` without; `cfg` attributes are only on it and its twin, the variant, `CGB_SPEC` and its arm in `spec()`, and the two size constants use `cfg!`).
- Values: Dmg AF 0x01B0, BC 0x0013, DE 0x00D8, HL 0x014D, checksum rule on, DIV counter 0xABCC, SC 0x00 without fast clock, DMA 0xFF.
  Cgb (a CGB running a CGB game, Pan Docs power-up sequence) AF 0x1180, BC 0x0000, DE 0xFF56, HL 0x000D, checksum rule off, DIV counter
  0x2674 (the only value for which mooneye `boot_div-cgbABCDE` passes, found by running the ROM; `boot_div-cgb0` would need 0x2880 and is not modelled), SC 0x03 with fast clock, DMA 0x00.
- `monochrome_cart_de` and `monochrome_cart_hl` are the DE and HL a cartridge without the CGB flag sees: the Dmg values for the Dmg model and DE 0x0008, HL 0x007C for the Cgb model (what a Color shows a monochrome game; mooneye `boot_regs-cgb` passes). `Cpu::new(spec, color_cart)` picks the pair by `CartridgeHeader::supports_cgb`; nothing else of the compatibility mode exists.

- `SoundQuirks` (APU differences as data): Dmg `length_follows_power: false, wave_access_window: true`; Cgb `true, false`. `SystemBus::new` passes `spec.sound` to `Apu::new` ([[apu module]], [[APU]]).

- `Model::color_mode(header)` returns `Monochrome` for the Dmg model (and so always without the feature), `Compatibility` for the Cgb model with a header whose CGB flag is clear, and `Color` for the Cgb model with the flag. The mode is data of the machine, fixed at power-up; `ColorMode` has `cfg_attr(not(feature = "cgb"), allow(dead_code))` because two variants are never built without the feature. The bus holds it ([[bus module]]) and gives it to the PPU ([[ppu module]]); in `Compatibility` the CGB registers are locked ([[cgb module]]) and the serial port takes the Dmg values (SC 0x00, no fast clock; `boot_hwio-C` reads 0x7E).

## Consumers

`Cpu::new` ([[cpu module]]), `Timer::new`, `Serial::new` and `Dma::new` ([[timer module]], [[serial module]], [[dma module]]) take their
initial values from the spec; the bus holds the `Model` and asks `is_cgb()` before a CGB register ([[bus module]]).

## Known gaps

- The compatibility mode is the Color model's PPU timing with the DMG picture; the AGE `ncm` ROMs and `vblank_stat_intr-C` fail ([[Test results]]). A scan of every start line and dot of the PPU (4-dot steps) found no phase for which `vblank_stat_intr-C` passes.
- The I/O registers `boot_hwio-C` reads are modelled for the compatibility mode (SC 0x7E, KEY1, RP, SVBK, FF74 and OPRI reading 0xFF, BCPS 0xC8, OCPS 0xD0, OCPD 0xFF).
- Other post-boot I/O values (PPU, APU) are the DMG ones.
