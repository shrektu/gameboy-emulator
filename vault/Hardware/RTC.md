---
tags: [hardware, rtc, mbc3]
updated: 2026-12-17
---

# RTC

Part of [[Home]]. Reference for the MBC3 real-time clock as implemented in M7. Code: [[cartridge module]]
(`cartridge/rtc.rs`: `Rtc`, public `RtcState`, `RTC_REGISTER_COUNT`). Mapper: [[MBC3]]. Sources: Pan Docs and the
gbdev wiki; tests `rtc3test` ([[Test suites]]). Decision: [[ADR-0011 RTC on emulated time and BGB footer saves]].

## Time base

The clock crystal runs at 32,768 Hz; one clock step is 128 T-cycles (`T_CYCLES_PER_RTC_TICK`, derived:
4,194,304 / 32,768). The cartridge is ticked once per M-cycle by the bus (4 T-cycles) and `Rtc::tick` accumulates
the T-cycles into steps; 32,768 steps make one second (`sub_second` counts the steps). The core counts only
emulated time and reads no clock.

## Registers (selected through 0x4000-0x5FFF)

| Select | Register | Width and mask |
| --- | --- | --- |
| 0x08 | seconds | 0x3F (6 bits), counts 0-59 |
| 0x09 | minutes | 0x3F, counts 0-59 |
| 0x0A | hours | 0x1F (5 bits), counts 0-23 |
| 0x0B | day counter low | 8 bits |
| 0x0C | day counter high | bit 0 = day bit 8, bit 6 = halt, bit 7 = day carry (mask 0xC1) |

Values written to a register are masked to its width and are not clamped to the counting range: seconds can hold
60 to 63 until the next rollover, and counting rolls over at the register width as described below. A read returns
the latched value; a write changes the live clock.

## Latch

Writing 0x00 then 0x01 to 0x6000-0x7FFF copies the live registers into the latched set that reads return. Any
write other than 0x01 after a 0x00 does not latch; every write re-arms only when its value is 0x00.

## Halt and day counter

Bit 6 of the high day register halts the clock: `tick` and `advance_seconds` do nothing while halted. The day
counter has 9 bits (0-511). When it passes 511 it wraps to 0 and sets the carry bit (bit 7), which stays set until
the program clears it.

## Writing the clock

- Writing the seconds register resets the sub-second counter and the pending T-cycle remainder, so the next
  second starts a full second later (`rtc3test` sub-second-writes).
- Writing the high day register sets day bit 8, halt and carry from the value.

## Rollover

The seconds, minutes and hours counters count normally to 59, 59 and 23. If a program has written a value above
the normal range (for example seconds = 61), the counter continues to the register's width limit and wraps there:
seconds and minutes at 64, hours at 32 (`SECONDS_WRAP`, `MINUTES_WRAP`, `HOURS_WRAP`). Each rollover carries into
the next unit; hours rolling over carries into the day counter. This is what the `rtc3test` range tests check.

## Host interface

`RtcState { seconds, minutes, hours, days, halted, day_carry, latched, sub_second }` is public. `GameBoy::rtc()`
returns it, `set_rtc` replaces it (masked and sanitised; the T-cycle remainder is cleared) and `advance_rtc(seconds)`
adds elapsed real time while the emulator was not running: it does nothing while the clock is halted and applies
the whole amount through the same rollover rules in one step ([[machine module]]). `RtcState::registers()` and
`from_registers` convert to and from the five register bytes ([[gb-host overview]] stores them in the save file).

## Not modelled

- The relationship between the clock crystal and the console clock beyond the exact 128 T-cycle step.
- Open question: behaviour on a battery-less cartridge (types 0x0F and 0x10 are battery types, so none is accepted
  without a battery).
