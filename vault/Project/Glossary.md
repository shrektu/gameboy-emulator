---
tags: [project, glossary]
updated: 2026-12-17
---

# Glossary

Part of [[Home]]. Terms as used in this project. Entries marked (derived) are computed from constants in the
code.

- **DMG**: the original Game Boy hardware generation; the first target of the project ([[Goals]]).
- **CGB**: Game Boy Color; in scope as milestone M11, behind a cargo feature ([[Roadmap]]).
- **SM83**: the CPU core of the Game Boy; the instruction set tested by the SingleStepTests `sm83` vectors
  ([[SM83 CPU]], [[cpu module]]).
- **T-cycle** (dot): one tick of the 4.194304 MHz clock; the unit of time in the core
  ([[gb-core overview]]).
- **M-cycle**: one machine cycle, 4 T-cycles. Every `read`, `write` and `idle` of the `Bus` trait is one
  M-cycle ([[bus module]]).
- **Bus** (trait): `cpu::Bus`, the interface the CPU uses to touch memory, spend idle cycles and see
  interrupts ([[cpu module]]).
- **SystemBus**: the concrete bus that owns RAM and the peripherals ([[bus module]]).
- **MBC**: memory bank controller, the mapper chip on a cartridge that switches ROM and RAM banks
  ([[MBC1]], [[cartridge module]]).
