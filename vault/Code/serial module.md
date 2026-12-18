---
tags: [code, serial]
updated: 2026-12-17
---

# serial module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/serial.rs` (84 lines). Hardware:
[[Serial port]].

## Responsibility

Model SB and SC well enough that a program can "send" bytes: the host sees them, and the transfer completes
after the right delay with a SERIAL interrupt.

## Type

```rust
pub(crate) struct Serial { sb: u8, sc: u8, cycles_left: u16, output: Option<u8>, fast_clock: bool }
```

Methods: `new(control, fast_clock)` (values from `ModelSpec`, [[model module]]), `tick(t_cycles: u8) -> bool`, `read_sb`, `write_sb`, `read_sc` (OR 0x7E, or 0x7C when `fast_clock`), `write_sc`,
`take_output() -> Option<u8>`.

## Behaviour

- `write_sc(value)` stores the value; when bit 7 and bit 0 are both set it records `sb` as the output byte and
  sets `cycles_left` to 4096, or to 128 when `fast_clock` is set and SC bit 1 is set (the CGB fast clock, M11); for any other value it sets `cycles_left` to 0, cancelling a running transfer.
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

## M11, PR 1

`new` takes the initial SC value and the fast-clock flag from `ModelSpec`: Dmg gets SC 0x00 and no fast clock, Cgb gets SC 0x03 and the fast clock. Without the fast clock SC bit 1 is unused and reads 1. The bus ticks the serial port by 4 per M-cycle on the CPU clock, so a transfer is twice as fast in real time in CGB double speed and stands still during a stall ([[bus module]]).
