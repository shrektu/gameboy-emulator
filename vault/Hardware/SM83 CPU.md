---
tags: [hardware, cpu, sm83]
updated: 2026-12-14
---

# SM83 CPU

Part of [[Home]]. Reference for the Game Boy CPU as this project models it. Implementation:
[[cpu module]] (`crates/gb-core/src/cpu/`). Verified against the SingleStepTests `sm83` vectors and blargg
`cpu_instrs` ([[Test results]]).

## Registers

| Register | Width | Post-boot value (DMG) |
| --- | --- | --- |
| A | 8 | 0x01 |
| F (flags) | 8, only the upper four bits exist | 0xB0 (Z, H, C set) when the header checksum byte 0x014D is non-zero, 0x80 (Z only) when it is 0x00; see below |
| B, C | 8 | 0x00, 0x13 |
| D, E | 8 | 0x00, 0xD8 |
| H, L | 8 | 0x01, 0x4D |
| SP | 16 | 0xFFFE |
| PC | 16 | 0x0100 |

`Cpu::new_dmg()` always starts with F = 0xB0. `GameBoy::new` then sets F to 0x80 when the cartridge's header
checksum byte (0x014D) is 0x00, so the CPU stays unaware of cartridges ([[machine module]]).

Pairs AF, BC, DE, HL are big-endian combinations (`af()`, `bc()` ...). Writing AF drops the low nibble of F
(`Flags::from_bits_truncate`), as POP AF must.

## Flags

| Flag | Bit | Mask |
| --- | --- | --- |
| Z (zero) | 7 | 0x80 |
| N (subtract) | 6 | 0x40 |
| H (half carry) | 5 | 0x20 |
| C (carry) | 4 | 0x10 |

## Timing rules (as implemented)

The CPU never counts cycles itself. Every `Bus::read`, `Bus::write` or `Bus::idle` is one M-cycle (4 T-cycles).
An instruction's length is the number of those calls, and the SingleStepTests compare every cycle.

- Opcode fetch is a read at PC.
- Immediate bytes are reads (`fetch_u8`, `fetch_u16` little endian).
- Taken relative jumps (`JR`) add one idle cycle after the offset fetch. `JR cc` not taken has no idle cycle.
- `JP a16` adds one idle cycle after the address fetch; `JP cc` adds it only when taken; `JP HL` has none.
- `CALL` fetches the address, idles once, then pushes PC (two writes); `CALL cc` idles only when taken.
- `RET` pops two bytes then idles once; `RET cc` idles once before the condition is tested and once more when
  taken; `RETI` behaves as `RET` and sets IME immediately.
- `RST` idles once and pushes PC; `PUSH` idles once before its two writes.
- 16-bit `INC` and `DEC` and `ADD HL,rr` and `LD SP,HL` each spend one idle cycle.
- `ADD SP,e8` spends two idle cycles after the offset fetch; `LD HL,SP+e8` one.
- `LD (a16),SP` writes the low byte then the high byte.
- `RST` and `CALL` share one helper (`call`); `JP`, `JR` and `RET` share `jump`, `jump_relative` and `ret`, so their
  idle-cycle rules are the same in every opcode that uses them.
- Operands that are `(HL)` read and write through the bus (register index 6).
- `CB` prefix: the prefix is the first fetch, the second opcode a second fetch, then a read of the operand
  and, except for `BIT`, a write of the result. `BIT n,(HL)` therefore costs one read and no write.

ALU flag rules (half carry on bit 3 for 8-bit, bit 11 for `ADD HL`, bit 3 and bit 7 of the low byte for
`ADD SP,e8`) are in `cpu/alu.rs`; `DAA`, `CPL`, `SCF`, `CCF` and rotate/shift rules are there too. The
accumulator rotates `RLCA`, `RRCA`, `RLA`, `RRA` clear Z, the `CB` versions set it.

## Interrupt dispatch

