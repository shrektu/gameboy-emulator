use super::envelope::Envelope;
use super::length::{ControlWrite, LengthCounter};
use super::{is_length_enabled, is_trigger};

const MAX_LENGTH: u16 = 64;
const LENGTH_MASK: u8 = 0x3F;
const CLOCK_SHIFT_SHIFT: u8 = 4;
const MAX_ACTIVE_CLOCK_SHIFT: u8 = 13;
const WIDTH_MODE_BIT: u8 = 0x08;
const DIVISOR_CODE_MASK: u8 = 0x07;
const LFSR_INIT: u16 = 0x7FFF;
const LFSR_OUTPUT_BIT: u16 = 0x0001;
const LFSR_FEEDBACK_SHIFT: u16 = 14;
const LFSR_SHORT_SHIFT: u16 = 6;
const LFSR_SHORT_BIT: u16 = 1 << LFSR_SHORT_SHIFT;

const DIVISORS: [u32; 8] = [8, 16, 32, 48, 64, 80, 96, 112];

#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct NoiseChannel {
    pub(crate) enabled: bool,
    length: LengthCounter,
    envelope: Envelope,
    timer: u32,
    lfsr: u16,
    nr41: u8,
    nr43: u8,
    nr44: u8,
}

impl NoiseChannel {
    const DMG_NR41: u8 = 0xFF;
    const DMG_NR44: u8 = 0xBF;

    pub(crate) fn new() -> Self {
        Self {
            enabled: false,
            length: LengthCounter::new(MAX_LENGTH),
            envelope: Envelope::new(),
            timer: 0,
            lfsr: LFSR_INIT,
            nr41: 0,
            nr43: 0,
            nr44: 0,
        }
    }

    pub(crate) fn new_dmg() -> Self {
        Self {
            length: LengthCounter::new_dmg(MAX_LENGTH),
            nr41: Self::DMG_NR41,
            nr44: Self::DMG_NR44,
            ..Self::new()
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self) -> bool {
        self.length.is_valid(MAX_LENGTH) && self.envelope.is_valid()
    }

    pub(crate) fn power_off(&mut self, clear_length: bool) {
        self.length.power_off(clear_length);
        *self = Self {
            length: self.length,
            ..Self::new()
        };
    }

    pub(crate) fn tick_t_cycle(&mut self) {
        if self.clock_shift() > MAX_ACTIVE_CLOCK_SHIFT {
            return;
        }
        if self.timer > 0 {
            self.timer -= 1;
        }
        if self.timer == 0 {
            self.timer = self.period();
            self.step_lfsr();
        }
    }

    fn step_lfsr(&mut self) {
        let feedback = (self.lfsr ^ (self.lfsr >> 1)) & LFSR_OUTPUT_BIT;
        self.lfsr = (self.lfsr >> 1) | (feedback << LFSR_FEEDBACK_SHIFT);
        if self.width_mode() {
            self.lfsr = (self.lfsr & !LFSR_SHORT_BIT) | (feedback << LFSR_SHORT_SHIFT);
        }
    }

    pub(crate) fn output(&self) -> Option<u8> {
        if !self.envelope.dac_enabled() {
            return None;
        }
        if !self.enabled {
            return Some(0);
        }
        Some(if (self.lfsr & LFSR_OUTPUT_BIT) == 0 {
            self.envelope.volume()
        } else {
            0
        })
    }

    pub(crate) fn clock_length(&mut self) {
        if self.length.clock() {
            self.enabled = false;
        }
    }

    pub(crate) fn clock_envelope(&mut self) {
        self.envelope.clock();
    }

    pub(crate) fn read_nr41(&self) -> u8 {
        self.nr41
    }

    pub(crate) fn write_nr41(&mut self, value: u8, powered: bool) {
        if powered {
            self.nr41 = value;
        }
        self.length.load(value & LENGTH_MASK);
    }

    pub(crate) fn read_nr42(&self) -> u8 {
        self.envelope.read()
    }

    pub(crate) fn write_nr42(&mut self, value: u8) {
        self.envelope.write(value, self.enabled);
        if !self.envelope.dac_enabled() {
            self.enabled = false;
        }
    }

    pub(crate) fn read_nr43(&self) -> u8 {
        self.nr43
    }

    pub(crate) fn write_nr43(&mut self, value: u8) {
        self.nr43 = value;
    }

    pub(crate) fn read_nr44(&self) -> u8 {
        self.nr44
    }

    pub(crate) fn write_nr44(&mut self, value: u8, frame_seq_step: u8) {
        self.nr44 = value;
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
        self.timer = self.period();
        self.lfsr = LFSR_INIT;
        self.envelope.trigger(frame_seq_step);
    }

    fn period(&self) -> u32 {
        DIVISORS[usize::from(self.nr43 & DIVISOR_CODE_MASK)] << self.clock_shift()
    }

    fn clock_shift(&self) -> u8 {
        self.nr43 >> CLOCK_SHIFT_SHIFT
    }

    fn width_mode(&self) -> bool {
        (self.nr43 & WIDTH_MODE_BIT) != 0
    }
}
