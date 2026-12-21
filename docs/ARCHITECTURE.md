# Architecture

Status: approved on 2026-12-14. `crates/gb-core`, `crates/gb-host`, `apps/gb-desktop` and `apps/gb-web` exist;
the desktop debugger window with its graphics viewer exists, `firmware/` and `hardware/` are planned.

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
crates/gb-host         code shared by the desktop and browser hosts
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
| `machine` | `GameBoy`, the only public entry point: construction, `run_frame`, `run_until`, `cpu_state`, `peek`, `step`, input, save RAM, and with the `save-state` feature `save_state` and `load_state` |
| `cpu` | SM83 interpreter, generic over a `Bus` trait (`read`, `write`, `idle`, pending interrupts); knows nothing else |
| `bus` | memory map and I/O register dispatch; owns the peripherals; implements `cpu::Bus` |
| `cartridge` | header parsing and mappers (ROM only, MBC1, MBC2, MBC3 with RTC, MBC5) |
| `ppu` | LCD mode state machine, scanline renderer, STAT and VBlank interrupts |
| `apu` | four sound channels, frame sequencer, integer downsampling to the host sample rate |
| `timer` | DIV and TIMA with the falling-edge behaviour of the hardware |
| `joypad` | P1 register and button state |
| `serial` | serial port (SB, SC) and the link port: bytes exchanged with a second console through the host, see "Link cable" below |
| `interrupts` | IF and IE |
| `model` | `Model` (`Dmg`, and `Cgb` behind the `cgb` feature) and `ModelSpec`, the per-model data: boot register values, initial timer counter, serial control and fast clock, DMA register |
| `cgb` | CGB-only registers: KEY1 and the speed state, SVBK, RP and the plain registers FF72 to FF75 |
| `dma` | OAM DMA transfer: start delay, one byte per M-cycle, OAM blocked while active |
| `video` | pixel type (`u16`, RGB555), DMG palettes, conversions to RGBA8888 and RGB565 |
| `state` | `save-state` feature only: `StateError`, the file header, the CRC-32, and the `Parts` that `serde` and `postcard` write; every module that holds run-time state derives `Serialize` and `Deserialize` and has one `is_valid` function that rejects values the machine cannot hold |

### Host API

- `GameBoy<R, S>` is generic over its storage: `R: Deref<Target = [u8]>` holds the ROM and
  `S: DerefMut<Target = [u8]>` holds the cartridge RAM. Desktop and browser pass `Vec<u8>`; the handheld
  passes `&'static [u8]` mapped from flash and a static RAM buffer. The core never copies a ROM.
- `GameBoy::new(rom, ram, sample_rate)` fixes the audio sample rate at construction, clamped to `gb_core::audio::MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE` (8 000–192 000 Hz).
- `GameBoy::new` picks `Model::Cgb` when header byte 0x0143 has bit 7 set (`CartridgeHeader::supports_cgb`) and the `cgb` cargo feature is on, otherwise `Model::Dmg`. `GameBoy::with_model(rom, ram, sample_rate, model)` forces a model and `model()` returns it. `is_compatibility_mode()` says whether the machine runs a cartridge without the CGB flag on the Cgb model (below). The feature is off by default; the desktop and browser hosts enable it.
- `run_frame(&mut video, &mut audio)` emulates until the next VBlank. It hands each finished scanline to a `VideoSink`
  (`line(y, &[u16; 160])`) and batches of stereo `i16` samples to an `AudioSink` (`samples(&[[i16; 2]])`). `NullAudio`
  drops samples. The core holds no framebuffer: a host that needs one builds it in its sink, and the handheld
  streams lines straight to the LCD.
- A frame can be run without rendering via `skip_frame(&mut audio)`. Timing and interrupts stay exact and no pixel work
  is done. This is how a slow host skips frames. With the LCD off, `run_frame` (and `skip_frame`) returns
  after one frame's worth of T-cycles (70 224).
- `step` runs one instruction. It is a low-level call for tests: it does not deliver lines and must not be mixed into a
  frame driven by `run_until`. Samples produced by plain `step` calls stay in the core's fixed 512-frame buffer and are
  handed over at the next frame call (dropped if it fills).
- Debug API, used by the desktop debugger. `cpu_state() -> CpuSnapshot` returns the registers, `ime` and the CPU mode
  (`Running`, `Halted`, `Locked`). `peek(address) -> u8` reads the memory map without side effects: no time passes,
  VRAM and OAM are returned even while the PPU blocks them or OAM DMA is active, and APU registers show the state of
  the last catch-up. `run_until(&mut video, &mut audio, stop) -> RunOutcome` runs like `run_frame` and calls
  `stop(CpuSnapshot)` after every CPU step, including the idle steps of a halted CPU, so the callback checks `mode`
  itself. It returns when the callback says stop (`stopped`) or the frame ends (`frame_finished`), with the cycles run
  in this call. A later call continues the same frame; `frame_cycles` carries the length of an unfinished frame while
  the LCD is off, so stopping does not change emulation. Three more read-only calls show what `peek` cannot: `vram_byte(bank, offset)` reads one byte of an 8 KiB VRAM bank whatever VBK selects (offset 0 to 0x1FFF, 0xFF beyond), and `background_palette_ram()` and `object_palette_ram()` return the 64 bytes behind BCPD and OCPD (`PALETTE_RAM_BYTES`). They change nothing and ignore the PPU blocking. On the Dmg model, and without the `cgb` feature, bank 1 reads as bank 0 and the palette RAM is all zero.
- Cartridge clock: `rtc() -> Option<RtcState>`, `set_rtc(RtcState)` and `advance_rtc(seconds)`; `RtcState` holds the current and latched registers and the sub-second counter (`registers` / `from_registers` convert to the five RTC registers). The clock runs on emulated time: the bus ticks the cartridge every M-cycle and the RTC counts 32 768 Hz (one step per 128 T-cycles). Wall-clock time that passes while the emulator is not running (closed, paused) is the host's job via `advance_rtc`; the core never reads a clock.