Checked at the start of a step: if IME is set and `pending_interrupts() != 0`, the step is an interrupt
dispatch instead of an instruction ([[Interrupts]]). Sequence in the code: IME cleared; two idle cycles; PC
pushed (two writes, high byte first); the pending set is read **again** after the push; the lowest set bit
(highest priority) is acknowledged; PC becomes `0x0040 + 8 * bit`; one more idle cycle. That is five
M-cycles.

- **Cancelled dispatch.** The push writes the high byte of PC first. When SP is 0x0000 that write lands on
  0xFFFF and overwrites IE. If nothing is pending after the push, no bit is acknowledged and PC becomes
  `CANCELLED_DISPATCH_VECTOR` (0x0000), as on hardware. This replaced the earlier shift-overflow panic
  (fixed in M1 review).
- **Dispatch with the HALT bug armed.** When `EI` is immediately followed by `HALT` with an interrupt pending,
  the HALT bug is armed (`halt_bug`) and IME turns on at the end of the HALT step, so the next step is a
  dispatch. Dispatch clears the bug and pushes PC minus 1, which is the address of the `HALT`, so `HALT` runs
  again after `RETI` (fixed in M1 review).

## EI, DI, RETI

- `EI` sets a two-step delay (`ime_delay = 2`) only when IME is off and no enable is already pending: at the
  end of each step the counter drops by one and IME turns on when it reaches zero. So IME becomes active after
  the instruction that follows `EI`.
- A second `EI` does not restart a pending enable, so `EI; EI` services an interrupt after the second `EI`
  (fixed in M1 review). `EI` with IME already on does nothing.
- `DI` clears IME and cancels a pending `EI` delay.
- `RETI` sets IME immediately, with no delay.

## HALT and the HALT bug

- `HALT` (0x76): if IME is off and an interrupt is already pending, the CPU does not halt and the **HALT
  bug** applies: the next opcode fetch does not increment PC (flag `halt_bug`), so that byte is read twice.
  Otherwise the CPU enters `Halted`.
- While `Halted`, each step is one idle cycle until `pending_interrupts() != 0`; then the CPU runs again, and
  if IME is set the interrupt is dispatched at once.
- The SingleStepTests vector for 0x76 is skipped because it models HALT with two extra internal cycles that do
  not match hardware (see [[Test suites]]). The HALT paths are therefore checked only indirectly by the blargg
  `cpu_instrs` ROMs; which ROM exercises the HALT bug is not recorded.

## STOP

`STOP` (0x10) consumes one extra byte and puts the CPU in the `Halted` state, i.e. it behaves like `HALT`
without the HALT bug. STOP does not reset DIV. Real STOP mode comes with the CGB speed switch (M11); a review
finding asking for it in M1 was rejected and is a known gap. The SingleStepTests vector for 0x10 is skipped
because it models STOP with two extra internal cycles that do not match hardware.

## Illegal opcodes

The eleven opcodes 0xD3, 0xDB, 0xDD, 0xE3, 0xE4, 0xEB, 0xEC, 0xED, 0xF4, 0xFC, 0xFD lock the CPU
(`CpuState::Locked`). A locked CPU idles forever: each step is one idle cycle, so time and peripherals keep
running. This matches the rule in `docs/ARCHITECTURE.md` that the core never panics on guest behaviour.

## Not modelled after M1

- STOP semantics beyond HALT: no DIV reset, no speed switch (M11).
- The IE-push cases are implemented (post-push pending set, jump to 0x0000 when empty) but no test checks
  them: the vectors report no pending interrupts and the blargg ROMs do not set SP to 0x0000 (assumed, not
  verified).
- Exact interrupt timing relative to the opcode fetch (the check happens at step start; M2).

## Open questions

- Whether `Cpu::step` should check for interrupts after the last cycle of an instruction instead of at the
  start of the next step; equivalent for sequential execution but relevant when a debugger single-steps.
