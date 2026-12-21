---
tags: [project, changelog]
updated: 2026-12-21
---

# Changelog

Part of [[Home]]. One entry per commit, newest first: what changed and why, linked to the notes it touched.
Rule: every commit adds an entry here (see [[Development]]).

## Link cable (M12, PR 3 of 3)

Branch `feature/link-cable` from master `1de92fc` (PR 2 of 3 is merged as PR #19, merge `1de92fc`). No hash yet. Visible change: the desktop app has a Link cable menu that links two windows over TCP (one PC or a local network); the core gains a link port. The browser build is unchanged and has no link; Game Boy Printer and infrared are out of scope.

- Core ([[serial module]], [[Serial port]], [[ADR-0015 Link cable over TCP]]): `GameBoy::set_link_attached`, `take_link_transfer`, `receive_link_transfer`, `receive_link_answer`. Attached, an internal-clock transfer hands its byte to the host and completes only when the partner's answer is delivered, never before its normal 4096 (or 128) T-cycles, while the CPU keeps running; a slave with SC bit 7 set and the external clock takes the master's byte and answers with its own SB at once, any other console answers 0xFF (Pan Docs: a master with nothing on the line reads 0xFF; the not-ready case itself is not described there). Detached, everything is as before. Detaching releases a waiting master with 0xFF.
- Save states ([[state module]]): nothing new is serialized and `FORMAT_VERSION` stays 1 (browser slots saved earlier keep loading; a test pins the byte layout and loads a state written by master's serializer, `tests/data/v1-serial-transfer.state`). `Serial::restore` keeps the host's link flag and gives any started internal-clock transfer at least one cycle, so a state saved while a master waited, or a crafted one with the start bits set and no cycles, ends with 0xFF and cannot hang.
- Desktop ([[gb-desktop link module]], [[gb-desktop session module]], [[gb-desktop app module]], [[gb-desktop emulator module]]): Link cable > Host... (port, default 5757, the dialog shows the LAN address; Enter starts), Join... (host:port; Enter connects), Disconnect; the menu bar shows "Waiting for a partner on port N", "Linked" or "Link lost". Per link a reader thread and a writer thread (`std::net` only, no new dependency) with bounded channels to the emulator thread, which never blocks: it polls the link every 64 steps, forwards a transfer at once, waits up to 4 ms once per transfer for the answer, and waits on the link channel instead of sleeping to the frame deadline. Wire protocol version 2 (12-byte frames, Hello, Transfer with the master's emulated time, Answer), at most one Transfer outstanding per direction (a second ends the link), tie-break (a side with a transfer waiting answers the partner's transfer with its own byte), timeout of one second, a dropped link finishes a waiting master with 0xFF. Closing the ROM, opening another or quitting disconnects. Time synchronisation: both consoles count emulated cycles since the link came up, a Transfer carries the master's count, and a slave that is behind it first runs its own emulation up to it (bound: two frames; the cycles are added to the frame deadline, so pacing sleeps longer afterwards) before it answers, so a slave that sleeps between bursts has re-armed SC when the next byte comes. Throughput over loopback with two real session loops: 65 transfers per second at first, then about 1000 for the master but only 300 to 530 received by the slave (the others were answered 0xFF, data loss), now about 1000 for both (hardware 1024).
- Tests ([[Test suites]], [[Test results]]): `gb-core/tests/link.rs` (two machines wired by the test, both roles, not-ready slave, detach, no link, a state saved with a waiting master), the saved layout and a state of the previous format, `gb-desktop/src/link/tests.rs` (real TCP on 127.0.0.1: a byte both ways, crossed transfers, two machines through the whole stack, a dropped and a silent partner, a second Transfer ends the link) `link/sessions.rs` (two real session loops: 500 bytes in order, no 0xFF) and the ignored measurement `link/throughput.rs`.
- Review fixes, round 3 ([[gb-desktop link module]], [[gb-desktop session module]], [[ADR-0015 Link cable over TCP]]): the time offset is signed (`i128`) and re-anchored on every delivery, so a slave that was once more than two frames behind (pause under a second, Host or Join while paused, a stall over four frames) recovers instead of answering 0xFF forever; a paused or debugger-stopped window no longer advances because of link traffic (events are held and applied on resume, `Lost` still handled, the paused loop polls the link every 50 ms); a breakpoint ends a catch-up at once and the session pauses at exactly that state, with no link pumping between the stop and the pause; the Host and Join field has keyboard focus when the dialog opens. New tests: `far_behind_slave_recovers_after_one_late_transfer`, `paused_session_does_not_advance_while_link_traffic_arrives`.
- Known gaps: a console more than two frames (about 33 ms) behind its partner's clock is not caught up and its partner may get 0xFF (counted; seen only when the machine is overloaded); pausing either window, or stopping it at a breakpoint, for more than the one-second timeout drops the link; no authentication or encryption; a link that comes up during a game's transfer finishes that transfer with 0xFF; the menu, the dialogs and real windows were not run in this change.
- Vault and docs: new [[ADR-0015 Link cable over TCP]] and [[gb-desktop link module]]; changed [[serial module]], [[Serial port]], [[state module]], [[gb-desktop session module]], [[gb-desktop app module]], [[gb-desktop emulator module]], [[gb-desktop overview]], [[Home]], [[Roadmap]] (M12 done), [[Test suites]], [[Test results]], `README.md` and `docs/ARCHITECTURE.md`; PR 2 is recorded as merged (PR #19, merge `1de92fc`).

## Save state slots in both apps (M12, PR 2 of 3; merged as PR #19)

Branch `feature/save-state-slots` from master `9d043dc` (PR 1 of 3 is merged as PR #18); merged as PR #19 (merge `1de92fc`). Visible change: both apps keep four save state slots per game. Desktop: Emulation > Save state and Load state (each slot shows its age or "empty"), F2 saves to and F4 loads from the active slot, files `<rom stem>.ss1` to `.ss4` next to the ROM, a message at the right end of the menu bar. Browser: slot buttons 1 to 4, Save state and Load state (F2 and F4), the age of the slot, states in IndexedDB, and the group "Restore save:" with Backup 1 to 3.

- Shared code ([[gb-host overview]]): `slot.rs` (`Slot` 1 to 4 as a type, the slot file `GBSL` + saving time + core state, `capture`, `apply`), `backup.rs` (`BackupRule`), `age.rs` (`age_text`), and `PauseState::sync_rtc` and `restart` in `clock.rs`; `gb-host` and both apps now build `gb-core` with `save-state`. `apply` loads, runs two frames with no audio so that the picture is a complete one of the loaded state, loads again, and advances the cartridge clock by the time since the save (reusing `restore_rtc`; no double counting with the pause or the battery footer; a clock that went backwards adds nothing).
- Battery backup rule: before a load replaces the cartridge RAM the battery save is flushed and kept (desktop `<rom stem>.sav.before-load`, `.2`, `.3`, browser the list under `save:<hash>.before-load`; neither shares a name with the unreadable-save `.bak`). The first load after a ROM is opened always backs up; a later load backs up only when the RAM differs from the last loaded one and the game has run at least a minute (emulated time, reported by the host with `ran`) since that load, so a game that touches its RAM all the time cannot push out the good copy by loading twice. Three copies, newest first, an identical copy is not added; a failed backup write refuses the load. Browser: the buttons Backup 1 to 3 restore one and first keep the current battery save.
- Review fixes, round 2: `GameBoy::check_state` (the validation pass of `load_state` made public; `load_state` uses the same private `decode_state`) and `slot::check` / `Emulator.checkState`: both hosts check the state before any backup is written, so a refused load no longer rotates the backups; the desktop rotation shifts only the copies below the first free place; the browser restore is a swap of the chosen entry and the current save, written together with `setMany` inside the write queue, so nothing is evicted; the restore buttons have the visible label "Restore save:".
- Review fixes: F2 and F4 act once per press and only without modifiers; the browser readers of slots and backups wait for the write queue (F2 then F4); the preview runs two frames so a state saved midway shows a complete picture; the notice moved from a bottom panel to the right end of the menu bar so it hides nothing.
- Review rounds 3 and 4: the browser restore installs the new emulator right after the swap commits, using the list `swapBackup` returns (nothing that can fail stands in between); further restore clicks are ignored while one runs (`restoreBusy`, released in a `finally`); simplification: `enqueue` in `storage.ts`, `battery_snapshot` calls `export_save`, `idleStateTarget`, the import inlined, `sibling_path` used by `save_path`.
- Desktop ([[gb-desktop slots module]], [[gb-desktop session module]], [[gb-desktop app module]], [[gb-desktop emulator module]], [[gb-desktop battery module]]): commands `SaveState` and `LoadState` run on the emulator thread between frames and answer with a `Notice` in a mailbox; after a load the held buttons are re-applied, the audio ring is drained, the pause clock restarts, the debugger's snapshot and CPU state are refreshed (breakpoints stay) and the pacing deadline restarts; paused stays paused and shows the loaded picture.
- Browser ([[gb-web emulator module]], [[gb-web main module]], [[gb-web storage module]]): `saveState`, `batteryBackup`, `loadState`, `slotSavedAt`, `slotAgeText` exported; slots under `state:<hash>:<n>` through the serialised write queue; a load is an exclusive session operation; the ROM hash is now computed for every ROM; F2 and F4 call `preventDefault` only while a game is loaded.
- Tests ([[Test suites]], [[Test results]]): `gb-host` (slot round trip with the clock, damaged and foreign files, the backup rule, the age text), a desktop test through `EmulatorHandle` (save, progress, load, `.sav.before-load`, later `.sav`, refused load) and one `gb-web` test through the exported API.
- Known gaps: the backup rule forgets the last load when the app or the page is restarted; the plain save import still replaces the current battery save without a copy; F2 and F4 work only in the main window; the menus, keys and page controls have no automated test.
- Vault and docs: new [[gb-desktop slots module]]; changed [[gb-host overview]], [[gb-desktop session module]], [[gb-desktop app module]], [[gb-desktop emulator module]], [[gb-desktop battery module]], [[gb-desktop overview]], [[gb-web emulator module]], [[gb-web main module]], [[gb-web storage module]], [[state module]], [[Home]], [[Roadmap]], [[Test suites]], [[Test results]], `README.md` and `docs/ARCHITECTURE.md`; PR 1 is recorded as merged (PR #18, merge `9d043dc`).

## Save states in gb-core (M12, PR 1 of 3; merged as PR #18)

Branch `feature/save-states` from master `577abf7`; merged as PR #18 (merge `9d043dc`, 2026-12-18). Visible change: none in the apps; the core gains `GameBoy::save_state`, `GameBoy::load_state`, `MAX_STATE_BYTES` and `StateError` behind the new `save-state` cargo feature (off by default; without it the core compiles to what it was and keeps `bitflags` as its only dependency).

- Format ([[state module]], [[ADR-0014 Save state format and loading rules]]): a 24-byte header (magic, version, colour mode, memory layout, ROM CRC-32 and length, RAM length, payload length), a `postcard` payload of about 1 KiB, the byte runs HRAM, WRAM, VRAM and cartridge RAM, and a CRC-32 of everything before. About 50 KB with the `cgb` feature, plus the cartridge RAM. The ROM is not stored.
- Load: all or nothing, without a second machine on the stack; header checks first, then the checksum, then decoding and one `is_valid` per module, then an infallible commit. A rejected load leaves the machine unchanged. A state with a correct checksum but hostile contents is rejected or runs; it never panics.
- Machine ([[machine module]], [[bus module]], [[ppu module]], [[cartridge module]], [[apu module]], [[cpu module]], [[timer module]], [[serial module]], [[dma module]], [[hdma module]], [[cgb module]], [[joypad module]], [[model module]]): every struct with run-time state derives `Serialize` and `Deserialize` under the feature and has an `is_valid`; `Ppu` is split into `Ppu { vram, state }` so decoding never builds the VRAM; the mixer's sample rate, the APU's pending samples and `render_enabled` are not saved.
- Dependencies: `serde` 1.0.230, `postcard` 1.1.3, `serde-big-array` 0.5.1 and `crc` 3.4.0 (CRC-32/ISO-HDLC), all optional and without default features; they build for `thumbv6m-none-eabi` without an allocator.
- Fix found in review: `GameBoy::step` now ends with `advance_apu()` (the frame loop no longer calls it); before, bare `step` calls let the APU lag the bus clock without bound and a state saved after about 210 000 T-cycles of a DIV-write loop was rejected by `load_state`. Test: `a_long_run_of_bare_steps_still_saves_a_loadable_state`.
- CI: clippy, tests and the three cross builds also run with `save-state` (`cgb,save-state` for the cross builds).
- Tests ([[Test suites]], [[Test results]]): `tests/save_state.rs` (continuation on real ROMs at frame and mid-frame save points, rejection of mismatched states, hostile data); fuzz campaigns outside the repository: about 1 million field-level cases and 55 000 byte-level cases, no panic.
- Known gaps: the hosts do not use it yet (PR 2 and PR 3); the ROM CRC is recomputed on every save and load (about 2 ms per MiB); older format versions are rejected, not migrated.
- Vault and docs: new [[state module]] and [[ADR-0014 Save state format and loading rules]]; changed [[Home]], [[Roadmap]], [[gb-core overview]], [[machine module]], [[bus module]], [[ppu module]], [[Test suites]], [[Test results]], [[Development]], `docs/ARCHITECTURE.md` and `README.md`; the compatibility-mode entries now say merged as PR #17.

## DMG compatibility mode (a monochrome game on the Color model; merged as PR #17)

Branch `feature/cgb-compatibility-mode` from master `aa97056` (the known-gaps fix below is merged as PR #16); commit `4df16da`, merged as PR #17 (merge `577abf7`, 2026-12-18). Visible change: none by default (a monochrome game still runs on the Dmg model in grey); with the new option, in the desktop app's Emulation menu or on the web page, the next monochrome ROM runs on the Color model in its compatibility mode, with the default compatibility palettes. A `.gbc` game is unchanged.

- Mode ([[model module]], [[bus module]], [[machine module]]): `Model::color_mode(header)` gives `ColorMode::{Monochrome, Compatibility, Color}`; the bus fixes it at construction and builds the PPU, `CgbRegisters` and the serial port from it. New public read-only `GameBoy::is_compatibility_mode()` (for the debugger and the tests).
- Picture ([[ppu module]], [[CGB palettes]], [[PPU rendering]]): the DMG renderer, with a per-line colour table for the background and for each object palette (built from BGP, OBP0, OBP1 and the palette memories, or from `DMG_SHADES` on the Dmg model) instead of the `apply_palette` function. No third renderer: tile attributes, VRAM bank 1 and the OAM CGB bits are not read, objects are ordered by X and LCDC bit 0 acts as on the DMG. The palette memories start with the default compatibility palettes, kept as data in `ppu/compat_palettes.rs` (RGB555), BCPS 0xC8, OCPS 0xD0.
- Locked registers ([[cgb module]], [[CGB registers]]): KEY1, RP, SVBK and FF74 read 0xFF and ignore writes, HDMA1-5 read 0xFF, VBK reads 0xFE and keeps bank 0, BCPD and OCPD read 0xFF and ignore writes (the index still advances), OPRI reads 0xFF, SC reads 0x7E at power-up. No speed switch, no HDMA, no WRAM or VRAM banking.
- Hosts ([[gb-desktop app module]], [[gb-desktop emulator module]], [[gb-web emulator module]], [[gb-web main module]]): a checkbox "Monochrome games in colour" (Emulation menu; a checkbox on the page, remembered in `localStorage`); it applies to the next ROM and the running game is not restarted. The wasm `Emulator` constructor gets a sixth argument. Battery saves are the same files in both modes.
- Debugger ([[gb-desktop debugger graphics module]]): `VideoSnapshot` knows the compatibility mode; the Graphics tab keeps the monochrome decoding (one bank, no attributes) and colours the pictures through BGP and OBP0/OBP1 and the compatibility palettes (`Registers.shades`).
- Tests ([[Test suites]], [[Test results]]): dmg-acid2 on the Color model equals `dmg-acid2-cgb.png`; mooneye `boot_hwio-C` and `unused_hwio-C` pass (`vblank_stat_intr-C` does not); the seven AGE `ncm` ROMs of the C model fail and are not tested; `tests/model.rs`, a debugger test (compatibility pictures equal the rendered frame) and a host test in both hosts. Existing tests that run a monochrome ROM on the Color model: mooneye `rapid_toggle`, `boot_div-cgbABCDE` and `boot_regs-cgb` now run in the compatibility mode (they still pass); the debugger's synthetic Color ROM got the CGB flag (`build_rom_with_cgb_flag` in `gb-host`).
- Known gaps: no per-title palette table (the only public table found does not allow automated access, so every game gets the default palettes); the PPU timing is the Color mode's, not the compatibility mode's, so the AGE `ncm` ROMs fail; `vblank_stat_intr-C` still fails.
- Vault and docs: changed [[model module]], [[cgb module]], [[bus module]], [[machine module]], [[ppu module]], [[video module]], [[CGB palettes]], [[CGB registers]], [[PPU rendering]], [[Memory map]], [[gb-desktop app module]], [[gb-desktop emulator module]], [[gb-desktop debugger graphics module]], [[gb-web emulator module]], [[gb-web main module]], [[Roadmap]], [[Home]], [[Test suites]], [[Test results]], `README.md` and `docs/ARCHITECTURE.md`. The known-gaps fix is recorded as merged (PR #16).

## Known-gaps fix after M11 (speed-switch pause, Color power-up state, flaky test; merged as PR #16, merge `aa97056`)

Branch `bugfix/m11-known-gaps` from master `fd7065a`; merged as PR #16 (merge `aa97056`). Visible change: none for DMG games; on the Color the speed switch pause now has the length found on hardware and the timer and the sound keep running during it.

- Speed-switch pause ([[CGB speed switch]], [[bus module]], [[timer module]], [[apu module]], [[cgb module]]): the stall is now 0x8000 M-cycles of the new speed in both directions (was 8,200 fixed-clock units) and the timer, serial port, OAM DMA, PPU and APU all run during it (the timer, serial port and OAM DMA stood still). STOP clears the timer counter in two steps one M-cycle apart (bits 9 to 15, then 0 to 8), which puts the DIV-reset edges of the 4 KHz timer and the frame sequencer one M-cycle before those of the 262, 65 and 16 KHz timers. The APU gets a `frame_sequencer_lag` bit: in double speed the frame sequencer step is one M-cycle late while it is set; it flips at each switch into double speed and clears on APU power on. The model follows CGB C. AGE `spsw-tima-cgbBC`, `spsw-stop-prefetch` and `spsw-ch2-lc-delay` now pass besides `spsw-div`; `spsw-tima-cgbE` fails by design and `spsw-mode0` fails for the reasons in [[CGB speed switch]].
- Color power-up state ([[model module]], [[Timer]]): `ModelSpec` gets the Cgb DIV counter 0x2674 (mooneye `boot_div-cgbABCDE` passes) and the DE and HL of a cartridge without the CGB flag (`boot_regs-cgb` passes); `Cpu::new` takes a `color_cart` flag. The PPU and APU start state, the `boot_hwio-C` registers and `vblank_stat_intr-C` need the compatibility mode or are not data and stay as before. `hdma_timing-C` was run again and is unchanged.
- Review fixes: an HBlank during the speed-switch pause no longer leaves a pending HDMA block (same rule as HALT, `step_ppu` checks `stall_m_cycles`; test `hblank_dma_copies_inside_hblank_around_a_speed_switch`; a block queued just before the pause is copied in parallel with it, each stalled M-cycle using one of the 0x8000), and a DIV write now goes through `clock_frame_sequencer`, so in double speed with the lag set its step is deferred one M-cycle. The four AGE ROMs still pass.
- Tests ([[Test suites]], [[Test results]]): `age_speed_switch_roms_pass` and `mooneye_cgb_boot_state_passes` in `tests/cgb.rs`; `speed_switch_during_drawing_keeps_every_line_and_stops_once` runs two frames because the old pause length was hard-coded in its single frame. `breakpoint_after_halt_stops_once` no longer races: the ROM polls the joypad and the test presses A after the debugger is attached (root cause: the ROM halted at its entry point before the attach, so `DebugControl` started with a halted CPU as its previous state and treated it as idle forever).

## M11, PR 4 of 4 (the Color in the debugger, merged as PR #15, merge `fd7065a`)

Milestone M11 ([[Roadmap]]): the last of four pull requests; with it M11 is complete. Merged as PR #15 (merge `fd7065a`). Visible change: on a `.gbc` game the Graphics tab of the desktop debugger shows the Color; on a DMG game it is exactly as before.

- Debug API in `gb-core` ([[machine module]], [[bus module]], [[ppu module]]): `GameBoy::vram_byte(bank, offset)` reads a byte of one 8 KiB VRAM bank whatever VBK selects, and `background_palette_ram()` and `object_palette_ram()` return the 64 bytes behind BCPD and OCPD (`PALETTE_RAM_BYTES`, exported from the crate root). No side effects, no PPU blocking. On the Dmg model and without the `cgb` feature bank 1 reads as bank 0 and the palette RAM is all zero; an offset beyond the bank reads 0xFF.
- Snapshot ([[gb-desktop debugger overview]]): `DebugSnapshot` gains a `VideoSnapshot` (model, both VRAM banks, both palette RAMs; 16,512 bytes) in the new `debugger/video.rs`.
- Viewer ([[gb-desktop debugger graphics module]]): on the Cgb model the pictures are built from the two banks and the palette RAMs of the snapshot (the 64 KiB slice shows only the bank VBK selects) in the new `decode_cgb.rs` and the `_cgb` functions of `sprite_decode.rs`. Background and Window apply the tile attributes (palette, bank, X and Y flip) and the hover text adds palette, bank, flips and priority; Sprites use the OAM palette and tile bank and show `OBJn Bm` instead of OBP0 and OBP1; Tiles show bank 0 and bank 1 side by side, with Plain, BG0-BG7 and OBJ0-OBJ7 as the palette and a strip of the 16 palettes with their raw RGB555 values on hover. The background counts as always enabled on the Color (LCDC bit 0 is the object priority there). Each view branches once per picture on `VideoSnapshot::is_color`; the Dmg paths are unchanged.
- Tests ([[Test suites]], [[Test results]]): `video_debug_api_reads_both_vram_banks_and_the_palette_ram` and `video_debug_api_on_dmg_reads_bank_zero_and_empty_palette_ram`; in `graphics/tests.rs` a synthetic Color scene (attributes, both banks, both palette RAMs) whose viewer pictures of background, window and sprites equal the rendered frame pixel for pixel, and a `cgb-acid2` test that shows bank 1 tiles that differ from bank 0 and compares the viewer with the frame in the rows where the ROM leaves the registers alone.
- Known gaps: the snapshot shows the registers and memory at one moment, and `cgb-acid2` changes them in the middle of a frame, so only rows 7 to 39 of its frame agree with the viewer; no model of the ten-sprites-per-line limit or of priority between layers and sprites; no DMG compatibility palettes (the Color model has no monochrome mode yet).
- Vault and docs: changed [[gb-desktop debugger graphics module]], [[gb-desktop debugger overview]], [[Using the debugger]], [[machine module]], [[Roadmap]], [[Home]], [[Test suites]], [[Test results]], `README.md` and `docs/ARCHITECTURE.md`. PR 3 is recorded as merged (PR #14, merge `152a05f`).

## M11, PR 3 of 4 (CGB sound differences)

Milestone M11 ([[Roadmap]]): the third of four pull requests; merged as PR #14 (merge `152a05f`). Visible change: none in the apps beyond CGB games hearing the Color's sound behaviour; the Dmg model sounds exactly as before.

- Console model data: `ModelSpec` gains `sound: SoundQuirks { length_follows_power, wave_access_window }`; `SystemBus::new` hands it to `Apu::new` (was `new_dmg`). The flags are read only on register accesses and NR52 power off, so the per-sample path is unchanged ([[model module]], [[apu module]], [[bus module]]).
- Cgb differences: powering the APU off also zeroes the length counters and NRx1 writes are ignored while off; while channel 3 plays, the CPU reads and writes the byte being played at any time and a retrigger does not corrupt wave RAM ([[APU]]).
- PCM12 (FF76) and PCM34 (FF77): read-only digital outputs of the four channels, Cgb model only, open bus on the Dmg model ([[CGB registers]], [[Memory map]]).
- Tests ([[Test suites]], [[Test results]]): blargg `cgb_sound` 01-12 pass on `Model::Cgb` (08 to 12 failed before the change); `pcm_registers_expose_the_channel_outputs_on_cgb_only`. The cartridge-RAM runner in `tests/blargg.rs` took the signature as the end of the run and so let the `dmg_sound` tests pass without running; it now waits for the running status first. The `dmg_sound` results reported since M6 were therefore not actually checked by the old runner; all twelve now pass for real.
- Known gaps: the Cgb model starts with the DMG post-boot APU state and zeroed wave RAM; the PCM values are the channel outputs of the last catch-up, not checked over time by any ROM; other CGB sound details that `cgb_sound` does not check are not modelled.
- Vault and docs: changed [[APU]], [[apu module]], [[model module]], [[bus module]], [[CGB registers]], [[Memory map]], [[gb-core overview]], [[Roadmap]], [[Home]], [[Test suites]], [[Test results]], `README.md` and `docs/ARCHITECTURE.md`. PR 2 is recorded as merged (PR #13, merge `5c33499`).

## M11, PR 2 of 4 (CGB colour picture, CGB DMA, hosts)

Milestone M11 ([[Roadmap]]): the second of four pull requests; merged as PR #13 (merge `5c33499`). Visible change:
`gb-desktop` and `gb-web` build `gb-core` with the `cgb` feature, so a `.gbc` game starts in colour; a DMG game stays grey on the
Dmg model.

- Palettes: BCPS/BCPD (FF68/FF69) and OCPS/OCPD (FF6A/FF6B), 64 bytes each, auto-increment, access blocked in mode 3 (a blocked
  write still moves the index), colours stored as RGB555 straight into `Pixel`, no colour correction; OPRI (FF6C) selects the
  object order (fixed by the model after boot; writes are ignored) ([[CGB palettes]], [[ppu module]]).
- Colour renderer in `ppu/render_cgb.rs`: tile attributes from VRAM bank 1 (palette, bank, flips, priority), object palette and
  tile bank from OAM bits 0-3, object order by OAM index when OPRI bit 0 is 0, LCDC bit 0 as master priority, the window no longer
  tied to LCDC bit 0 on the Cgb model. `render_scanline` branches once per line on `cgb_mode`; the DMG loops are unchanged
  except that background, window and tile spans share a small `TileMapSpan` ([[PPU rendering]]).
- CGB DMA in the new `hdma` module (FF51-FF55): general-purpose and HBlank transfers, masks, FF55 read-back, stop, LCD off and HALT
  behaviour ([[CGB DMA]], [[hdma module]]). The bus stall of PR 1 now has two kinds: the speed switch stall (timer, serial and OAM
  DMA stand still) and the DMA stall (only the CPU waits) ([[bus module]], [[machine module]]).
- CI: with the apps enabling the feature, workspace builds always have it, so the DMG-only clippy and test steps now run with
  `-p gb-core`.
- Tests ([[Test suites]], [[Test results]]): `cgb-acid2` matches its reference picture pixel for pixel; same-suite `dma/gbc_dma_cont`,
  `gdma_addr_mask`, `hdma_lcd_off`, `hdma_mode0`, `ppu/blocking_bgpi_increase` and mealybug `dma/hdma_during_halt-C` pass; mealybug
  `dma/hdma_timing-C` does not (44 of 56 result bytes match).
- Known gaps: a CGB DMA byte written to VRAM during mode 3 is dropped (hardware writes it with revision-specific bus conflicts); OAM DMA and CGB DMA running together do not interfere; turning the LCD off while an HBlank DMA is armed outside HBlank does not copy a block at that moment; `hdma_timing-C` (a phase of about two dots between the LCD start and the HBlank that the STAT and FF55 reads see);
  no DMG compatibility mode for monochrome games on the Color model; no colour correction; mid-scanline palette and attribute changes
  are not seen (the line is drawn when mode 3 ends); the extra HBlank DMA M-cycle is taken from two test ROMs, not from Pan Docs.
- `size_of GameBoy`: 19,488 bytes without the feature, 52,376 with it.
- Vault and docs: new notes [[hdma module]], [[CGB palettes]] and [[CGB DMA]]; changed [[ppu module]], [[bus module]], [[machine module]],
  [[CGB registers]], [[PPU rendering]], [[Memory map]], [[gb-core overview]], [[video module]], [[Roadmap]], [[Test suites]], [[Test results]]
  and `docs/ARCHITECTURE.md`.

## M11, PR 1 of 4 (CGB machine base)

Milestone M11 ([[Roadmap]]): the first of four pull requests, merged as PR #12 (merge `4faa526`). No visible
change for users: hosts do not enable the new `cgb` cargo feature, and without it the core behaves as before.

- New cargo feature `cgb` in `gb-core` (off by default) and the public `Model { Dmg, Cgb }` ([[model module]],
  [[ADR-0013 Console model as runtime data behind a cargo feature]]). `GameBoy::new` keeps its signature and picks Cgb when header
  byte 0x0143 has bit 7 set and the feature is on; `GameBoy::with_model` forces a model and `model()` returns it;
  `CartridgeHeader::supports_cgb()` exposes the flag ([[Cartridge header]]). Per-model values (boot registers, DIV counter, SC,
  DMA register, the zero-checksum flag rule) moved into `ModelSpec`, so the zero-checksum rule now applies to the Dmg model only.
- On the Cgb model: WRAM in eight banks (SVBK FF70, also through echo RAM and the OAM DMA source), VRAM in two banks (VBK FF4F,
  the renderer still reads bank 0), KEY1 and the speed switch through STOP, double speed for the CPU, timer, serial port and OAM
  DMA with the PPU, APU, cartridge clock and the cycle count returned to hosts on the fixed clock, the frame sequencer from DIV
  bit 13, the serial fast clock, FF72-FF75 and RP as plain registers, FF4C reading 0xFF and the CGB post-boot registers
  ([[cgb module]], [[CGB registers]], [[CGB speed switch]]). HDMA, palettes, OPRI and PCM registers stay open bus. A held selected
  button makes an armed STOP enter HALT instead of switching ([[joypad module]]). On the Dmg model all these addresses behave as before.
- The speed-switch pause is a stall in the bus: `GameBoy::step` runs one stalled M-cycle per call, so lines, audio and the frame end
  are delivered during it, and `run_until` calls `stop` only after the stall ([[bus module]], [[machine module]]). Review found two
  defects fixed before this entry: the zero-checksum rule ran on the Cgb model, and the pause ran inside one CPU step, which lost
  scanlines.
- CI runs clippy and the tests with `--features gb-core/cgb` and builds `gb-core` with the feature for the two thumb targets and wasm32.
- Tests ([[Test suites]], [[Test results]]): the DMG suites force `Model::Dmg` and pass with and without the feature; with the feature
  blargg `cpu_instrs`, `instr_timing` and `mem_timing` pass on Cgb; a hand-written ROM checks banks, register masks and the speed
  switch (twice the CPU work and DIV per frame, frame length 70,224, every line delivered, `stop` called once, a held button blocks the
  switch); model selection from the header flag; one of six AGE speed-switch ROMs passes.
- Known gaps: five AGE speed-switch ROMs fail (`spsw-ch2-lc-delay-cgbBCE`, `spsw-mode0-cgbBCE`, `spsw-stop-prefetch-cgbBCE`,
  `spsw-tima-cgbBC`, `spsw-tima-cgbE`; not investigated); the pause length and interrupts during the pause; the PPU keeps drawing
  normally during the pause (hardware shows black lines in some modes); OAM DMA from pages 0xE0-0xFF reads the WRAM mirror; a held
  button with a pending interrupt on STOP; no DMG compatibility mode; the CGB initial DIV is the DMG value; 0xFEA0-0xFEFF reads 0.
- `size_of GameBoy`: 19,472 bytes without the feature, 52,240 with it.
- Vault and docs: new notes [[model module]], [[cgb module]], [[CGB registers]], [[CGB speed switch]] and
  [[ADR-0013 Console model as runtime data behind a cargo feature]]; changed [[bus module]], [[cpu module]], [[machine module]], [[timer module]],
  [[serial module]], [[ppu module]], [[dma module]], [[joypad module]], [[cartridge module]], [[gb-core overview]], [[Memory map]],
  [[Cartridge header]], [[Timer]], [[Serial port]], [[OAM DMA]], [[SM83 CPU]], [[ADR-0007 Post-boot state instead of a boot ROM]],
  [[Roadmap]], [[Home]], [[Test suites]], [[Test results]]; `docs/ARCHITECTURE.md`.

## M9, PR 3 of 3 (graphics viewer, merged as PR #11, merge `5333e4e`)

Milestone M9 ([[Roadmap]]): the last of three pull requests; M9 is complete with it.

- The debugger window's central area gets two tabs, Code and Graphics ([[gb-desktop debugger window module]]). Graphics
  has four sub-views, all read only and DMG only, from the snapshot of the registers and memory ([[gb-desktop debugger graphics module]]):
  Tiles (384 tiles, a palette choice Plain, BGP, OBP0 or OBP1, hover with address, number and ids in both modes),
  Background and Window (the full 256 x 256 map with map, tile data area, position and LCDC state, a red outline of the
  visible area, hover with column, row, map address, tile id and tile address) and Sprites (the 40 OAM entries in a
  scrollable grid, flips and palette applied, entries that are not on screen dimmed, including all of them when objects are disabled or the LCD is off, with a status line above the grid). One zoom slider serves the first three.
- Decoding is pure (no egui) in `decode.rs` and `sprite_decode.rs`; the few PPU bit rules are repeated there on purpose
  because the PPU internals stay private in `gb-core`. Textures are rebuilt only for the visible sub-view and only when
  the snapshot or a selector changes, and updated in place.
- The outline is drawn only for an enabled layer while the LCD is on; hovering the very edge of an image gives no cell; the scroll position of the Graphics tab survives a ROM change; the debugger window has a minimum size of 700 x 400.
- Tests ([[Test suites]], [[Test results]]): the decoded background and window, and the sprites, are compared with the pixels
  the emulator renders for a small ROM; arbitrary memory never panics and gives images of the right size.
- Limitations: registers as of the snapshot, so mid-frame effects (dmg-acid2) are not visible; no model of the
  ten-sprites-per-line limit or of priority between sprites. Checked on a virtual X display with dmg-acid2; not checked
  with a commercial game, on Windows, macOS or a native Wayland session.
- Vault and docs: new note [[gb-desktop debugger graphics module]]; changed [[gb-desktop debugger overview]],
  [[gb-desktop debugger window module]], [[gb-desktop overview]], [[Using the debugger]], [[Roadmap]], [[Home]],
  [[Test suites]], [[Test results]]; `docs/ARCHITECTURE.md` and the README.

## M9, PR 2 of 3 (merged as PR #10, merge `51592f8`)

Milestone M9 ([[Roadmap]]): the second of three pull requests, the debugger window of the desktop app.

- Menu Debug > Debugger opens a separate native window ([[gb-desktop debugger window module]], [[Using the debugger]]):
  toolbar with Pause or Resume (F5), Step into (F11), Step over (F10) and Run one frame; registers, flags, IME and CPU
  mode; a disassembly list with breakpoints set by a click, wheel scrolling by instructions (backwards too) and a hex
  "Go to"; a breakpoint list; a read-only memory view of the whole address space with a "Go to".
- `gb-host`: `RgbaVideoSink::render_until(gb, audio, stop) -> RunOutcome` on top of `GameBoy::run_until`;
  `render_frame` is the same call with a callback that never stops. Whether a line was delivered survives a stop in
  the middle of a frame: the frame turns white only when it finishes with no line delivered ([[gb-host overview]]).
- Stop rules in `debugger/control.rs` ([[gb-desktop debugger control module]]): the callback runs after every CPU step;
  idle steps of a halted or locked CPU never stop; a breakpoint stops a non-idle step that ends on it; step over of a
  CALL or RST runs to the return address at the same or a higher SP; a halted or locked CPU gets a plain step.
- `session/debug.rs` and `session.rs` ([[gb-desktop session module]]): `Command::Debug(DebugCommand)`, a
  `DebugSnapshot` (CPU snapshot and 65,536 bytes from `peek`) shared through `UiLink` while attached. Changing to
  paused publishes the snapshot, then stores the paused flag (release), then saves the battery; the window reads the
  flag (acquire) before the snapshot. A breakpoint pauses through `set_paused(true)`, with one publish.
- Disassembly through the crate `gb-disass-rs` 2.1.3 (MIT) wrapped in `disassembly.rs`
  ([[gb-desktop debugger disassembly module]]): no own decoder, because a library covers the instruction set;
  `yaxpeax-sm83` decoded 0xCA wrongly and `egui_memory_editor` targets an older egui. The wrapper handles 0xFFFF,
  illegal opcodes, the length of `stop` and the absolute target of `jr` ([[Toolchain and crates]]).
- Fixes found in review of this PR: the wheel did not scroll over a row (hit test), the window kept the snapshot of
  the last frame after a pause (publish order), a row id built from the row index could toggle another address after
  scrolling, memory rows wrapped in a narrow window, step over on a halted CPU could start a run that never ends.
- Tests ([[Test suites]], [[Test results]]): disassembly lengths against the core and literals, two session tests through
  `EmulatorHandle` (breakpoint, step, step over, detach; a breakpoint after HALT) and one `gb-host` test of
  `render_until` against `render_frame`.
- Known limitations are in [[gb-desktop debugger overview]]. Checked by hand on a virtual X display; not checked on
  Windows, macOS or a native Wayland session.
- Vault and docs: new notes [[gb-desktop debugger overview]], [[gb-desktop debugger control module]],
  [[gb-desktop debugger disassembly module]], [[gb-desktop debugger window module]], [[Using the debugger]]; changed
  [[gb-desktop overview]], [[gb-desktop app module]], [[gb-desktop emulator module]], [[gb-desktop session module]],
  [[gb-host overview]], [[Roadmap]], [[Home]], [[Test suites]], [[Test results]], [[Development]], [[Toolchain and crates]]; `docs/ARCHITECTURE.md` and the README.

## M9, PR 1 of 3 (merged as PR #9, merge `f8de162`)

Milestone M9 ([[Roadmap]]): the debugger in the desktop app, delivered as three pull requests. This entry is PR 1 of 3:
the debug API in the core and the refactor of the desktop emulator thread. There is no visible change in the app.

- `gb-core` gets a debug API ([[machine module]]): `cpu_state()` returns a `CpuSnapshot` (registers, `ime`, `CpuMode`),
  `peek(address)` reads the memory map without side effects (no time passes; VRAM and OAM are returned even while the
  PPU blocks them or OAM DMA is active; APU registers show the state of the last catch-up) and `run_until` runs like
  `run_frame` and calls a stop callback after every CPU step ([[bus module]], [[ppu module]], [[apu module]],
  [[cpu module]]). The types are in `src/debug.rs`.
- `run_frame_inner` keeps the length of an unfinished LCD-off frame in `GameBoy::frame_cycles`, so stopping and
  resuming does not change emulation; before, a stopped frame with the LCD off ran a full 70,224 cycles after each
  resume. `run_frame` and `skip_frame` behave as before.
- The desktop emulator thread moved to the new `session.rs` ([[gb-desktop session module]]): `Session` with its
  commands, pacing, battery and audio state; `emulator.rs` keeps `EmulatorHandle` and the start-up code
  ([[gb-desktop emulator module]]). `wait_for_audio` is simpler with the same behaviour. The duplicated clock constants
  are gone.
- Tests: three tests in `crates/gb-core/tests/debug_api.rs` ([[Test suites]]).
- Review: the Codex loop ended with PASS in round 3.
- Speed: no measurable slowdown. 12 alternating runs on dmg-acid2: median 528 frames per second on `master` and 520 with
  this PR, spread 405 to 694 on a busy machine.

## M8 (merged as PR #8, merge `e3e24db`)

Milestone M8 ([[Roadmap]]): the browser build. Implemented on 2026-12-17 on `feature/m8-browser`; merged into `master` as PR #8 (merge
`e3e24db`).

- New crate `crates/gb-host` ([[gb-host overview]]): the `.sav` encoding and decoding, the autosave timing, the pause
  clock and the RGBA frame sink moved out of `gb-desktop`, so that both hosts use the same code. It reads no clock; the
  caller passes the time in. The desktop app uses it with unchanged behaviour ([[gb-desktop emulator module]],
  [[gb-desktop battery module]]); `LoadedRtc` became `gb_host::save::SavedRtc`.
- New crate `apps/gb-web` ([[gb-web emulator module]]): the wasm-bindgen class `Emulator` and the pacing in
  `src/pacing.rs`. With audio it fills the audio queue to a target of 3 to 8 frames that follows the longest recent
  interval between calls; without audio it follows the wall clock.
- New page `apps/gb-web/www` (TypeScript, Vite, pnpm; [[gb-web overview]]): ROM loading by dialog or drag-and-drop, canvas
  picture, AudioWorklet sound, keyboard and gamepad, pause, saves in IndexedDB under the ROM's SHA-256, `.sav` export
  and import in the desktop's format.
- Decision: [[ADR-0012 Browser pacing audio transport and saves]]. Samples go to the worklet by `postMessage`, because
  `SharedArrayBuffer` needs response headers that static hosting cannot set. Pauses are measured in Unix time, because
  `performance.now()` can stop while the computer sleeps.
- CI: new job `web` that builds the WebAssembly package and the page and checks formatting ([[Development]]).
- Tests ([[Test suites]], [[Test results]]): three native `gb-web` tests, the `gb-host` module test and a save round trip;
  the 44-byte footer test moved to `gb-host`. The page was checked with a local headless Chromium script,
  including a simulated gamepad and a dropped ROM file. No human has played it in a browser yet; a real gamepad and the
  left stick have not been tried.
- Review: the Codex loop ended with PASS after the simplification pass.
- Vault updated for M8: new notes [[gb-host overview]], [[gb-web overview]], [[gb-web emulator module]],
  [[gb-web main module]], [[gb-web audio module]], [[gb-web audio-processor module]], [[gb-web input module]],
  [[gb-web storage module]], [[ADR-0012 Browser pacing audio transport and saves]]; changed [[gb-desktop overview]],
  [[gb-desktop app module]], [[gb-desktop emulator module]], [[gb-desktop audio module]],
  [[gb-desktop battery module]], [[gb-core overview]], [[RTC]], [[ADR-0004 Browser host without egui]],
  [[ADR-0011 RTC on emulated time and BGB footer saves]], [[Test suites]], [[Test results]], [[Development]],
  [[Toolchain and crates]], [[Glossary]], [[Roadmap]], [[Home]].

## 2026-12-16 — M7 (PR #7, merge 48bc9c9)

Milestone M7 ([[Roadmap]]): the MBC2, MBC3 (with RTC) and MBC5 mappers. Implemented on 2026-12-16; merged into `master`
as PR #7 (merge commit `48bc9c9`).

- New mappers ([[cartridge module]]): [[MBC2]] (types 0x05, 0x06; built-in 512 half-byte RAM, address bit 8 selects
  the register), [[MBC3]] (types 0x0F to 0x13; MBC30 is detected when the ROM is larger than 2 MiB or the RAM larger than
  32 KiB, and then both bank registers widen: ROM 8 bits, RAM 3 bits) and [[MBC5]]
  (types 0x19 to 0x1E; 9-bit ROM bank, bank 0 allowed, RAM enable only on exactly 0x0A, rumble masks RAM bank bit 3).
- Real-time clock ([[RTC]], [[ADR-0011 RTC on emulated time and BGB footer saves]]): `cartridge/rtc.rs` with one
  clock step per 128 T-cycles (32,768 Hz), latch on 0x00 then 0x01, halt, a 9-bit day counter with carry, a seconds
  write that resets the sub-second counter, rollover at the register width. The bus ticks the cartridge every
  M-cycle; public API `GameBoy::rtc()`, `set_rtc(state)`, `advance_rtc(seconds)` and the public `RtcState` and
  `RTC_REGISTER_COUNT` ([[machine module]], [[bus module]]).
- Header validation ([[Cartridge header]]): the per-type `match` became a `MapperLimits::for_type` table with a
  maximum ROM size code and a `RamRule` per type (MBC2 RAM is always 512 bytes and the RAM code must be 0; MBC3
  codes 0 to 3 and 5; MBC5 + RAM up to code 5; rumble + RAM every code except 4); types without RAM in the name
  ignore the RAM code; new public `CartridgeHeader::has_rtc`.
- Shared `Mbc` trait refactor: `cartridge/banking.rs` defines the `Mbc` trait and shared helpers
  (`rom_bank_mask`, `ram_enable_requested`, `non_zero_bank`, `read_switchable_rom`, banked RAM access); the ROM-only
  cartridge (`rom_only.rs`) and MBC1 moved onto it with unchanged behaviour; `Mapper` is an enum of the five
  mappers selected by `Mapper::for_header`. Recipe: "How to add a mapper" in [[cartridge module]].
- Desktop ([[gb-desktop battery module]], [[gb-desktop emulator module]]): the MBC3 clock is saved after the RAM in
  the 48-byte BGB/VBA-M footer (5 current and 5 latched u32 little endian registers and a u64 Unix timestamp; the
  44-byte form with a u32 timestamp is also read; save length RAM, RAM + 44 or RAM + 48). On load the clock is
  advanced by the elapsed time (saturating); it is saved every 60 s (`RTC_SAVE_INTERVAL`) and forced on the running-to-paused
  transition and on exit (a repeated pause request while already paused saves nothing, because it would write the
  pause-start clock with a fresh timestamp); `PauseState` adds the paused time (with the sub-second remainder) unless the clock is halted.
- Tests ([[Test suites]], [[Test results]]): mooneye `emulator-only` `mbc1` (12 ROMs), `mbc2` (7) and `mbc5` (8);
  the `mbc3-tester` screenshot; `tests/rtc.rs` with `rtc3test` basic, range and sub-second writes and the
  `advance_rtc_public_api` test; desktop footer and RTC round-trip tests; `write_header_checksum` shared in
  `tests/common/mod.rs`. The mooneye `oam_dma/sources-GS` ROM, listed for M7 in the roadmap, is now in the
  `oam_dma` test of `tests/mooneye.rs` (it needs MBC5) and passes.
- Sources: Pan Docs and the gbdev wiki; GPL emulators are behaviour references only ([[Licence hygiene]]).
- Vault updated for M7: new notes [[MBC2]], [[MBC3]], [[MBC5]], [[RTC]], [[ADR-0011 RTC on emulated time and BGB footer saves]];
  changed [[Cartridge header]], [[MBC1]], [[cartridge module]], [[bus module]], [[machine module]],
  [[gb-desktop battery module]], [[gb-desktop emulator module]], [[Test suites]], [[Test results]], [[Roadmap]],
  [[Home]], [[gb-core overview]].

## 2026-12-16 — M6 (PR #6, merge 8785114)

Milestone M6 ([[Roadmap]]): the APU and audio-paced desktop. Implemented on 2026-12-16; merged into `master` as
PR #6 (merge commit `8785114`).

- APU in `gb-core` ([[apu module]], [[APU]]): square 1 with sweep, square 2, wave and noise channels; `Envelope`
  and `LengthCounter` shared by the channels; the frame sequencer at 512 Hz is driven by the timer's DIV bit-12
  falling edge (also on DIV writes), `frame_seq_step` is the next step ([[timer module]]). Catch-up model:
  `advance_to(now)` on APU register access, before each frame-sequencer step, after every CPU step inside
  `run_frame` and `skip_frame`, and at frame end. Channels are clocked only while NR52 power is on, pulse timers
  only while the channel is enabled. DMG post-boot APU state: NR52 = 0xF1, channel 1 enabled at volume 0 with the
  boot "ding" envelope finished, period 0x7C1, length disabled on all channels.
- DMG quirks implemented: extra length clock, trigger with zero length, sweep negate and overflow rules, NR43
  shift 14 or 15 stops the LFSR, envelope extra tick when triggered before step 7, zombie-mode NRx2 writes, a
  stopped envelope stays stopped, square trigger keeps the low two timer bits, wave RAM access window and trigger
  corruption, power off clears registers but keeps length counters (DMG) and wave RAM.
- Mixer: per-channel DAC model (DAC off contributes 0, on maps 0..15 to a signed value centred on 0), NR50 and
  NR51, a fractional-accumulator averaging downsampler, an i64 fixed-point high-pass filter with a coefficient
  that depends on the sample rate (cutoff about 15 Hz); sample rate clamped to 8,000-192,000 Hz.
- Public API change ([[machine module]], [[audio module]]): `GameBoy::new(rom, ram, sample_rate)`,
  `run_frame(&mut video, &mut audio)`, `skip_frame(&mut audio)`, `gb_core::audio::{AudioSink, NullAudio,
  MIN_SAMPLE_RATE, MAX_SAMPLE_RATE}`; 512-frame internal buffer; samples from plain `step` calls are delivered at
  the next frame call. `timer.tick()` now returns `TimerEvents { timer_interrupt, div_apu }` and `write_div`
  reports a DIV-edge ([[bus module]]).
- Tests ([[Test suites]], [[Test results]]): blargg `dmg_sound` 01-12 all pass through a cartridge-RAM result
  runner (signature DE B0 61 at 0xA001-0xA003, status at 0xA000, text from 0xA004); new `tests/audio.rs`
  (silence is exactly zero, about 803 samples per frame at 48 kHz, an enabled DAC on an untriggered channel
  decays to 0).
- Desktop ([[gb-desktop audio module]], [[gb-desktop emulator module]]): cpal 0.18 output (the default config when
  its rate and format are usable, otherwise a search over all handled formats for 48 kHz or the highest rate in
  range; every format convertible from i16), an rtrb 0.4 SPSC ring of 1 second, pacing = the wall clock per frame
  plus an audio-queue governor (target = max(3 GB frames, largest callback seen + 1 GB frame), wait above the
  target, skip the sleep below half), a 1 second stall watchdog; fatal stream errors mute and fall back to
  wall-clock pacing; `DeviceChanged` is nonfatal; mute on pause and stop. Decision:
  [[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]], which replaces the pacing of
  [[ADR-0009 Wall-clock pacing until the APU exists]].
- Build: Linux needs `libasound2-dev`; CI installs it together with `libudev-dev`. A pkg-config shim works when
  only `libasound.so.2` is present ([[Development]]).
- Review: 13 Codex rounds. Deliberately rejected: sub-sample duty phase after power-on, one callback of drained
  samples right after resume, and `step` samples being delivered at the next frame call. Lessons: pacing purely
  by the audio queue made video bursty; `rtrb::Producer::slots()` returns free slots, not queued ones.
- Vault updated for M6: new notes [[APU]], [[apu module]], [[audio module]], [[gb-desktop audio module]],
  [[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]; changed notes [[Roadmap]], [[Home]],
  [[Glossary]], [[gb-core overview]], [[machine module]], [[bus module]], [[timer module]], [[Timer]],
  [[Memory map]], [[gb-desktop overview]], [[gb-desktop emulator module]], [[Test suites]], [[Test results]],
  [[ADR-0005 No framebuffer in the core]], [[ADR-0009 Wall-clock pacing until the APU exists]], [[Development]],
  [[Toolchain and crates]].

## 2026-12-15 — M5 (PR #5, merge 940bb43)

Milestone M5 ([[Roadmap]]): the desktop app. Implemented on 2026-12-15; merged into `master` as PR #5 (merge
commit `940bb43`). Sebastian ran the
app (`cargo run -p gb-desktop -- .../dmg-acid2.gb`) on 2026-12-15 and the window showed the correct dmg-acid2
picture (the "Hello World!" face): manual check passed. The README now ticks M5 and its status line says M5.


- New crate `apps/gb-desktop` (workspace members are now `crates/*` and `apps/*`), depending on `gb-core` only,
  with eframe 0.38, gilrs 0.11 and rfd 0.18 ([[gb-desktop overview]]). Modules: [[gb-desktop app module]]
  (window, menus, drag-and-drop), [[gb-desktop emulator module]] (emulation thread, frames, pacing, save
  timing), [[gb-desktop input module]] (keyboard and gamepad), [[gb-desktop battery module]] (`.sav` files).
- UI: File (Open ROM through rfd, Close ROM, Quit), Emulation (Pause/Resume), View (scale 1 to 6, the window is
  resized to fit), drag-and-drop, NEAREST texture, white picture when the LCD is off, ROM errors shown in the
  window. Keyboard: arrows, X = A, Z = B, Enter = Start, Backspace = Select. Gamepad: positional (East = A,
  South = B), D-pad and left stick with a dead zone of 0.5.
- Battery saves: `.sav` next to the ROM (a ROM with extension `sav` in any case gets `.sav` appended); a
  symlinked `.sav` is resolved once and stores go to its target; an unusable existing save (wrong size, read
  error) is moved to `.bak` or `.bak.N`, only for regular files, otherwise saving is disabled for the session; a
  save is written to a temporary file created with `create_new` (removed on failure) and renamed; saves happen
  on stop, on pause and every 2 s when the RAM changed; problems show as a warning line, also after closing the
  ROM.
- Pacing: wall clock, deadline advanced by the T-cycles actually run at 4,194,304 Hz and reset when more than 4
  frames behind ([[ADR-0009 Wall-clock pacing until the APU exists]], approved by Sebastian 2026-12-15); M6
  switches to audio-buffer pacing.
- Tests ([[Test suites]], [[Test results]]): two unit tests in `gb-desktop` (battery store and load, the thread
  writing the `.sav` on stop). The window was not tested automatically.
- CI installs `libudev-dev` before building (gilrs needs the headers); `README.md` marks `apps/gb-desktop` as
  M5 and gives `cargo run --release -p gb-desktop -- path/to/rom.gb`; `docs/ARCHITECTURE.md` says the desktop
  app is paced by the wall clock until the APU exists ([[Development]]).
- Review: 4 Codex rounds with 17 accepted fixes. Rejected as out of scope: same-stem `.gb` and `.gbc` ROMs sharing
  one save (convention), two app instances on one ROM, FIFO or device paths, filename length limits, a ROM
  symlinked to its own `.sav`, a gamepad press and release within one UI frame, one stale frame when the LCD
  turns off mid-frame. Gates: aislop 100/100, dupehound 0 percent.
- Vault updated for M5: new notes [[gb-desktop overview]], [[gb-desktop app module]], [[gb-desktop emulator module]],
  [[gb-desktop input module]], [[gb-desktop battery module]], [[ADR-0009 Wall-clock pacing until the APU exists]];
  changed [[Roadmap]], [[Home]], [[gb-core overview]], [[Test suites]], [[Test results]], [[Development]],
  [[Toolchain and crates]].

## 2026-12-15 — licence note (PR #4, merge b581de9)

Licence note, 2026-12-15 (decision by Sebastian): mooneye-gb (GPL-3.0) is recorded as a behaviour-only
reference for M2. It was used only to cross-check the observed hardware behaviour of the timer, interrupt
dispatch and OAM DMA; no code was copied from it and the implementation was written from the observed behaviour
and the MIT-licensed test ROM sources. The open question in [[Licence hygiene]] is closed. The M2 notes no
longer call mooneye-gb a "design source" and no longer cite its files ([[Timer]], [[SM83 CPU]], [[OAM DMA]],
[[Joypad]], [[Glossary]], [[Development]]); the test ROM names are the primary sources. [[Roadmap]]: M3 merged,
M4 deferred, M5 next.

## 2026-12-15 — M3 (PR #3, merge c1dd823)

Milestone M3 ([[Roadmap]]): the DMG PPU. Merged into `master` as PR #3 (merge commit `c1dd823`).

- Docs: `README.md` status moved to M3, the crate row to M3 and the M3 roadmap line is ticked (DMG PPU with a
  scanline renderer; passes dmg-acid2, the blargg halt_bug and mem_timing-2 screenshots and the mooneye PPU
  timing tests). `docs/ARCHITECTURE.md` now lists the public `video` module in the dependency rules, documents
  `skip_frame` and the 70,224 T-cycle frame returned with the LCD off, adds a Timing bullet on the HALT model (a
  halted CPU reads the opcode every M-cycle, so leaving HALT costs no extra cycle), and says screenshot ROMs
  are compared with the reference PNGs (DMG frames as shade indices).

- PPU timing ([[ppu module]], [[PPU timing]]): `ppu.rs` was replaced by `ppu/mod.rs` (state machine) and
  `ppu/render.rs` (renderer). One dot per T-cycle, lines of 456 dots, mode 2 for dots 0-79 with an OAM scan,
  mode 3 from dot 80 with a length that depends on SCX, the window and the objects on the line, mode 0 for the
  rest, lines 144-153 mode 1. The PPU returns `PpuEvents { vblank, stat }` and the bus requests the interrupts,
  so `ppu` imports neither `interrupts` nor other peripherals ([[bus module]]).
- STAT and LYC: the STAT line is the OR of the enabled sources and the interrupt fires only on a rising edge;
  the mode-2 source also counts at the start of line 144; the LYC compare is re-evaluated on LYC writes.
- LCD on and off, access blocking: LCD off gives LY 0 and mode 0 and clears the frame flag and the pending
  line; the first line after enabling reports mode 0 during the OAM scan period. CPU access to OAM is blocked in
  modes 2-3 and to VRAM in mode 3; nothing is blocked with the LCD off; OAM DMA is never blocked and reads VRAM
  raw.
- Renderer ([[PPU rendering]]): the whole line is drawn when mode 3 ends with the register values at that
  moment; background, window with its internal line counter, 8x8 and 8x16 objects with flips, OBP0 and OBP1,
  BG-over-OBJ, DMG object priority.
- Video API (new [[video module]], public): `Pixel = u16`, `SCREEN_WIDTH`, `SCREEN_HEIGHT`, `DMG_SHADES`,
  `to_rgba8888`, `to_rgb565` and the `VideoSink` trait. `GameBoy::run_frame(&mut sink) -> u32` and
  `GameBoy::skip_frame() -> u32` ([[machine module]], [[ADR-0005 No framebuffer in the core]]).
- HALT model ([[cpu module]], [[ADR-0008 HALT exit without an extra fetch cycle]]): a halted CPU performs the
  opcode read every M-cycle, so leaving HALT has no extra fetch cycle. This fixed `di_timing-GS`,
  `halt_ime1_timing2-GS`, all `intr_2_*` ROMs and `intr_1_2_timing-GS`.
- Two more calibrations, each backed by a test: the STAT line and the LY == LYC flag freeze while the LCD is off
  (`stat_lyc_onoff`, round 2); the CPU-visible LY reads the next line from dot 452
  (`hblank_ly_scx_timing-GS`).
- Tests ([[Test suites]], [[Test results]]): new `tests/screenshots.rs` (dmg-acid2, blargg halt_bug, blargg
  mem_timing-2, a `skip_frame` test; `png` 0.18.1 dev-dependency), `tests/mooneye.rs` gained `di_timing-GS`,
  `halt_ime1_timing2-GS` and a `ppu` suite of 9 ROMs, `tests/common/mod.rs` gained the PNG loader and a frame
  sink. Not required and still failing: `ppu/intr_2_mode0_timing_sprites`, `ppu/lcdon_timing-GS`,
  `ppu/lcdon_write_timing-GS`. All earlier suites still pass. aislop 100/100, dupehound 0.0 percent.
- Known gaps decided out of scope in review: OAM DMA overlapping mode 2 uses an end-of-scan OAM snapshot; the DMG
  STAT-write spurious interrupt quirk; mid-line register writes (the whole line is drawn at once, by design,
  [[ADR-0003 M-cycle CPU and scanline PPU]]); WX = 0 with fine scroll shortening mode 3 by one dot; object
  penalties computed on the window tile grid; the WX = 166 full-width window glitch.
- Review: six Codex rounds with 13 accepted fixes (including a debug-build panic when the object size switched
  from 8x16 to 8x8 during mode 3, object and background priority, OAM DMA from VRAM in mode 3, and the
  `run_frame`, `skip_frame` and `step` interplay), then the code-simplifier split `ppu.rs` into `ppu/mod.rs` and
  `ppu/render.rs`. Method notes in [[Development]].
- Licence hygiene: mooneye-gb (GPL-3.0) was not used for M3; the sources were Pan Docs and the MIT-licensed
  mooneye-test-suite sources ([[Licence hygiene]]).
- Vault updated for M3: new notes [[PPU rendering]], [[video module]], [[ADR-0008 HALT exit without an extra fetch cycle]],
  [[Licence hygiene]]; changed notes [[PPU timing]], [[ppu module]], [[machine module]], [[cpu module]],
  [[bus module]], [[gb-core overview]], [[Test suites]], [[Test results]], [[Roadmap]], [[Development]],
  [[Home]].

## 2026-12-15 — M2 (PR #2, merge 17d3d68)

Merged into `master` as PR #2 (merge commit `17d3d68`, commit `4a8b0f2` "Add timer reload, OAM DMA and
joypad"). Milestone M2 ([[Roadmap]]): exact timer and interrupt timing, OAM DMA, joypad.

- Recon first: the M1 core was run against candidate ROMs with a throw-away probe program outside the repo.
  Already passing: blargg `instr_timing` and `mem_timing`, 9 of 13 mooneye timer ROMs, most mooneye interrupt
  ROMs. Failing: the TIMA reload delay (4 timer ROMs), `ie_push`, and about 12 instruction-timing ROMs that
  rely on OAM DMA. M2 was scoped by that list ([[Development]]).
- Timer ([[timer module]], [[Timer]]): `Timer::tick()` is now one tick per M-cycle (counter + 4) instead of a
  loop over T-cycles. After an overflow TIMA reads 0 for one M-cycle, then TMA is loaded and TIMER is
  requested in that reload cycle. A TIMA write in the reload cycle is ignored, a TIMA write in the overflow
  cycle cancels the reload and the interrupt, a TMA write in the reload cycle also lands in TIMA. This replaced
  `overflow_pending`. Primary sources: the test ROMs `timer/rapid_toggle`, `tima_reload`,
  `tima_write_reloading`, `tma_write_reloading`; the behaviour was cross-checked against mooneye-gb (behaviour
  reference only, no code taken, [[Licence hygiene]]).
- Interrupt dispatch ([[cpu module]], [[SM83 CPU]], [[Interrupts]]): interrupts are sampled during the opcode
  fetch cycle, after its tick. Root cause found with `rapid_toggle`: the old code sampled before the fetch and
  entered the handler one `DEC BC` late (BC = 0xFFD8 instead of 0xFFD9). Dispatch is now: the fetch read
  (discarded, PC unchanged), idle, idle, push PC high, sample IE and IF, push PC low, then the vector or
  0x0000. This implements `ie_push` rounds 1, 3 and 4: IE written by the high-byte push cancels, IE written by
  the low-byte push is too late, with two pending the other one is taken. Primary sources: the test ROM
  `acceptance/interrupts/ie_push` and its source comments; cross-checked against mooneye-gb (behaviour
  reference only, no code taken).
- OAM DMA (new [[dma module]], [[OAM DMA]], [[bus module]]): `dma.rs` holds register 0xFF46 and the state
  machine; the bus drives it at the start of every M-cycle, copies one byte per M-cycle, returns 0xFF for OAM
  reads and ignores OAM writes while active. Sources at 0xE000 and above mirror WRAM. FF46 reads back the last
  write (0xFF after boot). The dead DMA register was removed from `ppu.rs` ([[ppu module]]). Primary sources: the five
  mooneye OAM DMA ROMs; cross-checked against mooneye-gb (behaviour reference only, no code taken).
- Joypad (new [[joypad module]], [[Joypad]], [[machine module]]): public `Buttons` bitflags and
  `GameBoy::set_buttons`; P1 at 0xFF00 with select bits 4-5; the JOYPAD interrupt fires on a 1-to-0
  transition of P10-P13, evaluated on button changes and on P1 writes (Codex round 1 finding; the mooneye-gb behaviour
  reference treats it as "any key press", Pan Docs describes the line edge). The negative joypad test was
  mutation-checked.
- Tests ([[Test suites]], [[Test results]]): `tests/blargg_cpu_instrs.rs` was replaced by `tests/blargg.rs`
  (17 ROMs), `tests/mooneye.rs` (13 timer ROMs, 30 interrupt and instruction timing ROMs, 5 OAM DMA ROMs),
  `tests/joypad.rs` (3 tests) and shared helpers in `tests/common/mod.rs`. All 498,000 SingleStepTests
  vectors still pass; the suite runs in about 4 s.
- Moved out of M2 ([[Roadmap]]): `di_timing-GS` and `halt_ime1_timing2-GS` passed before M2 only because two
  errors cancelled (VBlank requested too early by the M1 line counter, interrupts sampled too late); they need
  exact VBlank timing and move to M3. `oam_dma/sources-GS` needs MBC5 and moves to M7. `boot_div-*`,
  `boot_hwio-*` (APU register reads, M6) and the `boot_regs` variants for dmg0, mgb and sgb are not targeted;
  the core models the DMG ABC post-boot state.
- Review: three Codex rounds (round 1: joypad edge rule; round 2: the negative joypad test cleared IF after
  the press, so it could not fail; round 3: clean), then a simplification pass (shared falling-edge helpers in
  timer and joypad, `Dma::next_transfer`, shared test helpers in `tests/common`, one parameterised joypad
  program). Gates: aislop 100/100, dupehound 0.0 percent.
- Docs: `README.md` status moved to M2 (ticked); `docs/ARCHITECTURE.md` gained the `dma` row, and its
  dependency rule lists `dma` among the peripherals and `Buttons` among the public types.
- Vault updated for M2: new notes [[OAM DMA]], [[Joypad]], [[dma module]], [[joypad module]]; changed notes
  [[Timer]], [[Interrupts]], [[SM83 CPU]], [[Memory map]], [[PPU timing]], [[timer module]], [[cpu module]],
  [[bus module]], [[machine module]], [[ppu module]], [[gb-core overview]], [[Test suites]], [[Test results]],
  [[Roadmap]], [[Glossary]], [[Home]], [[Development]].

## bdbc16d - 2026-12-14 - Add SM83 CPU, cartridge, bus and vault (PR #1)

Merged into `master` as PR #1 (merge commit `064b81f`, CI green). Milestone M1 ([[Roadmap]]): the first working
core, final state after six Codex review rounds and a simplification pass; the README ticks M1.

- Added the emulation core modules in `crates/gb-core/src`: `cpu/` (SM83 interpreter, ALU, CB prefix,
  registers), `bus.rs`, `cartridge/` (header parsing, ROM only and MBC1), `timer.rs`, `serial.rs`,
  `interrupts.rs`, `machine.rs` and a stub `ppu.rs`. Why: M1 needs a CPU that passes the instruction tests
  with M-cycle accuracy. Notes: [[gb-core overview]], [[cpu module]], [[bus module]], [[cartridge module]],
  [[timer module]], [[serial module]], [[interrupts module]], [[machine module]], [[ppu module]];
  hardware background in [[SM83 CPU]], [[Memory map]], [[Cartridge header]], [[MBC1]], [[Timer]],
  [[Serial port]], [[Interrupts]], [[PPU timing]].
- Public API: `GameBoy::new`, `step`, `take_serial_output`, `cartridge_ram`, plus the `CartridgeHeader` and
  `CartridgeError` re-exports. `docs/ARCHITECTURE.md` now says exactly that ("Only `GameBoy` (from `machine`)
  and the cartridge header types `CartridgeHeader` and `CartridgeError` are public.").
- Fixed in review (each confirmed in code first): `EI; EI` no longer restarts a pending enable; dispatch with
  the HALT bug armed clears the bug and pushes the HALT address; dispatch whose PC push overwrote IE with
  nothing pending jumps to 0x0000 (`CANCELLED_DISPATCH_VECTOR`) instead of panicking; a TIMA overflow caused by
  a DIV or TAC write raises TIMER on the next tick (`overflow_pending`); MBC1 bank count comes from the header
  ROM size; MBC1 rejects ROM above 2 MiB and RAM above 32 KiB; cartridges without a mapper accept ROM size
  code 0 (32 KiB) and RAM up to 8 KiB; types 0x00 and 0x01 have no RAM chip, so their header RAM size code is
  ignored and their RAM size is 0 (lenient: such ROMs are not rejected; reads give 0xFF, writes are lost); a serial transfer runs only while SC bits 7 and 0 are both set; the
  post-boot F register is 0xB0, or 0x80 when header byte 0x014D is 0x00 (applied in `GameBoy::new`). Notes:
  [[SM83 CPU]], [[Interrupts]], [[Timer]], [[MBC1]], [[Cartridge header]], [[Serial port]],
  [[ADR-0007 Post-boot state instead of a boot ROM]].
- Review loop: six Codex rounds in total. Round 6 found nothing in the core; two script findings were rejected
  (a fixture deleted by hand while `.pin` stays makes the tests fail loudly, fix is to delete `test-roms/` and
  rerun; an interruption between `rm` and `mv` removes the `.pin` with the directory, so the next run
  refetches).
- Review findings rejected for M1, recorded as known gaps: STOP does not reset DIV and is modelled as HALT
  (real STOP comes with the CGB speed switch in M11); MBC1M multicarts are not detected; SB changes only when
  the whole transfer ends; serial output is a single slot the host must drain after every step (a serial sink
  comes with `run_frame` in M3).
- Simplification pass: pair helpers `read_rr`/`write_rr` with `enum FourthPair { Sp, Af }`; `jump`,
  `jump_relative`, `call`, `ret` helpers; shared `low_field`/`middle_field` in `cpu/mod.rs`; the timer's
  `falling_edge_overflows` helper; `bus` imports `ROM_END`, `RAM_START`, `RAM_END` from `cartridge`. Gates:
  dupehound 0.0 percent, aislop 100/100.
- Added the tests: `cpu/tests.rs` (SingleStepTests runner with a cycle-recording bus, now asserting exactly 498
  files and 498,000 cases) and `tests/blargg_cpu_instrs.rs` (12 ROMs). Added `scripts/fetch-test-roms.sh`
  (pinned downloads; each part is downloaded, verified and extracted in a temp directory before the old directory is removed and the new one moved in; a `.pin` file per part so a pin change refetches). Notes:
  [[Test suites]], [[Test results]], [[ADR-0006 Test ROMs downloaded never committed]].
- CI (`.github/workflows/ci.yml`) now caches `test-roms` and runs the fetch script before `cargo test`
  ([[Development]]). `Cargo.toml` gained `[profile.dev] opt-level = 1` because the ROM tests are too slow
  unoptimised; the whole suite now runs in about 3 s. `crates/gb-core/Cargo.toml` gained `bitflags` 2.13
  (no default features) and the dev-dependencies `serde` 1.0.230 and `serde_json` 1.0.157; `Cargo.lock`
  resolved `bitflags` 2.13.2. `lib.rs` changed from `#![no_std]` to `#![cfg_attr(not(test), no_std)]` so the
  unit tests can use `std`.
- `README.md` status moved to M1 (ticked) and `docs/ARCHITECTURE.md` went from "proposed" to "approved on
  2026-12-14"; the `Bus` trait description changed from `read, write, tick` to `read, write, idle, pending
  interrupts`, the timing section says each `read`, `write` and `idle` is one M-cycle, and the public API
  sentence was made exact.
- Core starts in the post-boot state without a boot ROM ([[ADR-0007 Post-boot state instead of a boot ROM]]).
- Results: all SingleStepTests vectors pass except the skipped 0x10 and 0x76 files; all 12 `cpu_instrs`
  ROMs pass; the combined ROM ran 53.48 s of emulated time in 0.49 s in a release build before the review
  rounds ([[Test results]]).
- Known gaps for later milestones: no PPU rendering, no STAT modes, no LYC compare, no OAM DMA, VRAM and OAM
  always accessible, no joypad, no APU, no MBC2/3/5, no TIMA reload delay ([[Roadmap]]).
- Created this vault: [[Home]], [[Goals]], [[Roadmap]], [[Glossary]], seven ADRs, hardware and code notes,
  testing and research notes, [[Development]]; `.gitignore` gained two lines for Obsidian workspace files.
  Updated after the review rounds to match the final code.
- Decisions recorded from the 2026-12-14 planning session: [[ADR-0001 Rust with one no_std core]],
  [[ADR-0002 RP2350 as first handheld MCU]], [[ADR-0003 M-cycle CPU and scanline PPU]],
  [[ADR-0004 Browser host without egui]], [[ADR-0005 No framebuffer in the core]]; research in
  [[MCU performance]], [[Prior art]], [[Toolchain and crates]].

## 208a179 - 2026-12-14 - Add workspace skeleton and architecture document

Milestone M0 ([[Roadmap]]): the repository skeleton.

- Added the Cargo workspace (`resolver = "3"`, edition 2024, `members = ["crates/*"]`), the `gb-core` crate
  as an empty `no_std` library (`lib.rs` with the single line `#![no_std]`), workspace lints (`unsafe_code = "forbid"`, clippy
  `all` at warn) and release profile (`lto = true`, `codegen-units = 1`).
- Added `rust-toolchain.toml` pinning the toolchain and the three cross targets.
- Added CI: fmt, clippy with `-D warnings`, tests and the three cross builds (thumbv6m, thumbv8m.main,
  wasm32) that keep the core portable ([[Development]]).
- Added `docs/ARCHITECTURE.md` (goals, layout, module table, host API, timing, dependency rules, hosts,
  tests, conventions) and `README.md` with the roadmap. Why: fix the design before writing code
  ([[gb-core overview]], [[Goals]]).