### Console models

- The `cgb` cargo feature (off by default) compiles the Game Boy Color machine base in. Without it the core has the
  memory size, speed and behaviour of the DMG-only core. `Model` is runtime data: a new console is one `Model` variant
  plus one `ModelSpec` constant.
- Model differences live in three places: `ModelSpec` (values read at construction: CPU boot registers, whether a zero
  header checksum clears the carry flags, initial DIV counter, SC value and fast clock, DMA register, and the `SoundQuirks` flag set of the APU),
  `Model::is_cgb()` (constant false without the feature; the bus asks it before it dispatches a CGB register) and
  `Model::color_mode(header)` (the PPU is built with the resulting `ColorMode`) and the array sizes `WRAM_BANKS`, `VRAM_BANKS` and `CRAM_BYTES` in `model`. `#[cfg(feature = "cgb")]` appears only on the `Cgb` variant, `CGB_SPEC`, its arm in
  `spec()` and `CGB_CARTRIDGE_MODEL` (which has a `cfg(not)` twin set to `Dmg`); the three size constants use `cfg!(...)`.
- RAM of `GameBoy<&[u8], &mut [u8]>` (`size_of`): 19 488 bytes without the feature (8 KiB WRAM, 8 KiB VRAM), 52 376 bytes
  with it (32 KiB WRAM in eight banks, 16 KiB VRAM in two, 128 bytes of colour palettes). A Dmg-model machine built with the
  feature still has the larger arrays.
- The desktop and browser hosts build `gb-core` with the feature, so `GameBoy::new` starts a `.gbc` cartridge on the Cgb
  model in colour and a DMG cartridge on the Dmg model in grey. Both hosts have an option, off by default, that starts the
  next monochrome cartridge on the Cgb model instead (desktop: Emulation menu, "Monochrome games in colour"; browser: a
  checkbox kept in `localStorage`); the running game is not restarted. Cargo unifies features across the workspace: a workspace
  build always has the feature on, so the DMG-only build is checked with `-p gb-core` (CI does).
- Colour picture (Cgb model only). The PPU keeps two 64-byte palette memories behind BCPS/BCPD (FF68/FF69) and OCPS/OCPD
  (FF6A/FF6B): index register with auto-increment, data bytes in the `Pixel` layout (RGB555, no colour correction), writes and
  reads blocked while the PPU is in mode 3 (a blocked write still advances the index). A background or window tile takes its
  palette, tile bank, flips and priority from the attribute byte in VRAM bank 1 at the same map address; an object takes
  palette 0-7 and the tile bank from OAM bits 0-3 and ignores the DMG palette bit. OPRI (FF6C bit 0, read only after boot: writes are ignored) is 0 for a CGB
  cartridge: objects are ordered by OAM index only (1 gives the DMG order by X). An object pixel is hidden by the background
  when the background colour is not 0, LCDC bit 0 is set and the tile attribute or the OAM attribute asks for priority; with
  LCDC bit 0 clear objects are always on top and the window stays visible. The renderer stays a scanline renderer;
  `render_scanline` takes the colour path (`render_cgb`) once per line when the machine is in the Color mode, so the DMG loops are unchanged.
- DMG compatibility mode (Cgb model with a cartridge whose header 0x0143 bit 7 is clear). `Model::color_mode(header)` returns
  `ColorMode::{Monochrome, Compatibility, Color}`; the bus fixes it at construction and builds the PPU, the CGB registers and
  the serial port from it, so it never changes at run time. The picture is the DMG renderer with a different colour lookup:
  once per line `render_scanline` builds three four-entry tables from BGP, OBP0 and OBP1 and from the palette memories
  (background palette 0, object palette 0 or 1 by OAM bit 4) instead of the grey `DMG_SHADES`; tile attributes, VRAM bank 1
  and the OAM CGB bits are not read, object priority is by X, LCDC bit 0 acts as on the DMG and blanks to colour 0 of
  background palette 0. The palette memories start with the default compatibility palettes (`ppu/compat_palettes.rs`, one
  constant, RGB555; background white, light green, blue, black; both object palettes white, light red, dark red, black),
  BCPS 0xC8 and OCPS 0xD0. There is no per-title palette table. Colour-only registers are locked: KEY1, RP, SVBK and FF74
  read 0xFF and ignore writes (no speed switch, no WRAM banking), HDMA1-5 read 0xFF, VBK reads 0xFE and keeps bank 0, BCPD
  and OCPD read 0xFF and ignore writes (the index registers still work), OPRI reads 0xFF, SC reads like the DMG (0x7E, no fast
  clock). FF72, FF73, FF75 and PCM12/PCM34 stay readable. Mooneye `boot_hwio-C` and `unused_hwio-C` pass; the PPU timing is the
  same as in the Color mode, and the AGE `ncm` ROMs that check it do not pass.
- CGB DMA (FF51-FF55, `hdma`). General-purpose DMA copies at once, HBlank DMA one 16-byte block per HBlank on lines 0-143.
  The CPU stops while a block is copied; a HBlank DMA started in HBlank or with the LCD off copies one block at once; a HBlank
  that arrives while the CPU is halted is skipped (no block). Writing FF55 with bit 7 clear during a HBlank DMA stops it and
  stores the written length bits. FF55 reads 0xFF when idle, otherwise bit 7 and the remaining blocks minus one. Sources
  are ROM, cartridge RAM and WRAM (anything else reads 0xFF), destinations are VRAM in the bank selected by VBK; a transfer
  that runs past the end of VRAM stops. A HBlank block takes one M-cycle more than the 8 (16 in double speed) the copy needs,
  because `hdma_during_halt-C` and the DIV measurements of `hdma_timing-C` need it.
  Known gaps: a CGB DMA byte written to VRAM during mode 3 is dropped (hardware writes it with revision-specific bus conflicts); OAM DMA and CGB DMA running together do not interfere; turning the LCD off while an HBlank DMA is armed outside HBlank does not copy a block at that moment.

