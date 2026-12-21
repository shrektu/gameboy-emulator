---
tags: [code, serial]
updated: 2026-12-21
---

# serial module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/serial.rs`. Hardware:
[[Serial port]].

## Responsibility

Model SB and SC well enough that a program can "send" bytes: the host sees them, and the transfer completes
after the right delay with a SERIAL interrupt. Since M12 PR 3 it can also exchange bytes with a second console through the host ([[ADR-0015 Link cable over TCP]]).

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

- Since M12 PR 3 an external clock and a link partner work through the host; the wire is never modelled bit by bit.
- SB changes only when the whole transfer ends, not bit by bit (review finding rejected for M1).
- A serial sink replacing the single slot is planned with `run_frame` (M3).
- A transfer started while another is counting restarts the countdown and replaces the output byte.
- No module-level test yet.

## M11, PR 1

`new` takes the initial SC value and the fast-clock flag from `ModelSpec`: Dmg gets SC 0x00 and no fast clock, Cgb gets SC 0x03 and the fast clock. Without the fast clock SC bit 1 is unused and reads 1. The bus ticks the serial port by 4 per M-cycle on the CPU clock, so a transfer is twice as fast in real time in CGB double speed and stands still during a stall ([[bus module]]).

## M12, PR 3 (link port)

```rust
pub(crate) struct Serial { sb, sc, cycles_left, output, fast_clock, link: LinkPort }   // link is not saved
struct LinkPort { attached: bool, waiting: bool, outgoing: Option<u8>, answer: Option<u8> }
pub(crate) struct Received { reply: u8, interrupt: bool }
```

- Host API on `GameBoy` ([[machine module]], [[bus module]]): `set_link_attached(bool)`, `take_link_transfer() -> Option<u8>`, `receive_link_transfer(u8) -> u8`, `receive_link_answer(u8)`.
- Detached (the default) nothing changes: `waiting` stays false, a transfer ends after its cycles with SB 0xFF and `take_serial_output` still works (blargg and mooneye read their text through it).
- Attached, `write_sc` with bit 7 and bit 0 set also sets `link.waiting`, clears an old answer and puts SB in `outgoing`. `tick` counts the cycles down as before; at zero a non-awaiting transfer ends with 0xFF, an awaiting one ends only when an answer is stored (SB gets it, bit 7 clears, SERIAL), so a transfer is never faster than 4096 cycles (128 with the fast clock) and the CPU is never stopped. Writing SC without the start bits cancels the wait and drops `outgoing` and the answer.
- `receive_link_transfer`: with the link attached and SC bit 7 set and bit 0 clear it answers with the old SB, stores the master's byte, clears bit 7 and requests SERIAL; otherwise it answers 0xFF and changes nothing. Pan Docs says nothing about a slave that has not set bit 7; it does say that a master with nothing on the line reads 0xFF, so that is the answer. `receive_link_answer` stores the byte only while waiting.
- `set_link_attached(false)` ends a wait: `waiting` false and `cycles_left` at least 1, so the transfer ends with 0xFF on the next tick.
- Save states: nothing new is serialized (`LinkPort` is `serde(skip)`; `FORMAT_VERSION` stays 1 and the bytes of a state equal those of the previous serializer). `is_valid` requires SC bit 7 and bit 0 set whenever `cycles_left` is set. `Serial::restore` (used by the bus instead of plain assignment) keeps the attached flag, drops the rest of the link state and gives any started internal-clock transfer at least one cycle, so a state saved while a master waited, or one with the start bits set and no cycles left, ends with 0xFF and cannot hang.
- Tests: `crates/gb-core/tests/link.rs`, two unit tests in `serial.rs` (the saved byte layout; a started transfer with no cycles ends after a restore) and a state of the previous format in `tests/save_state.rs` ([[Test suites]]).
