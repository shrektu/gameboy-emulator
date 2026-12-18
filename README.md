# gameboy-emulator

A Game Boy emulator written in Rust around one portable core: the same `no_std` crate runs on the
desktop, in the browser (WebAssembly) and on a handheld built on a microcontroller (RP2350 first,
STM32H7 second).

Status: M9. The DMG core passes dmg-acid2, the blargg screenshot, timing and `dmg_sound` ROMs, the mooneye timer, interrupt, DMA, PPU and MBC1/MBC2/MBC5 tests, `mbc3-tester` and `rtc3test`, and runs MBC1, MBC2, MBC3 (with RTC) and MBC5 cartridges in the desktop app (`apps/gb-desktop`) and in the browser (`apps/gb-web`), both with sound, keyboard, gamepad and battery saves. The desktop app has a debugger window with a graphics viewer. The browser page has been checked with a headless browser script only; nobody has played a game in it yet.

Game Boy Color (M11, done): both apps start a `.gbc` game in colour (the core's `cgb` feature is on there) with VRAM DMA, double speed and the Color's sound differences, `cgb-acid2` matches its reference picture and blargg `cgb_sound` passes. The desktop debugger's Graphics tab shows both VRAM banks, the CGB palettes and the tile attributes. The speed switch pauses only the CPU, for 0x8000 M-cycles of the new speed, and four of the six AGE `spsw-*` ROMs pass (`spsw-tima-cgbE` and `spsw-mode0` do not). A monochrome game runs grey on the Game Boy model by default; to see it as the Color shows it (the default compatibility palettes: green and blue background, light-red objects), tick "Monochrome games in colour" in the desktop app's Emulation menu or on the web page before loading the ROM (it applies to the next ROM and the running game is not restarted; the web page remembers the choice). The Color's per-title palettes are not available, so every game gets the same default palettes. The other known gaps are listed in the vault.

Save states (M12, in progress): the core can save the whole machine into a byte buffer and load it back (`save-state` cargo feature of `gb-core`, [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)); the apps do not use it yet.

## Layout

| Path | What | State |
| --- | --- | --- |
| `crates/gb-core` | emulation core (`no_std`, no allocator, no unsafe) | M7 |
| `crates/gb-host` | code shared by the desktop and browser hosts: save format, autosave, pause clock, RGBA frame | M8 |
| `apps/gb-desktop` | desktop app and debugger (eframe/egui, cpal, gilrs) | M7, debugger with graphics viewer M9 |
| `apps/gb-web` | WebAssembly library and demo page (wasm-bindgen, TypeScript) | M8 |
| `firmware/gb-console` | board-independent handheld firmware (Embassy, embedded-hal) | planned |
| `firmware/boards/*` | one thin binary per board | planned |
| `hardware/` | handheld PCB (KiCad) | planned |

The design and its rules are in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Build

The toolchain and the cross targets are pinned in `rust-toolchain.toml`; `rustup toolchain install`
fetches them.

Tests need the test ROMs and CPU vectors; `scripts/fetch-test-roms.sh` downloads them into `test-roms/`.

```sh
scripts/fetch-test-roms.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p gb-core --target thumbv6m-none-eabi
cargo build -p gb-core --target thumbv8m.main-none-eabihf
cargo build -p gb-core --target wasm32-unknown-unknown
```

Desktop app:

```sh
cargo run --release -p gb-desktop -- path/to/rom.gb
```

Debugger: **Debug > Debugger** (with a ROM loaded) opens a second window with the registers, a disassembly list, a
breakpoint list and a read-only memory view. F5 pauses and resumes, F11 steps into, F10 steps over (both only while
paused, while the debugger window has focus); a click on a disassembly line sets or removes a breakpoint, and the two
"Go to" fields take a hex address. The **Graphics** tab shows the tiles (with a palette choice), the background and window
maps (with the visible area outlined) and the 40 sprites, read only, from the registers and memory of the last snapshot; it
follows the running game and stays usable while paused.

## Browser page

Needs the Rust toolchain from above, `wasm-pack` 0.15, Node (version in `apps/gb-web/www/.node-version`) and
pnpm (version in the `packageManager` field of `package.json`).

```sh
cd apps/gb-web/www
pnpm install
pnpm build:wasm
pnpm dev
```

`pnpm dev` prints the local address to open. Run `pnpm build:wasm` again after changing Rust code. `pnpm build`
type-checks the page and writes a static site to `dist/`. The page works only on `localhost` or over HTTPS,
because browsers offer AudioWorklet and Web Crypto only there.

Click **Load ROM** or drop a ROM file on the page. If the browser blocks sound at first, click or press a key.

| Game Boy | Keyboard | Gamepad (standard layout) |
| --- | --- | --- |
| D-pad | arrow keys | D-pad or left stick |
| A | X | button 1 (right face button) |
| B | Z | button 0 (bottom face button) |
| Start | Enter | button 9 |
| Select | Backspace | button 8 |

Battery saves are kept in the browser (IndexedDB), one per ROM content. **Export save** downloads a `.sav` file
that the desktop app can read: put it next to the ROM under the same name (`game.gb` and `game.sav`).
**Import save** does the reverse; it replaces the stored save and restarts the game.

## Roadmap

- [x] M0: repository skeleton and CI
- [x] M1: cartridge (ROM only, MBC1), bus, SM83 CPU, basic timer and serial; passes blargg `cpu_instrs` and the SingleStepTests
- [x] M2: exact timer and interrupt timing, OAM DMA, joypad; passes blargg `instr_timing`, `mem_timing` and the mooneye timer, interrupt and OAM DMA tests
- [x] M3: DMG PPU with a scanline renderer; passes `dmg-acid2`, the blargg `halt_bug` and `mem_timing-2` screenshots and the mooneye PPU timing tests
- [ ] M4: speed measurement of the headless core on RP2350 and RP2040 dev boards; picks the handheld MCU
- [x] M5: desktop app with video, input and battery saves
- [x] M6: APU and audio-paced timing; passes blargg `dmg_sound`
- [x] M7: MBC2, MBC3 with RTC, MBC5
- [x] M8: browser build
- [x] M9: debugger in the desktop app
- [ ] M10: handheld firmware on a dev board with LCD, I2S audio, SD card and ROM menu
- [x] M11: Game Boy Color; passes `cgb-acid2` (colour picture, CGB DMA, double speed, APU differences and debugger support done; known gaps in the vault)
- [ ] M12: save states and link cable
- [ ] M13: handheld PCB

## ROMs

The repository contains no commercial ROMs and no Nintendo boot ROM, and none will be added. Test ROMs
are downloaded, never committed.