### Timing

- The unit of time is the T-cycle (4.194304 MHz). The CPU works in M-cycles: every `read`, `write` and
  `idle` of the `Bus` is one M-cycle. In normal speed it advances the timer, the PPU, the serial port and the cartridge
  by 4 T-cycles.
- CGB double speed (KEY1 armed, then STOP): the CPU, the timer (DIV), the serial port and OAM DMA run on the CPU clock,
  which doubles. The PPU, the APU, the cartridge clock and the cycle count returned by `step` and `run_frame` stay on the
  fixed 4.194304 MHz clock, so a double-speed M-cycle advances them by 2 units, and a frame is still 70 224 units, also
  with the LCD off. The frame sequencer follows DIV bit 13 instead of bit 12, which keeps it at 512 Hz.
- A stall is time in which the CPU does nothing but the rest of the machine runs. The bus keeps the remaining stalled
  M-cycles; `GameBoy::step` runs one stalled M-cycle per call instead of a CPU step while a stall is pending, so
  `run_frame` delivers lines, audio and the frame end as usual. `run_until` calls `stop` only when no stall is pending,
  that is after the step that ends the stall, because the CPU state does not change during it. The speed switch uses it:
  STOP clears the upper timer bits (9 to 15), runs one more M-cycle at the old speed, flips the speed, clears the lower bits
  (0 to 8) and then stalls the CPU for 0x8000 M-cycles of the new speed (131 072 timer clocks, so the 16-bit counter has run
  whole wraps and DIV reads 0 when the CPU resumes). During that stall the timer, the serial port, OAM DMA, the PPU and the
  APU all keep running; only the CPU waits. CGB DMA uses it too (`SystemBus::step_stall`): the same
  parts keep running while a DMA block is copied, and the copy moves 2 bytes per normal-speed M-cycle (1 in double speed),
  so a block lasts 16 bytes / 32 units whatever the CPU speed.
- Speed-switch details that come from the AGE `spsw-*` ROMs: the frame sequencer step of double speed is one M-cycle late
  while the APU's `frame_sequencer_lag` bit is set; that bit flips at every switch into double speed and clears when the APU
  powers on. The two-step clear of the timer counter makes the DIV-reset edges of the 4 KHz timer and the frame sequencer
  one M-cycle earlier than those of the 262, 65 and 16 KHz timers. The model follows CGB C; `spsw-tima-cgbE` (65 and 16 KHz
  edges one M-cycle later) and `spsw-mode0-cgbBCE` (STAT mode-0 phase) still fail.
- The PPU keeps mode timing, LY and STAT interrupts exact to the dot, and draws a whole scanline at once
  when mode 3 ends. A pixel-FIFO renderer can later replace the scanline renderer inside `ppu` without
  touching any other module.
