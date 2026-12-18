---
tags: [code, cpu]
updated: 2026-12-17
---

# cpu module

Part of [[Home]]; see [[gb-core overview]]. Files under `crates/gb-core/src/cpu/`: `mod.rs` (199 lines),
`registers.rs` (67), `alu.rs` (244), `cb.rs` (29), `instructions.rs` (298), `tests.rs` (214, test only).
Hardware background: [[SM83 CPU]].

## Responsibility

An SM83 interpreter generic over a `Bus` trait. It knows nothing about the rest of the machine.

## The Bus trait (`cpu/mod.rs`)

```rust
pub(crate) trait Bus {
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
    fn idle(&mut self);
    fn switch_speed(&mut self) -> bool { false }
    fn pending_interrupts(&self) -> u8;
    fn acknowledge_interrupt(&mut self, mask: u8);
}
```

Each `read`, `write` and `idle` is one M-cycle; the implementer advances the clock. `SystemBus` implements it
([[bus module]]); the vector test implements it with a recording bus.

## Types

- `Cpu { registers: Registers, ime: bool, state: CpuState, ime_delay: u8, halt_bug: bool }` with
  `Cpu::new(&ModelSpec)` (post-boot AF, BC, DE and HL from the model data, PC 0x0100, SP 0xFFFE, IME off; [[model module]]).
- `CpuState { Running, Halted, Locked }`.
- `Registers { a, f: Flags, b, c, d, e, h, l, sp, pc }` with pair accessors `af`, `bc`, `de`, `hl` and setters
  (`registers.rs`). `Flags` is a `bitflags` type: `ZERO` 0x80, `SUBTRACT` 0x40, `HALF_CARRY` 0x20, `CARRY` 0x10.

## Step logic (`Cpu::step`)

1. `Locked`: one idle cycle, return.
2. The opcode read comes next in every non-locked state, including `Halted` (changed in M3, see
   [[ADR-0008 HALT exit without an extra fetch cycle]]).
3. Fetch the opcode with `bus.read(pc)` (this is the cycle whose tick the interrupt sampling follows, changed in
   M2). If the state is `Halted`: when `pending_interrupts() == 0` the step ends there (the read is the halted
   M-cycle, PC is not incremented); otherwise the state becomes `Running` and the step continues with no extra
   fetch cycle. If IME is set and `pending_interrupts() != 0` after the read, call `dispatch_interrupt` and return; the
   fetched opcode is discarded and PC is unchanged.
4. Otherwise, if `halt_bug` is set PC is not incremented this time and the flag clears; else PC increments.
5. `instructions::execute(self, bus, opcode)`.
6. If `ime_delay > 0`, decrement it; when it reaches 0, set IME.

`dispatch_interrupt` (5 M-cycles counting the fetch read): clears IME; idle; idle; the return address is PC, or
PC minus 1 when `halt_bug` is armed (the bug is cleared); the high byte is written; `pending_interrupts()` is
sampled; the low byte is written; when the sample is empty PC becomes `CANCELLED_DISPATCH_VECTOR` (0x0000) and
nothing is acknowledged, otherwise the lowest bit is acknowledged and PC = 0x0040 + 8 * bit. The pushes are
written inline (not through `push_u16`) because the sample sits between them. Rules: [[SM83 CPU]],
[[Interrupts]].

Helpers: `fetch_u8`, `fetch_u16` (little endian), `push_u16` (high byte first), `pop_u16`, `read_r8` and
`write_r8` with register index 0 to 7 meaning B, C, D, E, H, L, (HL), A. Free functions `low_field(opcode)`
(bits 0-2) and `middle_field(opcode)` (bits 3-5) with `FIELD_MASK` and `MIDDLE_FIELD_SHIFT` are shared by
`instructions.rs` and `cb.rs`.

## Snapshot (M9)

`Cpu::snapshot()` returns a `CpuSnapshot` (af, bc, de, hl, sp, pc, `ime` and a `CpuMode` mapped from the private
`CpuState`: Running, Halted, Locked) for `GameBoy::cpu_state` ([[machine module]]). A halted CPU still takes a step
(one read cycle), which is why `run_until` calls its stop callback on those steps too.

## instructions.rs

