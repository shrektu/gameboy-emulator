---
tags: [code, serial]
updated: 2026-12-14
---

# serial module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/serial.rs` (64 lines). Hardware:
[[Serial port]].

## Responsibility

Model SB and SC well enough that a program can "send" bytes: the host sees them, and the transfer completes
after the right delay with a SERIAL interrupt.

## Type

```rust
pub(crate) struct Serial { sb: u8, sc: u8, cycles_left: u16, output: Option<u8> }
```

Methods: `new()`, `tick(t_cycles: u8) -> bool`, `read_sb`, `write_sb`, `read_sc` (OR 0x7E), `write_sc`,
`take_output() -> Option<u8>`.

## Behaviour

- `write_sc(value)` stores the value; when bit 7 and bit 0 are both set it records `sb` as the output byte and
  sets `cycles_left` to 4096; for any other value it sets `cycles_left` to 0, cancelling a running transfer.
- `tick` returns false when idle; otherwise it subtracts the T-cycles (saturating); at zero it sets SB to 0xFF
  in one step, clears SC bit 7 and returns true so the bus requests SERIAL.
- `take_output` hands the byte to the host exactly once. There is a single output slot, so the host must drain
  it after every step.

## Tests

None of its own; it is the output channel of every blargg test ([[Test suites]]).

## Known gaps

- No external clock, no link partner (M12).
- SB changes only when the whole transfer ends, not bit by bit (review finding rejected for M1).
- A serial sink replacing the single slot is planned with `run_frame` (M3).
- A transfer started while another is counting restarts the countdown and replaces the output byte.
- No module-level test yet.