- The APU catches up on its register accesses, before every frame-sequencer step (the timer's DIV bit-12 falling edge, also on DIV writes), at the end of every `step` (so the APU never lags the bus clock between calls), and so inside `run_frame`/`skip_frame`, and at the end of a frame. Channels are clocked only while NR52 power is on, and the core starts in the DMG post-boot APU state.
- Sound differences of the Cgb model are two `SoundQuirks` flags in `ModelSpec`, handed to `Apu::new` and checked only on register accesses and on NR52 power off, never in the per-sample path. `length_follows_power`: powering off also clears the length counters and, while the power is off, writes to NRx1 are ignored (the Dmg model keeps the counters and still accepts the writes). `wave_access_window` (off on the Cgb model): without it the CPU reaches the byte channel 3 is playing at any time while the channel is on, and a trigger while playing does not corrupt wave RAM. PCM12 and PCM34 (FF76, FF77, Cgb only, read only; open bus on the Dmg model) return the channel outputs as 4-bit digital levels (channel 1 or 3 in the low nibble, 2 or 4 in the high nibble, 0 for a channel that is off or has its DAC off). blargg `cgb_sound` 01-12 pass on `Model::Cgb`.
- A halted CPU performs the opcode read every M-cycle, so leaving HALT costs no extra cycle; with IME=1 the
  interrupt dispatch starts right after it (checked by the mooneye `halt_ime0_nointr_timing`,
  `halt_ime1_timing2-GS` and `di_timing-GS` ROMs).
- Reason: this is the accuracy the timing test ROMs check, at a cost a Cortex-M33 can pay. Drawing dot
  by dot is not affordable on the handheld.

### Save states

- The `save-state` cargo feature (off by default) adds `GameBoy::save_state(&self, out: &mut [u8]) -> Result<usize, StateError>`
  (bytes written), `GameBoy::load_state(&mut self, data: &[u8]) -> Result<(), StateError>`, `GameBoy::check_state(&self, data: &[u8]) -> Result<(), StateError>` (the same validation as `load_state`, which uses it, without changing the machine, so a host can refuse a state before it changes anything else, for example before it writes a battery backup), the constant `MAX_STATE_BYTES`
  (a buffer of that size always suffices) and `StateError`. The feature enables the optional dependencies `serde` (derive, no
  `std`), `postcard` 1.1.3, `serde-big-array` and `crc` 3 (CRC-32/ISO-HDLC, default features off); all four build for `thumbv6m-none-eabi` without an allocator. Without the
  feature the core compiles to what it was and keeps `bitflags` as its only dependency.
- A state is self-contained except for three things the loading machine keeps: the ROM (never in the file), the values fixed
  by the model (`ModelSpec`) and the sample rate of the audio output (the mixer's phase and filter are saved, the rate and the
  filter coefficient derived from it are not). Everything that influences later frames, cycles or audio is saved: the CPU
  including the pending EI delay and the HALT bug, the interrupt controller, the timer with its reload state, the serial port,
  OAM DMA, CGB DMA, the Color registers and the speed switch, the PPU with the line in progress, the objects found for it, the
  window line counter, the palette memories and the lines already drawn but not yet delivered, the APU with every channel,
  the frame sequencer, the speed-switch lag bit and the mixer's accumulators and high-pass filter, the mapper registers, the
  clock, the cartridge RAM, HRAM, WRAM and VRAM, `frame_cycles` and the pause of a running speed switch.
- Audio frames that `step` has produced but nobody has taken yet are not saved and the loading machine starts with an empty
  buffer. `run_frame`, `skip_frame` and `run_until` hand every sample over before they return, so a host that saves between
  its frame calls loses nothing; after a plain `step` the samples belong to the past of the saved machine, and replaying them
  into the timeline that loads the state would be wrong.
- File layout (little endian, `crates/gb-core/src/state/header.rs`):

  | Offset | Size | Field |
  | --- | --- | --- |
  | 0 | 4 | magic `GBST` |
  | 4 | 2 | format version (`FORMAT_VERSION`, currently 1) |
  | 6 | 1 | colour mode: 0 monochrome, 1 compatibility, 2 colour |
  | 7 | 1 | memory layout: WRAM banks times 16 plus VRAM banks (0x21 without the `cgb` feature, 0x82 with it) |
  | 8 | 4 | CRC-32 of the whole ROM |
  | 12 | 4 | ROM length |
  | 16 | 4 | cartridge RAM length |
  | 20 | 4 | length of the payload |
  | 24 | payload | `postcard` encoding of the registers and small memories (about 1 KiB) |
  | | 127 | HRAM |
  | | WRAM, VRAM | 8 KiB each without the `cgb` feature, 32 KiB and 16 KiB with it |
  | | RAM length | cartridge RAM |
  | end - 4 | 4 | CRC-32 of everything before it |

  A DMG state is about 17 560 bytes without the `cgb` feature (the payload is about 1 KiB), 50 329 bytes with it, a Color state 50 331 bytes, plus the cartridge
  RAM. The CRC is the common reflected CRC-32 (polynomial 0xEDB88320, as in zip), computed by the `crc` crate with its one-KiB byte table. Reading the ROM identifier costs one pass
  over the ROM (about 2 ms per MiB on a desktop in release mode, so about 17 ms for the largest 8 MiB ROM; a handheld pays it
  from flash on every save and load).
- `load_state` checks in this order, so that the first wrong thing is the one reported: magic (`NotASaveState`), format
  version (`UnsupportedVersion`), colour mode (`OtherModel`; a state of the compatibility mode loads only into a machine in
  that mode), memory layout (`OtherBuild`: a state from a build with the `cgb` feature does not load into one without it and
  the other way round; the arrays have other sizes and the states are not converted), RAM length (`WrongRamSize`), ROM
  identifier (`OtherGame`), then the checksum, the payload and the validation (`Damaged`).
- Load is all or nothing. The payload decodes into a `Parts` value of about 3 KiB (never the 32 KiB WRAM or the 16 KiB VRAM:
  the three large memories are plain byte runs that are checked for length only and copied after the validation), every
  field is validated against the machine, and only then does an infallible commit assign the parts and copy the memories.
  After any error the machine is unchanged.
- The core never panics on a state with a correct checksum. Types that cannot hold a bad value (`bool`, enums such as the CPU
  mode, the mapper variant and the colour mode, `Flags` that reject unknown bits) are refused by `postcard` while decoding; the
  rest is checked by one `is_valid` per module, called from `SystemBus::is_valid_parts` and `GameBoy::load_state`: CPU (EI delay),
  timer (TAC, DIV-APU mask equal to the speed), serial (counter, fast clock equal to the machine's, a counting transfer only with the start bits set), joypad (select bits),
  OAM DMA (index below 160), CGB DMA (destination below 0x2000, length, remaining bytes, handshake; idle unless the mode is
  Color), Color registers (WRAM bank, lock equal to the mode, no speed switch in the compatibility mode, default on the Dmg model),
  PPU (LY, dot, mode, mode 3 length, object count, VRAM bank, palette index, line number of the pending line, mode flags equal
  to the machine's), APU (frame sequencer step, channel counters, frequencies, volumes, envelope timers, length counters
  against their maximum, wave position and buffer, mixer accumulators and filter within the range the sample rates allow, the
  sound quirks equal to the machine's, the distance to the bus clock at most 65 536 T-cycles), mapper (the variant and every
  value derived from the header equal to the machine's, bank registers in range, clock fields in range and the T-cycle
  remainder below one clock tick), the bus (pause of the speed switch at most 0x8000 M-cycles, the halted flag equal to the CPU
  mode). A state that passes these checks can describe a game that behaves strangely, but it cannot panic the core or keep a
  step from ending.
- The state belongs to the machine's emulation, not to the file: the next time any state struct changes (a field is added,
  removed, reordered or changes its type, or the meaning of a stored value changes), raise `FORMAT_VERSION` in
  `state/header.rs` and, if old states must keep loading, add a migration; older versions are reported as
  `UnsupportedVersion` until then. A new field that must not influence old states is not a reason to skip the bump.
- A host loads a state into a machine it has built for the same ROM, with its own cartridge RAM buffer. The load replaces
  the cartridge RAM and the clock with the values of the moment of the save, so a host that keeps battery saves should write
  them from the loaded machine as usual (the next autosave) and should not add the wall-clock time since the original save to
  the clock again; if it wants the clock to follow the wall clock, it calls `advance_rtc` once with the time since the state was
  made. The hosts do this through `gb_host::slot` (see gb-host).

### Behaviour on bad input

The core never panics on anything a guest program or a ROM file can do. An illegal opcode locks the CPU
as on hardware. A bank number out of range wraps to the banks that exist. A ROM with a bad header, an
unsupported mapper, or a RAM buffer smaller than the header asks for is rejected at construction with a
`CartridgeError`.

## gb-host

What the desktop and the browser host would otherwise both implement. It uses `std`, depends on `gb-core` only,
and does no I/O and reads no clock: every function that needs the time takes it as an argument.

| Module | Responsibility |
| --- | --- |
| `save` | `encode` and `decode` for the `.sav` format: cartridge RAM, plus the 48-byte clock footer for RTC cartridges |
| `autosave` | `AutoSave` decides when a save is due: it checks every 2 s whether the RAM changed, and is due every 60 s for a cartridge with a clock |
| `clock` | `PauseState` adds the time spent paused to the cartridge clock; `restore_rtc` adds the time since the save |
| `slot` | One save state slot: `Slot` (1 to 4, a type and not an integer), the slot file (magic `GBSL`, the Unix time of saving as u64 LE, then the core state), `capture` and `apply`. `apply` loads the state, runs two frames with no audio so that the picture is a complete one of the loaded machine, loads the state again, and advances the cartridge clock by the time since the state was made (`restore_rtc`; a clock that went backwards adds nothing). A damaged or foreign file is a `SlotError` with the core's message, never a panic |
| `backup` | `BackupRule`: whether the battery save has to be kept as a backup before a load replaces the cartridge RAM; the first load always does, a later one only when the RAM differs from the last loaded one and at least a minute of emulated time has run since that load (the hosts report the cycles they emulate with `ran`; paused time adds none). `BACKUP_COUNT` (3) is the number of copies a host keeps; `same_ram` tells a copy that is the newest already |
| `age` | `age_text`: "just now", "3 min ago", "2 h ago", "2 days ago" for a slot |
| `frame` | `RgbaVideoSink` collects a frame as RGBA8888; `render_until` runs the core with a stop callback and `render_frame` is the same call that never stops; a frame that finishes with no line delivered (LCD off) becomes white, and a stop in the middle of a frame keeps the lines drawn so far |

## Dependency rules

- Everything a real Game Boy does lives in `gb-core` and nowhere else. Hosts do presentation, pacing,
  input mapping and storage.
- `gb-core` depends on no crate of this repository. Its only external dependency is `bitflags`; with the
  `save-state` feature it also builds `serde`, `postcard`, `serde-big-array` and `crc` (the reason is in
  `vault/Decisions/ADR-0014 Save state format and loading rules.md`); every further one needs a reason written in the pull request.
- Inside `gb-core`: `cpu` imports nothing but its own `Bus` trait, the snapshot types of the `debug` module and `ModelSpec` (for the boot registers). The peripherals (`cartridge`, `ppu`,
  `apu`, `timer`, `joypad`, `serial`, `dma`) do not import each other; `bus` wires them and carries interrupt
  requests between them. Only `GameBoy` (from `machine`), `Model`, the input type `Buttons`, the cartridge header
  types `CartridgeHeader` and `CartridgeError`, the clock state `RtcState` (with `RTC_REGISTER_COUNT`), the debug types
  `CpuMode`, `CpuSnapshot` and `RunOutcome`, the `audio` module (`AudioSink`, `NullAudio`, the sample-rate limits) and
  the `video` module (pixel type, screen size, DMG shades, conversions, `VideoSink`) are public.
- Hosts depend on `gb-core` and never on each other. `gb-desktop` and `gb-web` also depend on `gb-host`, which
  depends on `gb-core` only.
- `gb-console` depends on `gb-core` and on the `embedded-hal`, `embedded-hal-async` and
  `embedded-graphics` traits, never on a HAL crate. Board crates depend on `gb-console` and one HAL.
- Code goes into `gb-host` when both the desktop and the browser host need it, not before. It must build for
  `wasm32-unknown-unknown`, so it never calls `Instant::now` or `SystemTime::now`.

## Hosts

| Host | Stack |
| --- | --- |
| Desktop | eframe/egui 0.38 for the window, the picture and the debugger; cpal 0.18 for audio; gilrs 0.11 for gamepads; rfd for file dialogs; gb-disass-rs 2.1.3 for the debugger's disassembly. Emulation runs on its own thread; frames are spaced by the wall clock and the fill level of the audio ring (cpal 0.18 + rtrb) corrects the drift: above the target it waits, below half the target it skips the sleep; without a usable audio device, or after the stream stalls for 1 s or fails, it falls back to wall-clock pacing alone. For an RTC cartridge, `.sav` stores RAM followed by the 48-byte BGB/VBA-M footer (5 current + 5 latched registers as u32 LE, then a u64 Unix timestamp; the 44-byte form with a u32 timestamp is also read). On load the clock is advanced by the time since the timestamp; the clock is saved every 60 s, and on pause and exit, and time spent paused is added on resume unless the game halted it. |
| Browser | wasm-bindgen 0.2 built with wasm-pack 0.15, exporting the class `Emulator` and the enum `Button`. A TypeScript and Vite page draws to a 2D canvas, plays audio through an AudioWorklet, reads the Gamepad API and keeps saves in IndexedDB. No egui in the browser bundle. Details below. |
| Handheld | Embassy (embassy-rp 0.10 or embassy-stm32 0.6), embedded-hal 1.0, defmt and probe-rs. One core emulates; the other pushes lines to the LCD by DMA and feeds an I2S DAC. embedded-sdmmc reads ROMs and saves from an SD card; a ROM is copied to flash and executed in place. embedded-graphics draws the menu. |

### Desktop host

The emulator thread (`apps/gb-desktop/src/session.rs`) owns the machine and the pause state. The UI talks to it
through `EmulatorHandle` in `emulator.rs`, which sends commands over a channel and reads the shared frame buffer.
The debugger drives the machine through `run_until` on that thread.

State slots (`slots.rs`, `session/slots.rs`). `Command::SaveState` and `Command::LoadState` travel over the same channel and run
on the emulator thread between frames. A slot is the file `<rom stem>.ss1` to `.ss4` next to the ROM, written with the
temporary-file-and-rename code of `battery.rs`. The result of each command is a `Notice` in a mailbox that the window takes
on its next frame (the battery warning panel is not used because the autosave clears it); F2 and F4 are handled in the main
window, the debugger window keeps F5, F10 and F11. Flow of a load:

1. Read the file and check its magic; an empty or foreign slot ends here with a message. Then `slot::check` (`GameBoy::check_state`) validates the state; a refused state ends here, so refused loads never touch the backups. The order is check, backup, apply.
2. If the cartridge has a battery save and `BackupRule` says the RAM is progress, bring the clock up to date, write the
   `.sav`, then write the RAM and the clock to `<rom stem>.sav.before-load`, after rotating the older copies one place down, only those below the first free place, so a free place is filled before the oldest copy is replaced (`.before-load.2` and `.3`) (the new copy is written to a temporary name first and the renames run oldest first, so a failure never leaves fewer good copies; a copy identical to the newest is skipped); a failure refuses the load.
3. `slot::apply` loads the state (the core validates it first, so a rejected state leaves the machine unchanged), renders two
   frames with no audio (the first finishes a frame saved midway, the second draws a whole picture), loads it again and advances the clock by the time since the state was saved.
4. The thread re-applies the buttons the window holds, drains the audio ring (muted until it is empty, at most 250 ms),
   restarts the pause clock at the load time (so the time before the load is not added again on resume), drops the debugger's
   goal, resynchronises it and publishes a snapshot and the frame, and resets the pacing deadline. Paused stays paused.

The `.sav` follows the loaded machine through the normal autosave. The notice is drawn right-aligned and truncated at the right end of the menu bar, so it covers no part of the picture. F2 and F4 count only a key press that is not a repeat and carries no modifier. Slot files are written on the emulator thread in command order, so a load never reads an older file than a save that came before it. The load backup has its own name, `.sav.before-load`, so it never replaces a save the battery code moved aside as `.sav.bak` because it was unreadable.

### Link cable

Core (`serial.rs`, M12 PR 3). Without a link the serial port is as it always was. The host calls
`GameBoy::set_link_attached(true)` when a partner exists (host state, never saved). An internal-clock (master) transfer then
puts its SB byte where `take_link_transfer` returns it once, and ends only when `receive_link_answer(byte)` has delivered the
partner's byte and the normal 4096 T-cycles (128 with the CGB fast clock) have passed: SB takes the byte, SC bit 7 clears,
SERIAL is requested, and the CPU never waits. The partner's transfer comes in as `receive_link_transfer(byte) -> u8`, which
returns the answer at once: a console with SC bit 7 set and the external clock takes the byte and answers with its old SB;
any other console answers 0xFF and changes nothing, so a master never waits for a partner that is merely not ready.
`set_link_attached(false)` ends a waiting transfer with 0xFF, and so does a load: a started internal-clock transfer always gets at least one cycle, so no loadable state leaves a transfer that never ends. Nothing of the link is saved; the state format is unchanged.

Desktop (`apps/gb-desktop/src/link.rs`, `link/`). Only the menu Link cable > Host... or Join... starts anything. Per link, a
network thread (`link/net.rs`) reads the TCP socket (`std::net`, no new dependency) and a writer thread sends what the emulator
thread queues. They talk to the emulator thread over two bounded channels: `NetCommand` (Transfer, Reply, Close) in and `NetEvent`
(Linked, Transfer, Answer, Lost) out. The emulator thread never blocks on the socket: with a link it runs a frame in pieces of 64
steps and calls `link::pump::Pump::pump` between them, waits up to 4 ms once per transfer for the answer, and waits for the frame
deadline on the event channel instead of sleeping (`Session::idle_until`). The protocol is twelve-byte frames (magic "GB", kind, value, time)
with a versioned Hello, Transfer (carrying the master's emulated time) and Answer; every Transfer gets one Answer and only one Transfer may be outstanding per direction
(a second one ends the link); a side that gets a Transfer while its own is waiting answers it with its own byte, so crossed
transfers swap bytes; a transfer with no answer for one second, or a closed or bad connection, ends the link (`Lost`), which detaches it
and finishes a waiting master with 0xFF. A slave whose emulated clock is behind the Transfer's stamp first runs up to it (bounded by two frames), so it has re-armed before the master's next byte; the cycles are added to the frame deadline, so pacing sleeps longer afterwards (`Host::catch_up`, `Session::sleep_wall_clock`). A late slave (beyond the bound) delivers at once and re-anchors a signed offset, so later transfers catch up again. A paused window, or one stopped at a breakpoint, does not advance because of the link: the pump queues incoming events and applies them on resume, a debugger stop ends a catch-up at once, and `Lost` is still handled while paused. Pausing either window for longer than a second drops the link. The status shows at the right
end of the menu bar. The decision is `vault/Decisions/ADR-0015 Link cable over TCP.md`. The
browser host has no link.

The debugger (`apps/gb-desktop/src/debugger/`) is split by who runs the code:

- Emulator thread. `control.rs` holds the stop rules (breakpoints, the goal of the current run, the previous CPU
  snapshot) and knows nothing about egui. `session/debug.rs` applies `DebugCommand` (`Attach`, `Detach`, `Step`,
  `StepOver`, `RunFrame`) to the `Session`. While attached, every frame runs through `RgbaVideoSink::render_until`
  with the stop callback of `DebugControl`; detached, the callback never stops. The callback runs after every CPU
  step. A step is idle when the CPU is halted or locked and its snapshot did not change; a breakpoint stops only on a
  step that is not idle and ends with the PC on it, so resuming from a breakpoint runs that instruction first.
  Stepping and running one frame use `NullAudio` and stay paused. A breakpoint, or reaching the return address of a
  step over, pauses through the same `Session::set_paused(true)` as the pause button, so muting, the battery save and
  the shared flag behave the same. A step over of a CALL or RST resumes normal running until the PC is the return
  address with the SP at least as high as before; with a halted or locked CPU it is a plain step.
- Pure functions. `disassembly.rs` decodes from a byte source (a slice or a closure) and never reads the machine.
  It wraps the `gb-disass-rs` crate (MIT) and fixes its quirks: the instruction at 0xFFFF and illegal opcodes are
  shown as data bytes, `stop` is two bytes, and relative jumps show the absolute target. It also finds the previous
  instruction by decoding forward from a few bytes earlier. `hex.rs` parses the hex input leniently.
- Window. `window.rs` opens a native second window with `Context::show_viewport_immediate`, handles the toolbar and
  the F5, F10 and F11 shortcuts, and owns the breakpoint set; the panels are `registers.rs`, `breakpoints.rs`,
  `code_view.rs` and `memory_view.rs`. The window sends the whole breakpoint set (`Attach`) whenever it changes. The
  central area has two tabs, Code (disassembly and memory) and Graphics; the toolbar, the registers and the breakpoints
  stay visible in both, and the window has a minimum size.
- Graphics viewer. `graphics/` shows the tiles, the background and window maps and the 40 sprites, read only, for the Dmg and the Cgb model.
  `decode.rs` and `sprite_decode.rs` are pure functions over the 64 KiB snapshot slice that return RGBA images and plain
  data structs; they use no egui and never index out of bounds, whatever the memory holds. The few bit rules of the PPU
  that they need (2bpp tile rows, signed tile addressing, OAM attributes, 8x16 sprites, the window origin) are written
  again there with named constants, on purpose: the PPU internals stay private in `gb-core`, and the debugger must not
  widen that API. Tests render a small ROM with the real core and compare the decoded background, window and sprites with
  the rendered frame, so the two copies of the rules cannot drift apart. On the Cgb model the same files branch once per picture on `VideoSnapshot::is_color`: `decode_cgb.rs` and the `_cgb` functions of `sprite_decode.rs` read both VRAM banks and the palette RAMs of the snapshot (never the 64 KiB slice for VRAM, because `peek` shows only the bank VBK selects), apply the tile attributes (palette, bank, flips, priority) and colour through `to_rgba8888`; the Dmg paths are unchanged. The Tiles view shows both banks side by side and the 8 background and 8 object palettes, with a strip of their colours. The `*_view.rs` files paint with egui. A texture
  is rebuilt only for the visible sub-view and only when the snapshot (`Arc::ptr_eq`) or a selector changed, and an
  existing texture is updated in place with `TextureHandle::set`, nearest-neighbour. The view shows the registers as of the
  snapshot, so effects changed in the middle of a frame are not visible. The outline of a layer is drawn only while the
  layer is enabled and the LCD is on, and sprite entries are dimmed when they are off screen, objects are disabled or the
  LCD is off. The scroll position of the Graphics tab survives a ROM change.

Snapshot flow. `DebugSnapshot` is the CPU snapshot, all 65,536 bytes read with `GameBoy::peek` and a `VideoSnapshot` (the model, both 8 KiB VRAM banks read with `vram_byte` and both 64-byte palette RAMs, 16,512 bytes more). The thread
publishes it into a shared `Arc<Mutex<Option<Arc<DebugSnapshot>>>>` in `UiLink`, only while a debugger is attached: on
attach, after every finished frame, after every step or run of one frame, and when the session changes to paused.
The last case has a fixed order in `Session::set_paused`: publish the snapshot, store the paused flag (release),
then save the battery, because a slow save must not leave the window showing "Paused" next to an older snapshot. The
window reads the flag first (acquire) and the snapshot second, so a paused flag always comes with a snapshot taken at
or after the pause. Detach clears the snapshot.

The window is read-only for memory. Disassembly, the memory view and the registers all read the snapshot, never the
live machine.

Why not our own decoder, or another crate: a library already covers the SM83 instruction set, so `gb-disass-rs` is used
and a test checks its lengths against the core for every opcode that does not change control flow. `yaxpeax-sm83`
decoded 0xCA wrongly, and `egui_memory_editor` targets an older egui than 0.38, so the memory view is a plain
`ScrollArea::show_rows`.

### Browser host

- **Split.** Rust (`apps/gb-web/src`) runs the core, decides how many frames to emulate and when a save is due.
  The page (`apps/gb-web/www`) owns everything the browser provides: animation frames, canvas, audio, input,
  files and storage. On every `requestAnimationFrame` the page calls `Emulator::run` with the current time and
  the number of queued audio frames, then draws the picture, posts the new samples and stores a save if one is
  due.
- **Time.** `wasm32-unknown-unknown` has no working `Instant` or `SystemTime`, so the page passes the time in:
  `performance.now()` for pacing and save intervals, Unix time for save timestamps and for the time spent paused,
  because `performance.now()` can stop while the computer sleeps.
- **Pacing with audio.** `Pacer` (`src/pacing.rs`) emulates as many frames as needed to bring the audio queue up
  to a target. The target is the longest interval between calls seen in the current 5 s window plus one Game Boy
  frame, kept between 3 and 8 frames. When several frames are due, only the last one is rendered.
- **Pacing without audio.** While the audio context is not running (blocked by the autoplay policy, or failed),
  frames follow a wall-clock deadline, at most 4 per call; after that the deadline restarts from now.
- **Audio transport.** Samples go to the AudioWorklet as transferred `Float32Array`s through `postMessage`; the
  worklet keeps a ring of 1 s and reports its level about every 20 ms. There is no `SharedArrayBuffer`, because
  it needs COOP and COEP response headers that static hosting such as GitHub Pages cannot set.
- **Saves.** Battery saves live in IndexedDB under the SHA-256 of the ROM. Stored, exported and imported data use
  the `gb-host` format, so the files are interchangeable with the desktop `.sav`. A stored save that cannot be
  decoded is copied to a backup key before the game starts with empty RAM.
- **State slots.** `Emulator.saveState(unixSecs)` returns the slot file, `batteryBackup(unixSecs)` the battery save to keep
  (or nothing, by `BackupRule`; the hosts feed it the cycles they emulate), `batterySnapshot` the same without the rule, `matchesBackup` whether a stored copy is the current RAM and `loadState(bytes, nowMs, unixSecs)` runs `slot::apply` and then clears the audio, restarts
  the pause clock and resets the pacing deadline; `slotSavedAt` and `slotAgeText` serve the page. The page stores slots in
  IndexedDB under `state:<rom hash>:<slot>` and the last three backups (newest first, each with the time it was made) under `save:<rom hash>.before-load` (the key `save:<rom hash>.bak` stays for unreadable saves), through the same serialised write queue as the battery
  saves. A save goes to the key of the ROM that was loaded when it started, so a ROM change in the middle cannot mix games.
  A load runs as an exclusive session operation: it checks the state with `checkState` (before anything is written), then waits for queued writes, flushes the battery save, adds the backup (a failure refuses the
  load), loads the state and draws the frame. The buttons **Backup 1** to **3** (after the label "Restore save:") restore one copy as a swap: the chosen backup is read and compared with the current save (identical: nothing changes and the status says so), the current save is flushed and read, the emulator for the chosen save is created (a save the core refuses stops everything here), and then, inside the write queue, the chosen entry (found again by its time and bytes) leaves the list, the current save enters at the front unless an entry that stays already holds it, and the battery save and the list are written together with `setMany`. The list never has to evict; then the game restarts like an import. Every reader of slots and backups waits for the write queue first, so F2 followed quickly by F4 loads the new state. The ROM hash is now computed for every ROM, not only for those with a battery.
- **Hidden tab.** When the page is hidden, emulation pauses and the save is written. Saving on `pagehide` is best
  effort: the browser may end the page before the write finishes.
- **Secure context.** The page refuses to start outside HTTPS or `localhost`, because AudioWorklet and
  `crypto.subtle` exist only there.

## Tests

- Tests drive `GameBoy` through its public API with test ROMs: blargg (text from the serial port),
  mooneye (the Fibonacci signature 3, 5, 8, 13, 21, 34 sent over the serial port), and screenshot ROMs such as
  `dmg-acid2` and `cgb-acid2` (each frame is compared with the reference PNG shipped with the test ROMs; DMG
  frames as shade indices). The ROMs come from the `c-sp/game-boy-test-roms` release and are downloaded by
  `scripts/fetch-test-roms.sh`.
- The CPU alone is checked against the SingleStepTests `sm83` JSON vectors, using a `Bus` that records
  every cycle.
- The debugger is tested through `EmulatorHandle` with a small ROM built in memory (breakpoint, step, step over, detach,
  a breakpoint after HALT); the disassembly lengths are compared with the core, and `render_until` is compared with
  `render_frame` in `gb-host`. The graphics decoding is compared with the pixels of the rendered frame (see above). The window itself has no automated test.
- State slots: `gb-host` tests the slot file (round trip, the clock advanced by the elapsed time, damaged and foreign files)
  the backup rule (first load, a quick second load with changed RAM, a load after a minute) and a complete preview picture for a state saved mid-frame; the desktop test drives `EmulatorHandle` (save to a slot, progress, load, the `.sav.before-load` and the later
  `.sav`, three backup files rotating, and a refused load that changes nothing); `gb-web` has one test of save, load, backup and the colour-mode refusal
  through the exported API. The menus, the keys and the page controls have no automated test.
- `gb-host` and `gb-web` are tested natively with ROMs built in memory; their tests pass the time in as plain
  numbers. The page has no automated tests.
- Save states are tested through `GameBoy::save_state` and `load_state` (`crates/gb-core/tests/save_state.rs`, only with the `save-state` feature): a machine that continues after a load behaves like the original on real test ROMs, a rejected state leaves the machine unchanged, and damaged or hostile states are rejected or run without a panic.
- A module gets its tests after it works as a whole.

## Conventions

- Rust edition 2024. The toolchain and the cross targets are pinned in `rust-toolchain.toml`.
- CI runs `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, and builds `gb-core` for
  `thumbv6m-none-eabi`, `thumbv8m.main-none-eabihf` and `wasm32-unknown-unknown`, with no features and with `cgb`
  and `cgb,save-state`; tests and clippy also run with `save-state` alone. Those builds are
  what keep the core portable. A second job, `web`, builds the WebAssembly package and the page, which includes
  the TypeScript type check, and checks the page's formatting.
- No comments in code. Register addresses, bit masks and timing constants are named constants; register
  layouts are `bitflags` types or enums.
- A new mapper is one module in `cartridge` implementing the `Mbc` trait from `banking.rs`, one `Mapper` variant (`Mapper::for_header`), and one row in the header's `MapperLimits` table. A new host is one crate under `apps/`
  or `firmware/boards/`. A new console model is one `Model` variant and one cargo feature.
