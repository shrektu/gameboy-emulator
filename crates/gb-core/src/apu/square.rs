use super::envelope::Envelope;
use super::length::{ControlWrite, LengthCounter};
use super::{
    FREQ_HIGH_MASK, FREQ_HIGH_SHIFT, TIMER_PERIOD_BASE, is_length_enabled, is_trigger,
    with_frequency_high, with_frequency_low,
};

const MAX_LENGTH: u16 = 64;
const LENGTH_MASK: u8 = 0x3F;
const DUTY_SHIFT: u8 = 6;
const DUTY_MASK: u8 = 0x03;
const SWEEP_PERIOD_SHIFT: u8 = 4;
const SWEEP_PERIOD_MASK: u8 = 0x07;
const SWEEP_NEGATE_BIT: u8 = 0x08;
const SWEEP_SHIFT_MASK: u8 = 0x07;
const SWEEP_DEFAULT_PERIOD: u8 = 8;
const MAX_FREQUENCY: u16 = 2047;
const TIMER_MULTIPLIER: u16 = 4;
const FREQ_TIMER_LOW_BITS: u16 = 0b11;
const DUTY_STEPS: u8 = 8;

const DUTY_TABLE: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct SquareChannel {
    pub(crate) enabled: bool,
    duty_pos: u8,
    length: LengthCounter,
    frequency: u16,
    timer: u16,
    envelope: Envelope,
    has_sweep: bool,
    sweep_timer: u8,
    sweep_enabled: bool,
    sweep_shadow: u16,
    sweep_negate_used: bool,
    nrx0: u8,
    nrx1: u8,
    nrx3: u8,
    nrx4: u8,
}

impl SquareChannel {
    const DMG_CH1_NRX0: u8 = 0x80;
    const DMG_CH1_NRX1: u8 = 0xBF;
    const DMG_CH1_NRX2: u8 = 0xF3;
    const DMG_CH1_FREQUENCY: u16 = 0x7C1;
    const DMG_CH2_NRX1: u8 = 0x3F;
    const DMG_NRX3: u8 = 0xFF;
    const DMG_NRX4: u8 = 0xBF;
    const DMG_CH2_FREQUENCY: u16 = 0x7FF;

    pub(crate) fn new(has_sweep: bool) -> Self {
        Self {
            enabled: false,
            duty_pos: 0,
            length: LengthCounter::new(MAX_LENGTH),
            frequency: 0,
            timer: 0,
            envelope: Envelope::new(),
            has_sweep,
            sweep_timer: 0,
            sweep_enabled: false,
            sweep_shadow: 0,
            sweep_negate_used: false,
            nrx0: 0,
            nrx1: 0,
            nrx3: 0,
            nrx4: 0,
        }
    }

    pub(crate) fn new_dmg_ch1() -> Self {
        Self {
            enabled: true,
            length: LengthCounter::new_dmg(MAX_LENGTH),
            frequency: Self::DMG_CH1_FREQUENCY,
            envelope: Envelope::from_register(Self::DMG_CH1_NRX2),
            nrx0: Self::DMG_CH1_NRX0,
            nrx1: Self::DMG_CH1_NRX1,
            nrx3: Self::DMG_NRX3,
            nrx4: Self::DMG_NRX4,
            ..Self::new(true)
        }
    }

