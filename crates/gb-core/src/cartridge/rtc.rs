use super::OPEN_BUS;

pub const RTC_REGISTER_COUNT: usize = 5;

const T_CYCLES_PER_RTC_TICK: u32 = 128;
const RTC_TICKS_PER_SECOND: u16 = 32_768;

const REG_SECONDS: u8 = 0x08;
const REG_MINUTES: u8 = 0x09;
const REG_HOURS: u8 = 0x0A;
const REG_DAY_LOW: u8 = 0x0B;
const REG_DAY_HIGH: u8 = 0x0C;

const LATCH_ARM: u8 = 0x00;
const LATCH_COMMIT: u8 = 0x01;

const SECONDS_MASK: u8 = 0x3F;
const MINUTES_MASK: u8 = 0x3F;
const HOURS_MASK: u8 = 0x1F;
const DAY_LOW_MASK: u8 = 0xFF;
const DAY_HIGH_MASK: u8 = 0xC1;
const DAY_HIGH_BIT: u8 = 0x01;
const DAY_HIGH_HALT_BIT: u8 = 0x40;
const DAY_HIGH_CARRY_BIT: u8 = 0x80;
const REGISTER_MASKS: [u8; RTC_REGISTER_COUNT] = [
    SECONDS_MASK,
    MINUTES_MASK,
    HOURS_MASK,
    DAY_LOW_MASK,
    DAY_HIGH_MASK,
];

const SECONDS_PER_MINUTE: u8 = 60;
const MINUTES_PER_HOUR: u8 = 60;
const HOURS_PER_DAY: u8 = 24;
const DAYS_MODULO: u64 = 512;

const SECONDS_WRAP: u8 = 64;
const MINUTES_WRAP: u8 = 64;
const HOURS_WRAP: u8 = 32;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub struct RtcState {
    pub seconds: u8,
    pub minutes: u8,
    pub hours: u8,
    pub days: u16,
    pub halted: bool,
    pub day_carry: bool,
    pub latched: [u8; RTC_REGISTER_COUNT],
    pub sub_second: u16,
}

impl RtcState {
    pub fn registers(&self) -> [u8; RTC_REGISTER_COUNT] {
        let [day_low, day_high] = self.days.to_le_bytes();
        let halt = if self.halted { DAY_HIGH_HALT_BIT } else { 0 };
        let carry = if self.day_carry {
            DAY_HIGH_CARRY_BIT
        } else {
            0
        };
        [
            self.seconds & SECONDS_MASK,
            self.minutes & MINUTES_MASK,
            self.hours & HOURS_MASK,
            day_low,
            (day_high & DAY_HIGH_BIT) | halt | carry,
        ]
    }

    pub fn from_registers(
        current: [u8; RTC_REGISTER_COUNT],
        latched: [u8; RTC_REGISTER_COUNT],
    ) -> RtcState {
        let [seconds, minutes, hours, day_low, day_high] = masked(current);
        RtcState {
            seconds,
            minutes,
            hours,
            days: days_from(day_low, day_high),
            halted: (day_high & DAY_HIGH_HALT_BIT) != 0,
            day_carry: (day_high & DAY_HIGH_CARRY_BIT) != 0,
            latched: masked(latched),
            sub_second: 0,
        }
    }

