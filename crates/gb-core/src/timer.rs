const DMG_COUNTER: u16 = 0xABCC;
const TAC_MASK: u8 = 0x07;
const TAC_UNUSED_BITS: u8 = 0xF8;
const TAC_ENABLE_BIT: u8 = 0x04;
const TAC_FREQ_MASK: u8 = 0x03;

const BIT_9: u16 = 1 << 9;
const BIT_3: u16 = 1 << 3;
const BIT_5: u16 = 1 << 5;
const BIT_7: u16 = 1 << 7;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Timer {
    counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    overflow_pending: bool,
}

impl Timer {
    pub(crate) fn new_dmg() -> Timer {
        Timer {
            counter: DMG_COUNTER,
            tima: 0,
            tma: 0,
            tac: 0,
            overflow_pending: false,
        }
    }

    pub(crate) fn tick(&mut self, t_cycles: u8) -> bool {
        let mut overflow = core::mem::take(&mut self.overflow_pending);
        for _ in 0..t_cycles {
            let prev = self.timer_signal();
            self.counter = self.counter.wrapping_add(1);
            overflow |= self.falling_edge_overflows(prev);
        }
        overflow
    }

    pub(crate) fn read_div(&self) -> u8 {
        (self.counter >> 8) as u8
    }

    pub(crate) fn write_div(&mut self) {
        let prev = self.timer_signal();
        self.counter = 0;
        self.overflow_pending |= self.falling_edge_overflows(prev);
    }

    pub(crate) fn read_tima(&self) -> u8 {
        self.tima
    }

    pub(crate) fn write_tima(&mut self, value: u8) {
        self.tima = value;
    }

    pub(crate) fn read_tma(&self) -> u8 {
        self.tma
    }

    pub(crate) fn write_tma(&mut self, value: u8) {
        self.tma = value;
    }

    pub(crate) fn read_tac(&self) -> u8 {
        self.tac | TAC_UNUSED_BITS
    }

    pub(crate) fn write_tac(&mut self, value: u8) {
        let prev = self.timer_signal();
        self.tac = value & TAC_MASK;
        self.overflow_pending |= self.falling_edge_overflows(prev);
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

    fn falling_edge_overflows(&mut self, prev: bool) -> bool {
        prev && !self.timer_signal() && self.increment_tima()
    }

    fn increment_tima(&mut self) -> bool {
        let (next, overflow) = self.tima.overflowing_add(1);
        if overflow {
            self.tima = self.tma;
            true
        } else {
            self.tima = next;
            false
        }
    }
}