    pub(crate) fn new_dmg_ch2() -> Self {
        Self {
            length: LengthCounter::new_dmg(MAX_LENGTH),
            frequency: Self::DMG_CH2_FREQUENCY,
            nrx1: Self::DMG_CH2_NRX1,
            nrx3: Self::DMG_NRX3,
            nrx4: Self::DMG_NRX4,
            ..Self::new(false)
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self, has_sweep: bool) -> bool {
        self.has_sweep == has_sweep
            && self.duty_pos < DUTY_STEPS
            && self.frequency <= MAX_FREQUENCY
            && self.sweep_timer <= SWEEP_DEFAULT_PERIOD
            && self.length.is_valid(MAX_LENGTH)
            && self.envelope.is_valid()
    }

    pub(crate) fn power_off(&mut self, clear_length: bool) {
        self.length.power_off(clear_length);
        *self = Self {
            length: self.length,
            ..Self::new(self.has_sweep)
        };
    }

    pub(crate) fn tick_t_cycle(&mut self) {
        if !self.enabled {
            return;
        }
        if self.timer > 0 {
            self.timer -= 1;
        }
        if self.timer == 0 {
            self.timer = self.timer_period();
            self.duty_pos = (self.duty_pos + 1) % DUTY_STEPS;
        }
    }

    pub(crate) fn output(&self) -> Option<u8> {
        if !self.envelope.dac_enabled() {
            return None;
        }
        if !self.enabled {
            return Some(0);
        }
        let bit = DUTY_TABLE[usize::from(self.duty())][usize::from(self.duty_pos)];
        Some(if bit != 0 { self.envelope.volume() } else { 0 })
    }

    pub(crate) fn clock_length(&mut self) {
        if self.length.clock() {
            self.enabled = false;
        }
    }

    pub(crate) fn clock_envelope(&mut self) {
        self.envelope.clock();
    }

    pub(crate) fn clock_sweep(&mut self) {
        if !self.has_sweep {
            return;
        }
        if self.sweep_timer > 0 {
            self.sweep_timer -= 1;
        }
        if self.sweep_timer == 0 {
            self.sweep_timer = self.sweep_reload();
            if self.sweep_enabled && self.sweep_period() != 0 {
                self.apply_sweep();
            }
        }
    }

    fn apply_sweep(&mut self) {
        let new_freq = self.calc_sweep_freq();
        if new_freq <= MAX_FREQUENCY && self.sweep_shift() != 0 {
            self.sweep_shadow = new_freq;
            self.frequency = new_freq;
            self.nrx3 = new_freq as u8;
            self.nrx4 = (self.nrx4 & !FREQ_HIGH_MASK)
                | ((new_freq >> FREQ_HIGH_SHIFT) as u8 & FREQ_HIGH_MASK);
            self.calc_sweep_freq();
        }
    }

    fn calc_sweep_freq(&mut self) -> u16 {
        let delta = self.sweep_shadow >> self.sweep_shift();
        let new_freq = if self.sweep_negate() {
            self.sweep_negate_used = true;
            self.sweep_shadow.wrapping_sub(delta)
        } else {
            self.sweep_shadow.wrapping_add(delta)
        };
        if new_freq > MAX_FREQUENCY {
            self.enabled = false;
        }
        new_freq
    }

    pub(crate) fn read_nrx0(&self) -> u8 {
        self.nrx0
    }

    pub(crate) fn write_nrx0(&mut self, value: u8) {
        self.nrx0 = value;
        if self.sweep_negate_used && !self.sweep_negate() {
            self.enabled = false;
        }
    }

    pub(crate) fn read_nrx1(&self) -> u8 {
        self.nrx1
    }

    pub(crate) fn write_nrx1(&mut self, value: u8, powered: bool) {
        if powered {
            self.nrx1 = value;
        }
        self.length.load(value & LENGTH_MASK);
    }

    pub(crate) fn read_nrx2(&self) -> u8 {
        self.envelope.read()
    }

    pub(crate) fn write_nrx2(&mut self, value: u8) {
        self.envelope.write(value, self.enabled);
        if !self.envelope.dac_enabled() {
            self.enabled = false;
        }
    }

    pub(crate) fn read_nrx3(&self) -> u8 {
        self.nrx3
    }

    pub(crate) fn write_nrx3(&mut self, value: u8) {
        self.nrx3 = value;
        self.frequency = with_frequency_low(self.frequency, value);
    }

    pub(crate) fn read_nrx4(&self) -> u8 {
        self.nrx4
    }

    pub(crate) fn write_nrx4(&mut self, value: u8, frame_seq_step: u8) {
        self.nrx4 = value;
        self.frequency = with_frequency_high(self.frequency, value);
        match self
            .length
            .write_control(is_length_enabled(value), is_trigger(value), frame_seq_step)
        {
            ControlWrite::Trigger => self.trigger(frame_seq_step),
            ControlWrite::Disable => self.enabled = false,
            ControlWrite::None => {}
        }
    }

    fn trigger(&mut self, frame_seq_step: u8) {
        self.enabled = self.envelope.dac_enabled();
        self.length.trigger(frame_seq_step);
        self.timer =
            (self.timer_period() & !FREQ_TIMER_LOW_BITS) | (self.timer & FREQ_TIMER_LOW_BITS);
        self.envelope.trigger(frame_seq_step);
        if self.has_sweep {
            self.trigger_sweep();
        }
    }

    fn trigger_sweep(&mut self) {
        self.sweep_shadow = self.frequency;
        self.sweep_timer = self.sweep_reload();
        self.sweep_enabled = self.sweep_period() != 0 || self.sweep_shift() != 0;
        self.sweep_negate_used = false;
        if self.sweep_shift() != 0 {
            self.calc_sweep_freq();
        }
    }

    fn timer_period(&self) -> u16 {
        (TIMER_PERIOD_BASE - self.frequency) * TIMER_MULTIPLIER
    }

    fn duty(&self) -> u8 {
        (self.nrx1 >> DUTY_SHIFT) & DUTY_MASK
    }

    fn sweep_period(&self) -> u8 {
        (self.nrx0 >> SWEEP_PERIOD_SHIFT) & SWEEP_PERIOD_MASK
    }

    fn sweep_negate(&self) -> bool {
        (self.nrx0 & SWEEP_NEGATE_BIT) != 0
    }

    fn sweep_shift(&self) -> u8 {
        self.nrx0 & SWEEP_SHIFT_MASK
    }

    fn sweep_reload(&self) -> u8 {
        match self.sweep_period() {
            0 => SWEEP_DEFAULT_PERIOD,
            period => period,
        }
    }
}