    fn sanitized(self) -> RtcState {
        let [day_low, day_high] = self.days.to_le_bytes();
        RtcState {
            seconds: self.seconds & SECONDS_MASK,
            minutes: self.minutes & MINUTES_MASK,
            hours: self.hours & HOURS_MASK,
            days: days_from(day_low, day_high),
            latched: masked(self.latched),
            sub_second: self.sub_second % RTC_TICKS_PER_SECOND,
            ..self
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Rtc {
    clock: RtcState,
    t_cycle_remainder: u32,
    latch_armed: bool,
}

impl Rtc {
    pub(crate) fn new() -> Rtc {
        Rtc {
            clock: RtcState::default(),
            t_cycle_remainder: 0,
            latch_armed: false,
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self) -> bool {
        self.clock.sanitized() == self.clock && self.t_cycle_remainder < T_CYCLES_PER_RTC_TICK
    }

    pub(crate) fn tick(&mut self, t_cycles: u32) {
        if self.clock.halted {
            return;
        }
        self.t_cycle_remainder = self.t_cycle_remainder.wrapping_add(t_cycles);
        while self.t_cycle_remainder >= T_CYCLES_PER_RTC_TICK {
            self.t_cycle_remainder -= T_CYCLES_PER_RTC_TICK;
            self.clock.sub_second = self.clock.sub_second.wrapping_add(1);
            if self.clock.sub_second >= RTC_TICKS_PER_SECOND {
                self.clock.sub_second -= RTC_TICKS_PER_SECOND;
                self.advance_one_second();
            }
        }
    }

    pub(crate) fn write_latch(&mut self, value: u8) {
        if value == LATCH_COMMIT && self.latch_armed {
            self.clock.latched = self.clock.registers();
        }
        self.latch_armed = value == LATCH_ARM;
    }

    pub(crate) fn read_register(&self, reg: u8) -> u8 {
        register_index(reg)
            .and_then(|index| self.clock.latched.get(index))
            .copied()
            .unwrap_or(OPEN_BUS)
    }

    pub(crate) fn write_register(&mut self, reg: u8, value: u8) {
        let clock = &mut self.clock;
        let [day_low, day_high] = clock.days.to_le_bytes();
        match reg {
            REG_SECONDS => {
                clock.seconds = value & SECONDS_MASK;
                clock.sub_second = 0;
                self.t_cycle_remainder = 0;
            }
            REG_MINUTES => clock.minutes = value & MINUTES_MASK,
            REG_HOURS => clock.hours = value & HOURS_MASK,
            REG_DAY_LOW => clock.days = days_from(value, day_high),
            REG_DAY_HIGH => {
                clock.days = days_from(day_low, value);
                clock.halted = (value & DAY_HIGH_HALT_BIT) != 0;
                clock.day_carry = (value & DAY_HIGH_CARRY_BIT) != 0;
            }
            _ => {}
        }
    }

    pub(crate) fn state(&self) -> RtcState {
        self.clock
    }

    pub(crate) fn set_state(&mut self, state: RtcState) {
        self.clock = state.sanitized();
        self.t_cycle_remainder = 0;
    }

    pub(crate) fn advance_seconds(&mut self, seconds: u64) {
        if self.clock.halted {
            return;
        }
        let clock = &mut self.clock;
        let Some(minutes) = add_with_carry(
            &mut clock.seconds,
            seconds,
            SECONDS_PER_MINUTE,
            SECONDS_WRAP,
        ) else {
            return;
        };
        let Some(hours) =
            add_with_carry(&mut clock.minutes, minutes, MINUTES_PER_HOUR, MINUTES_WRAP)
        else {
            return;
        };
        let Some(days) = add_with_carry(&mut clock.hours, hours, HOURS_PER_DAY, HOURS_WRAP) else {
            return;
        };
        self.add_days(days);
    }

    fn advance_one_second(&mut self) {
        let clock = &mut self.clock;
        let next_day = increment(&mut clock.seconds, SECONDS_MASK, SECONDS_PER_MINUTE)
            && increment(&mut clock.minutes, MINUTES_MASK, MINUTES_PER_HOUR)
            && increment(&mut clock.hours, HOURS_MASK, HOURS_PER_DAY);
        if next_day {
            self.add_days(1);
        }
    }

    fn add_days(&mut self, days: u64) {
        let current = u64::from(self.clock.days);
        if days >= DAYS_MODULO - current {
            self.clock.day_carry = true;
        }
        self.clock.days = ((current + days % DAYS_MODULO) % DAYS_MODULO) as u16;
    }
}

pub(crate) fn selects_rtc_register(select: u8) -> bool {
    register_index(select).is_some()
}

fn register_index(reg: u8) -> Option<usize> {
    (REG_SECONDS..=REG_DAY_HIGH)
        .contains(&reg)
        .then(|| usize::from(reg - REG_SECONDS))
}

fn masked(registers: [u8; RTC_REGISTER_COUNT]) -> [u8; RTC_REGISTER_COUNT] {
    let mut result = registers;
    for (value, mask) in result.iter_mut().zip(REGISTER_MASKS) {
        *value &= mask;
    }
    result
}

fn days_from(day_low: u8, day_high: u8) -> u16 {
    u16::from_le_bytes([day_low, day_high & DAY_HIGH_BIT])
}

fn increment(value: &mut u8, mask: u8, period: u8) -> bool {
    *value = value.wrapping_add(1) & mask;
    let rolled_over = *value == period;
    if rolled_over {
        *value = 0;
    }
    rolled_over
}

fn add_with_carry(value: &mut u8, amount: u64, period: u8, wrap: u8) -> Option<u64> {
    let period = u64::from(period);
    let mut amount = amount;
    if u64::from(*value) >= period {
        let to_wrap = u64::from(wrap - *value);
        if amount < to_wrap {
            *value += amount as u8;
            return None;
        }
        amount -= to_wrap;
        *value = 0;
    }
    let sum = u64::from(*value) + amount % period;
    *value = (sum % period) as u8;
    Some(amount / period + sum / period)
}
