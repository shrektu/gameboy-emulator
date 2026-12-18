---
tags: [code, timer]
updated: 2026-12-17
---

# timer module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/timer.rs` (140 lines). Hardware:
[[Timer]].

## Responsibility

Hold DIV (as the upper byte of a 16-bit counter), TIMA, TMA and TAC and report the TIMER interrupt in the reload cycle after a TIMA overflow.

## Type

```rust
pub(crate) struct Timer {
    counter: u16, tima: u8, tma: u8, tac: u8,
    reload_pending: bool, reloaded_this_cycle: bool, div_apu_mask: u16,
}
```

Methods: `new(counter)` (initial counter from `ModelSpec`: 0xABCC for the Dmg model, 0x2674 for the Cgb model), `set_double_speed(bool)`, `tick() -> TimerEvents`, `read_div`, `write_div() -> bool`, `clear_high_counter_bits() -> bool` and `clear_low_counter_bits()` (the two steps of the speed-switch reset: bits 9 to 15, then bits 0 to 8, which first drops any carry the one M-cycle between them put into the upper bits; the first returns whether the frame sequencer bit fell, the second cannot make it fall; they share the private `clear_counter_bits(mask)`, which is also what `write_div` uses with every bit), `read_tima`,
`write_tima`, `read_tma`, `write_tma`, `read_tac` (OR 0xF8), `write_tac` (mask 0x07), private `timer_signal`,
`increment_on_falling_edge(prev_signal)` and `increment_tima`.

## Behaviour

- `tick` runs once per M-cycle. It moves `reload_pending` into `reloaded_this_cycle`, samples the signal, adds
  4 to the counter (`T_CYCLES_PER_M_CYCLE`), and then either loads TMA into TIMA (when this is the reload
  cycle) or takes a falling-edge increment. It returns `TimerEvents { timer_interrupt, div_apu }`: `timer_interrupt` is `reloaded_this_cycle`, which the
  bus turns into the TIMER interrupt request in that same cycle; `div_apu` is true when the counter bit chosen by `div_apu_mask` (bit 12, or bit 13 in CGB double speed) fell during the tick, which clocks the APU frame sequencer ([[APU]]).
- `timer_signal` is false when TAC bit 2 is clear; otherwise the counter bit chosen by TAC bits 1-0 (9, 3, 5, 7).
- `increment_on_falling_edge(prev)` increments TIMA when the signal fell since `prev`; it is shared by `tick`,
  `write_div` and `write_tac` (simplification pass).
- `increment_tima` on overflow sets TIMA to 0 and `reload_pending`; otherwise it increments.
- `write_tima` is ignored in the reload cycle and otherwise stores the value and clears `reload_pending`
  (cancelling a pending reload); `write_tma` stores the value and, in the reload cycle, also writes TIMA.
- `write_div` zeroes the counter and returns true when that produced a bit-12 falling edge (the bus then steps
  the frame sequencer); `write_tac` stores the new TAC; both then call the edge helper.

Rules and sources: [[Timer]].

## Tests

Covered by the 13 mooneye timer ROMs and by blargg through the bus ([[Test suites]]); no unit tests of its own.

## Known gaps

- No module-level test yet.
- The timer advances one M-cycle at a time, which the M2 reload rules need; the old per-T-cycle loop is gone.

## M11, PR 1

In CGB double speed the frame sequencer must stay at 512 Hz while DIV runs twice as fast, so `set_double_speed` moves the `div_apu` signal from counter bit 12 to bit 13. The bus calls it after a speed switch, which also writes DIV (counter 0). The counter adds 4 per M-cycle in both speeds because the timer runs on the CPU clock ([[bus module]]). The CGB initial counter is the DMG value; Pan Docs gives none (known gap).
