---
tags: [workflow, debugger, user]
updated: 2026-12-18
---

# Using the debugger

Part of [[Home]]. For the desktop app, since M9 ([[gb-desktop debugger overview]]; the graphics tab is PR 3 of 3; Game Boy Color support in M11, PR 4).

1. Start the app with a ROM (`cargo run --release -p gb-desktop -- path/to/rom.gb`) or load one.
2. Menu **Debug > Debugger** (enabled when a ROM is loaded) opens a second window. Choosing it again closes the window.
   Closing the window detaches the debugger; the game keeps its state (a paused game stays paused).
3. Toolbar and keys (while the debugger window has focus): **F5** pauses or resumes, **F11** steps into one instruction,
   **F10** steps over (a CALL or RST runs until it returns, anything else is a plain step), **Run one frame** runs to the end
   of the frame. The last three work only while paused.
4. Click a line of the disassembly to set or remove a breakpoint (red dot). The game pauses when it reaches one; the
   breakpoint list on the left has Go to (which also opens the Code tab) and Remove. Resuming from a breakpoint runs that instruction first.
5. The "Go to" fields above the disassembly and the memory view take a hex address (`1234`, `$1234` or `0x1234`); invalid
   text is ignored. The mouse wheel scrolls the disassembly by instructions.
6. The central area has two tabs, **Code** and **Graphics**. The toolbar, registers and breakpoints stay visible in both.
   Graphics follows the running game and works while paused ([[gb-desktop debugger graphics module]]):
   - **Tiles**: all 384 tiles; choose Plain, BGP, OBP0 or OBP1 as the palette; hover a tile for its address, number and ids.
   - **Background** and **Window**: the full 256 x 256 map with a line for map, tile data, position and LCDC state. A red
     outline marks the visible area (background, wrapping at the edges) or the part of the window that can show; there is
     no outline when the layer is disabled or the LCD is off (the line says "LCD off"). Hover a cell for column, row, map address, tile id and tile address.
   - **Sprites**: the 40 OAM entries with image, index, X, Y, tile, priority, flips and palette; entries with no pixel on
     screen, or all of them when objects are disabled or the LCD is off, are dimmed; a line above the grid gives the size
     and state. The scroll position of the Graphics tab is kept when a new ROM is loaded.
   - On a Game Boy Color game (`.gbc`, Color model) the tabs change: **Tiles** shows bank 0 and bank 1 side by side, the palette choice is Plain or BG0-BG7 and OBJ0-OBJ7, a strip shows the 16 palettes and hovering a swatch gives the RGB555 value; **Background** and **Window** are drawn with the tile attributes and the CGB colours and the hover text adds palette, VRAM bank, flips and priority; **Sprites** use the CGB palette and tile bank and show `OBJn Bm`. A DMG game looks exactly as before.
   - The zoom slider (1 to 6) applies to Tiles, Background and Window. The view shows the registers at the moment of the
     snapshot, so effects changed in the middle of a frame (as dmg-acid2 does) are not visible.
7. A new ROM starts with no breakpoints and on the Code tab. The window cannot be made smaller than 700 x 400.

Limits are listed in [[gb-desktop debugger overview]].
