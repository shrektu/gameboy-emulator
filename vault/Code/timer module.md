---
tags: [code, timer]
updated: 2026-12-14
---

# timer module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/timer.rs` (105 lines). Hardware:
[[Timer]].

## Responsibility

Hold DIV (as the upper byte of a 16-bit counter), TIMA, TMA and TAC and report TIMA overflows.

## Type

```rust
pub(crate) struct Timer { counter: u16, tima: u8, tma: u8, tac: u8, overflow_pending: bool }
```

Methods: `new_dmg()` (counter 0xABCC), `tick(t_cycles: u8) -> bool`, `read_div`, `write_div`, `read_tima`,
`write_tima`, `read_tma`, `write_tma`, `read_tac` (OR 0xF8), `write_tac` (mask 0x07), private `timer_signal`,
`falling_edge_overflows(prev)` and `increment_tima`.

## Behaviour

- `tick` first takes (clears and returns) `overflow_pending`, then loops once per T-cycle: sample the signal,
  increment the counter, and OR in `falling_edge_overflows(prev)`. It returns true if the pending flag was set
  or any increment overflowed.
- `timer_signal` is false when TAC bit 2 is clear; otherwise the counter bit chosen by TAC bits 1-0 (9, 3, 5, 7).
- `falling_edge_overflows(prev)` is true when the signal fell since `prev` and the resulting TIMA increment
  overflowed. It is the single helper shared by `tick`, `write_div` and `write_tac` (simplification pass).
- `write_div` zeroes the counter; `write_tac` stores the new TAC; both OR the helper's result into
  `overflow_pending`, so the TIMER interrupt reaches the bus on the next `tick`.
- `increment_tima` on overflow loads TMA into TIMA at once and returns true.

## Tests

None of its own; used by every blargg run through the bus.

## Known gaps

- No TIMA reload delay (M2); the interrupt after a DIV or TAC write is deferred by one tick as a simple
  approximation.
- `tick` is one loop iteration per T-cycle (4 per M-cycle); a closed-form version would be faster. Open
  question: whether it matters on the RP2350 (decided by M4).
- No module-level test yet; the deferred-interrupt path has no coverage.
