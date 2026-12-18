const T_CYCLES_PER_M_CYCLE: u16 = 4;
const TAC_MASK: u8 = 0x07;
const TAC_UNUSED_BITS: u8 = 0xF8;
const TAC_ENABLE_BIT: u8 = 0x04;
const TAC_FREQ_MASK: u8 = 0x03;

const HIGH_COUNTER_BITS: u16 = 0xFE00;
const LOW_COUNTER_BITS: u16 = 0x01FF;
const BIT_9: u16 = 1 << 9;
const BIT_3: u16 = 1 << 3;
const BIT_5: u16 = 1 << 5;
const BIT_7: u16 = 1 << 7;
const BIT_12: u16 = 1 << 12;
const BIT_13: u16 = 1 << 13;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct TimerEvents {
    pub(crate) timer_interrupt: bool,
    pub(crate) div_apu: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Timer {
    counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    reload_pending: bool,
    reloaded_this_cycle: bool,
    div_apu_mask: u16,
}

impl Timer {
    pub(crate) fn new(counter: u16) -> Timer {
        Timer {
            counter,
            tima: 0,
            tma: 0,
            tac: 0,
            reload_pending: false,
            reloaded_this_cycle: false,
            div_apu_mask: BIT_12,
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self, double_speed: bool) -> bool {
        let expected_mask = if double_speed { BIT_13 } else { BIT_12 };
        self.tac <= TAC_MASK && self.div_apu_mask == expected_mask
    }

    pub(crate) fn set_double_speed(&mut self, double_speed: bool) {
        self.div_apu_mask = if double_speed { BIT_13 } else { BIT_12 };
    }

    pub(crate) fn tick(&mut self) -> TimerEvents {
        self.reloaded_this_cycle = core::mem::take(&mut self.reload_pending);
        let prev = self.timer_signal();
        let prev_div_apu = self.div_apu_signal();
        self.counter = self.counter.wrapping_add(T_CYCLES_PER_M_CYCLE);
        if self.reloaded_this_cycle {
            self.tima = self.tma;
        } else {
            self.increment_on_falling_edge(prev);
        }
        TimerEvents {
            timer_interrupt: self.reloaded_this_cycle,
            div_apu: prev_div_apu && !self.div_apu_signal(),
        }
    }

    pub(crate) fn read_div(&self) -> u8 {
        (self.counter >> 8) as u8
    }

    pub(crate) fn write_div(&mut self) -> bool {
        self.clear_counter_bits(u16::MAX)
    }

    pub(crate) fn clear_high_counter_bits(&mut self) -> bool {
        self.clear_counter_bits(HIGH_COUNTER_BITS)
    }

    pub(crate) fn clear_low_counter_bits(&mut self) {
        self.counter &= LOW_COUNTER_BITS;
        self.clear_counter_bits(LOW_COUNTER_BITS);
    }

    fn clear_counter_bits(&mut self, cleared: u16) -> bool {
        let prev = self.timer_signal();
        let prev_div_apu = self.div_apu_signal();
        self.counter &= !cleared;
        self.increment_on_falling_edge(prev);
        prev_div_apu && !self.div_apu_signal()
    }

    fn div_apu_signal(&self) -> bool {
        (self.counter & self.div_apu_mask) != 0
    }

    pub(crate) fn read_tima(&self) -> u8 {
        self.tima
    }

    pub(crate) fn write_tima(&mut self, value: u8) {
        if !self.reloaded_this_cycle {
            self.tima = value;
            self.reload_pending = false;
        }
    }

    pub(crate) fn read_tma(&self) -> u8 {
        self.tma
    }

    pub(crate) fn write_tma(&mut self, value: u8) {
        self.tma = value;
        if self.reloaded_this_cycle {
            self.tima = value;
        }
    }

    pub(crate) fn read_tac(&self) -> u8 {
        self.tac | TAC_UNUSED_BITS
    }

    pub(crate) fn write_tac(&mut self, value: u8) {
        let prev = self.timer_signal();
        self.tac = value & TAC_MASK;
        self.increment_on_falling_edge(prev);
    }

    fn timer_signal(&self) -> bool {
        if (self.tac & TAC_ENABLE_BIT) == 0 {
            return false;
        }
        let bit_mask = match self.tac & TAC_FREQ_MASK {
            0 => BIT_9,
            1 => BIT_3,
            2 => BIT_5,
            _ => BIT_7,
        };
        (self.counter & bit_mask) != 0
    }

    fn increment_on_falling_edge(&mut self, prev_signal: bool) {
        if prev_signal && !self.timer_signal() {
            self.increment_tima();
        }
    }

    fn increment_tima(&mut self) {
        let (next, overflow) = self.tima.overflowing_add(1);
        if overflow {
            self.tima = 0;
            self.reload_pending = true;
        } else {
            self.tima = next;
        }
    }
}