- **MBC1**: the first mapper ([[MBC1]]); MBC2, MBC3 and MBC5 followed in M7 ([[MBC2]], [[MBC3]], [[MBC5]]).
- **RTC**: the real-time clock of MBC3 timer cartridges; counts emulated time in the core ([[RTC]]).
- **Latch (RTC)**: writing 0x00 then 0x01 to 0x6000-0x7FFF copies the live clock into the readable registers.
- **MBC30**: the large MBC3 variant (more than 2 MiB ROM or 32 KiB RAM) detected by size ([[MBC3]]).
- **BGB footer**: the 48-byte clock record BGB and VBA-M append to a `.sav` ([[ADR-0011 RTC on emulated time and BGB footer saves]]).
- **ROM only**: a cartridge with no mapper.
- **PPU**: pixel processing unit, the video hardware ([[PPU timing]], [[ppu module]]).
- **APU**: audio processing unit; four channels plus a mixer, implemented in M6 ([[APU]], [[apu module]]).
- **Frame sequencer**: the 512 Hz, 8-step sequencer that clocks length, sweep and envelope; driven by the DIV bit-12 falling edge ([[APU]]).
- **Sample rate**: the integer rate given to `GameBoy::new`, clamped to 8,000-192,000 Hz ([[audio module]]).
- **Catch-up model**: the APU runs lazily to the current T-cycle on register access and at frame boundaries ([[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]).
- **LCDC**: LCD control register at 0xFF40; bit 7 turns the LCD on.
- **LY**: the current scanline register at 0xFF44; counts 0 to 153.
- **LYC**: the LY compare register at 0xFF45; the comparison is implemented since M3 ([[PPU timing]]).
- **STAT**: LCD status register at 0xFF41; its mode bits and interrupt sources are implemented since M3 ([[PPU timing]]).
- **OAM**: object attribute memory, 160 bytes at 0xFE00 to 0xFE9F, holds sprite data.
- **OAM DMA**: the transfer started by a write to 0xFF46 that copies 160 bytes into OAM, one per M-cycle, and blocks OAM access meanwhile ([[OAM DMA]], [[dma module]]).
- **P1**: the joypad register at 0xFF00 ([[Joypad]]).
- **Buttons**: the public bitflags type for the pressed set, passed to `GameBoy::set_buttons`.
- **Reload cycle**: the M-cycle after a TIMA overflow in which TMA is loaded into TIMA and the TIMER interrupt is requested ([[Timer]]).
- **Opcode fetch sampling**: the CPU samples pending interrupts during the opcode fetch cycle, after its tick ([[SM83 CPU]]).
- **mooneye-gb**: the reference emulator by the author of the mooneye tests; GPL-3.0, used only as a behaviour reference for the M2 timer, dispatch and OAM DMA; no code taken ([[Licence hygiene]]).
- **VRAM**: video RAM, 8 KiB at 0x8000 to 0x9FFF.
- **WRAM**, **HRAM**: work RAM (8 KiB at 0xC000) and high RAM (127 bytes at 0xFF80 to 0xFFFE) ([[Memory map]]).
- **Echo RAM**: the mirror of WRAM at 0xE000 to 0xFDFF.
- **Open bus**: the value read from an address nothing drives; the code returns 0xFF.
- **IF / IE**: interrupt flag (0xFF0F) and interrupt enable (0xFFFF) registers ([[Interrupts]]).
- **IME**: interrupt master enable, the CPU-internal flag that gates interrupt dispatch.
- **EI delay**: `EI` sets IME only after the instruction that follows it ([[SM83 CPU]]).
- **HALT**: instruction that stops the CPU until an interrupt is pending.
- **HALT bug**: when HALT runs with IME off and an interrupt already pending, the CPU does not halt and the
  next opcode byte is read twice (the PC fails to increment once) ([[SM83 CPU]]).
- **STOP**: instruction 0x10; in this core modelled like HALT after consuming one extra byte, without a DIV reset.
- **Cancelled dispatch**: an interrupt dispatch whose PC push overwrote IE and left nothing pending; the CPU jumps to 0x0000 (`CANCELLED_DISPATCH_VECTOR`) ([[SM83 CPU]]).
- **VBlank**: the period of lines 144 to 153 when nothing is drawn; its interrupt is raised when LY becomes
  144 ([[PPU timing]]).
- **DIV / TIMA / TMA / TAC**: the timer registers at 0xFF04 to 0xFF07 ([[Timer]]).
- **Falling-edge rule**: TIMA increments when the selected bit of the internal counter ANDed with the enable
  bit goes from 1 to 0, so DIV and TAC writes can cause increments.
- **SB / SC**: serial data and serial control registers at 0xFF01 and 0xFF02 ([[Serial port]]).
- **Post-boot state**: register and I/O values after the boot ROM finished; the core starts in this state
  ([[ADR-0007 Post-boot state instead of a boot ROM]]).
- **Scanline sink**: the `VideoSink` (public in the `video` module since M3) that receives each finished line ([[ADR-0005 No framebuffer in the core]]).
- **Dot**: one PPU clock tick, equal to one T-cycle on DMG ([[PPU timing]]).
- **Mode 0 to 3**: HBlank, VBlank, OAM scan and drawing; the values in STAT bits 1-0.
- **STAT line**: the OR of the enabled STAT sources; the interrupt fires only on its rising edge ([[PPU timing]]).
- **Window line counter**: the window's internal row counter, advanced on each line where the window is visible ([[PPU rendering]]).
- **Frame** (derived): 154 lines x 456 T-cycles = 70,224 T-cycles.
- **SingleStepTests**: JSON vectors per opcode with a per-M-cycle bus trace ([[Test suites]]).
- **blargg**, **mooneye**, **acid2**: families of test ROMs ([[Test suites]]).
- **HAL**: hardware abstraction layer of an MCU (embassy-rp, embassy-stm32).
- **Embassy**: async embedded framework used for the firmware plan ([[Toolchain and crates]]).
- **RP2350 / RP2040 / STM32H7**: candidate microcontrollers ([[MCU performance]]).
- **Host**: a program around the core that provides picture, sound, input and storage: the desktop app, the browser page, later the handheld ([[gb-host overview]]).
- **AudioWorklet**: browser code that runs on the audio thread and fills the sound output ([[gb-web audio-processor module]]).
- **Underrun**: the audio output asks for samples and the queue is empty, heard as a gap ([[gb-web audio module]]).
- **COOP / COEP**: HTTP response headers that a page needs before it may use `SharedArrayBuffer` ([[ADR-0012 Browser pacing audio transport and saves]]).
- **IndexedDB**: the browser's built-in database; holds the battery saves of the page ([[gb-web storage module]]).
- **ADR**: architecture decision record, the notes under Decisions.
