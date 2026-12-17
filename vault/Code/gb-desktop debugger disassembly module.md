---
tags: [code, gb-desktop, debugger, disassembly]
updated: 2026-12-17
---

# gb-desktop debugger disassembly module

Part of [[Home]]; see [[gb-desktop debugger overview]]. File: `apps/gb-desktop/src/debugger/disassembly.rs` (240 lines,
about 100 of them tests). Pure functions: no egui, no machine, nothing is written.

## Wrapper over gb-disass-rs

The crate `gb-disass-rs` 2.1.3 (MIT, default features, no `symbols`) decodes one instruction from a `MemoryBus`. The
wrapper feeds it a byte source (a closure `Fn(u16) -> u8`, so a slice or `GameBoy::peek` both work) and fixes what the
crate gets wrong for this project:

- `decode` panics at address 0xFFFF (it adds 1 to the address), so that address is shown as `db $xx`.
- An illegal opcode makes `decode` return `Err`: shown as `db $xx`, length 1.
- `stop` is reported with length 1, but the CPU consumes 2 bytes: the wrapper uses 2.
- `jr` carries a signed offset: the wrapper replaces the operand with the absolute target (`jr $014e`) before rendering.
- Text is lower case with a comma and a space (`ld a, [hli]`).
- Reads wrap around at the end of memory like the CPU's PC does; a read outside the slice gives 0xFF. Nothing panics for
  any content or address.

## API

- `Instruction { addr, len, text, is_call }` with `bytes_text()` and `next_addr()` (wrapping). `is_call` is true for CALL
  and RST; step over uses it.
- `decode_with(read, addr)` and `decode_at(memory, addr)`; `listing(memory, start, count)` decodes forward.
- `previous_start(memory, top)`: for back from 8 down to 1 bytes earlier, decode forward and take the last instruction
  start before `top` if a decode lands exactly on `top`; if none does, `top - 1`. This is a guess, see
  [[gb-desktop debugger overview]].

## Tests

`length_matches_cpu_for_every_straight_line_opcode`: for every legal opcode that does not change control flow (a literal
exclusion list of 30 jump, call, return and restart opcodes) and for all 256 CB-prefixed opcodes, the length equals how far
the PC of a real `GameBoy` moves in one `run_until` step. `renders_known_instructions`: `jp z, $1234`, a backward `jr`,
`ldh [$ff44], a`, an illegal opcode, `stop`, address 0xFFFF and a read that wraps ([[Test suites]]).
