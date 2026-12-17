---
tags: [workflow, debugger, user]
updated: 2026-12-17
---

# Using the debugger

Part of [[Home]]. For the desktop app, since M9 PR 2 of 3 ([[gb-desktop debugger overview]]).

1. Start the app with a ROM (`cargo run --release -p gb-desktop -- path/to/rom.gb`) or load one.
2. Menu **Debug > Debugger** (enabled when a ROM is loaded) opens a second window. Choosing it again closes the window.
   Closing the window detaches the debugger; the game keeps its state (a paused game stays paused).
3. Toolbar and keys (while the debugger window has focus): **F5** pauses or resumes, **F11** steps into one instruction,
   **F10** steps over (a CALL or RST runs until it returns, anything else is a plain step), **Run one frame** runs to the end
   of the frame. The last three work only while paused.
4. Click a line of the disassembly to set or remove a breakpoint (red dot). The game pauses when it reaches one; the
   breakpoint list on the left has Go to and Remove. Resuming from a breakpoint runs that instruction first.
5. The "Go to" fields above the disassembly and the memory view take a hex address (`1234`, `$1234` or `0x1234`); invalid
   text is ignored. The mouse wheel scrolls the disassembly by instructions.
6. A new ROM starts with no breakpoints.

Limits are listed in [[gb-desktop debugger overview]].