`execute` is one `match` over all 256 opcodes, grouped by shape (loads, 16-bit ops, `INC`/`DEC`, jumps, calls,
stack ops, the `0x40-0x7F` load block, the `0x80-0xBF` ALU block, immediate ALU ops, `RST`, I/O page
`LDH`/`LD (C)`, `ADD SP,e8`, `LD HL,SP+e8`). Helpers (simplification pass):

- `jump(addr)` (idle then set PC), `jump_relative(offset)`, `call(addr)` (idle, push PC, set PC; used by
  `CALL`, `CALL cc` and `RST`), `ret()` (pop then `jump`; used by `RET`, `RET cc`, `RETI`).
- `read_rr(cpu, idx, fourth)` and `write_rr(cpu, idx, fourth, value)` with `enum FourthPair { Sp, Af }`: the
  pair index 0 to 2 is BC, DE, HL and index 3 is SP or AF depending on the opcode family.
- `post_increment_hl` and `post_decrement_hl` for `LD (HL+),A`, `LD (HL-),A` and the loads from them.
- `apply_alu(op)` (add, adc, sub, sbc, and, xor, or, cp), `check_condition(opcode)` (NZ, Z, NC, C),
  `pair_field(opcode)` (bits 4-5).

Special cases:

- `0x76` HALT: sets `halt_bug` when IME is off and an interrupt is pending, else enters `Halted`.
- `0x10` STOP: reads and discards one byte, then asks `bus.switch_speed()`. When the bus performs a CGB speed switch the CPU stays running (the bus stalls it); otherwise it enters `Halted`.
- `0xFB` EI sets `ime_delay = 2` only when IME is off and no delay is pending; `0xF3` DI clears IME and the
  delay; `0xD9` RETI does `ret` and sets IME at once.
- Eleven illegal opcodes set `Locked`.
- The `0xCB` prefix calls `cb::execute_cb`.

## alu.rs

Pure functions on `Registers`: `add_a`, `adc_a`, `sub_a`, `sbc_a`, `cp_a`, `and_a`, `xor_a`, `or_a`, `inc_u8`,
`dec_u8`, `daa`, `cpl`, `scf`, `ccf`, rotates and shifts (`rlc`, `rrc`, `rl`, `rr`, `sla`, `sra`, `swap`,
`srl`), `bit`, `add_hl`, `add_sp_e8`. Constants name the nibble masks and the DAA thresholds and adjusts.

## cb.rs

`execute_cb` decodes `reg = low_field`, `op = middle_field`, `group = opcode >> 6` (`GROUP_SHIFT`): group 0 rotates and
shifts (RLC, RRC, RL, RR, SLA, SRA, SWAP, SRL), group 1 `BIT`, group 2 `RES`, group 3 `SET`. `BIT` does not
write back.

## Tests

- `cpu/tests.rs`: `sm83_single_step_tests` loads every JSON file in `test-roms/sm83/v1` (500 files locally, one
  per opcode and CB opcode) except `10.json` and `76.json`, runs one `Cpu::step` against a `TestBus` with 64 KiB
  of flat memory, and compares registers, IME, RAM and the full cycle trace (read `r-m`, write `-wm`, else
  idle). The test asserts that exactly 498 files and 498,000 cases ran, so a missing or truncated vector set
  fails instead of passing silently. `TestBus::pending_interrupts` returns 0, so interrupt dispatch and HALT wake-up are not covered by the
  vectors. See [[Test suites]].
- Indirectly through [[machine module]] by the blargg ROMs.

## Known gaps

- STOP without an armed speed switch behaves as HALT and does not reset DIV; with one it switches speed on a CGB (M11, PR 1). STOP with a held selected button and a pending interrupt is not modelled. The
  SingleStepTests files for STOP and HALT are skipped.
- The SingleStepTests vector bus reports no pending interrupts, so dispatch is covered only by the mooneye
  interrupt ROMs (`ie_push`, `intr_timing`, `rapid_di_ei`, `ei_sequence` and others in `tests/mooneye.rs`) and
  blargg `cpu_instrs/02-interrupts`.
- The vector test prints at most 20 failure messages.

## M11, PR 1

The `Bus` trait gained `switch_speed`, with a default that returns false so the vector-test bus is unchanged. The `new_dmg` constants moved into `ModelSpec`; only SP and PC stay in `cpu/mod.rs`.
