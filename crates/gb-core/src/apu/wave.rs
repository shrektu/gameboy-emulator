use super::length::{ControlWrite, LengthCounter};
use super::{
    OPEN_BUS, TIMER_PERIOD_BASE, is_length_enabled, is_trigger, with_frequency_high,
    with_frequency_low,
};

const WAVE_RAM_SIZE: usize = 16;
const WAVE_SAMPLES: u8 = 32;
const MAX_LENGTH: u16 = 256;
#[cfg(feature = "save-state")]
const MAX_FREQUENCY: u16 = 2047;
const DAC_ENABLE_BIT: u8 = 0x80;
const VOLUME_SHIFT: u8 = 5;
const VOLUME_MASK: u8 = 0x03;
const TIMER_MULTIPLIER: u16 = 2;
const TRIGGER_DELAY_T_CYCLES: u16 = 6;
const ACCESS_WINDOW_T_CYCLES: u8 = 2;
const HIGH_NIBBLE_SHIFT: u8 = 4;
const LOW_NIBBLE_MASK: u8 = 0x0F;
const CORRUPTION_BLOCK_SIZE: usize = 4;

#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct WaveChannel {
    pub(crate) enabled: bool,
    length: LengthCounter,
    frequency: u16,
    timer: u16,
    sample_pos: u8,
    sample_buffer: u8,
    just_read_timer: u8,
    wave_ram: [u8; WAVE_RAM_SIZE],
    access_window: bool,
    nr30: u8,
    nr31: u8,
    nr32: u8,
    nr33: u8,
    nr34: u8,
}

impl WaveChannel {
    const DMG_NR30: u8 = 0x7F;
    const DMG_NR31: u8 = 0xFF;
    const DMG_NR32: u8 = 0x9F;
    const DMG_NR33: u8 = 0xFF;
    const DMG_NR34: u8 = 0xBF;
    const DMG_FREQUENCY: u16 = 0x7FF;

    pub(crate) fn new() -> Self {
        Self {
            enabled: false,
            length: LengthCounter::new(MAX_LENGTH),
            frequency: 0,
            timer: 0,
            sample_pos: 0,
            sample_buffer: 0,
            just_read_timer: 0,
            wave_ram: [0; WAVE_RAM_SIZE],
            access_window: true,
            nr30: 0,
            nr31: 0,
            nr32: 0,
            nr33: 0,
            nr34: 0,
        }
    }

    pub(crate) fn new_dmg(access_window: bool) -> Self {
        Self {
            access_window,
            length: LengthCounter::new_dmg(MAX_LENGTH),
            frequency: Self::DMG_FREQUENCY,
            nr30: Self::DMG_NR30,
            nr31: Self::DMG_NR31,
            nr32: Self::DMG_NR32,
            nr33: Self::DMG_NR33,
            nr34: Self::DMG_NR34,
            ..Self::new()
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self, live: &WaveChannel) -> bool {
        self.access_window == live.access_window
            && self.sample_pos < WAVE_SAMPLES
            && self.frequency <= MAX_FREQUENCY
            && self.sample_buffer <= LOW_NIBBLE_MASK
            && self.just_read_timer <= ACCESS_WINDOW_T_CYCLES
            && self.length.is_valid(MAX_LENGTH)
    }

    pub(crate) fn power_off(&mut self, clear_length: bool) {
        self.length.power_off(clear_length);
        *self = Self {
            length: self.length,
            wave_ram: self.wave_ram,
            access_window: self.access_window,
            ..Self::new()
        };
    }

    pub(crate) fn tick_t_cycle(&mut self) {
        if self.just_read_timer > 0 {
            self.just_read_timer -= 1;
        }
        if !self.enabled {
            return;
        }
        if self.timer > 0 {
            self.timer -= 1;
        }
        if self.timer == 0 {
            self.timer = self.timer_period();
            self.sample_pos = (self.sample_pos + 1) % WAVE_SAMPLES;
            self.sample_buffer = self.current_sample();
            self.just_read_timer = ACCESS_WINDOW_T_CYCLES;
        }
    }

    fn current_sample(&self) -> u8 {
        let byte = self.wave_ram[self.sample_byte_index()];
        if (self.sample_pos & 1) == 0 {
            byte >> HIGH_NIBBLE_SHIFT
        } else {
            byte & LOW_NIBBLE_MASK
        }
    }

    pub(crate) fn output(&self) -> Option<u8> {
        if !self.dac_enabled() {
            return None;
        }
        if !self.enabled {
            return Some(0);
        }
        Some(match self.volume_code() {
            0 => 0,
            1 => self.sample_buffer,
            2 => self.sample_buffer >> 1,
            _ => self.sample_buffer >> 2,
        })
    }

    pub(crate) fn clock_length(&mut self) {
        if self.length.clock() {
            self.enabled = false;
        }
    }

    pub(crate) fn read_wave_ram(&self, index: usize) -> u8 {
        match self.cpu_wave_ram_index(index) {
            Some(index) => self.wave_ram[index],
            None => OPEN_BUS,
        }
    }

    pub(crate) fn write_wave_ram(&mut self, index: usize, value: u8) {
        if let Some(index) = self.cpu_wave_ram_index(index) {
            self.wave_ram[index] = value;
        }
    }

    fn cpu_wave_ram_index(&self, index: usize) -> Option<usize> {
        if !self.enabled {
            Some(index)
        } else if !self.access_window || self.just_read_timer > 0 {
            Some(self.sample_byte_index())
        } else {
            None
        }
    }

    pub(crate) fn read_nr30(&self) -> u8 {
        self.nr30
    }

    pub(crate) fn write_nr30(&mut self, value: u8) {
        self.nr30 = value;
        if !self.dac_enabled() {
            self.enabled = false;
        }
    }

    pub(crate) fn read_nr31(&self) -> u8 {
        self.nr31
    }

    pub(crate) fn write_nr31(&mut self, value: u8, powered: bool) {
        if powered {
            self.nr31 = value;
        }
        self.length.load(value);
    }

    pub(crate) fn read_nr32(&self) -> u8 {
        self.nr32
    }

    pub(crate) fn write_nr32(&mut self, value: u8) {
        self.nr32 = value;
    }

    pub(crate) fn read_nr33(&self) -> u8 {
        self.nr33
    }

    pub(crate) fn write_nr33(&mut self, value: u8) {
        self.nr33 = value;
        self.frequency = with_frequency_low(self.frequency, value);
    }

    pub(crate) fn read_nr34(&self) -> u8 {
        self.nr34
    }

    pub(crate) fn write_nr34(&mut self, value: u8, frame_seq_step: u8) {
        self.nr34 = value;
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
        if self.access_window && self.enabled && self.timer <= u16::from(ACCESS_WINDOW_T_CYCLES) {
            self.corrupt_wave_ram();
        }
        self.enabled = self.dac_enabled();
        self.length.trigger(frame_seq_step);
        self.sample_pos = 0;
        self.timer = self.timer_period() + TRIGGER_DELAY_T_CYCLES;
    }

    fn corrupt_wave_ram(&mut self) {
        let next_pos = (self.sample_pos + 1) % WAVE_SAMPLES;
        let byte_pos = usize::from(next_pos >> 1);
        if byte_pos < CORRUPTION_BLOCK_SIZE {
            self.wave_ram[0] = self.wave_ram[byte_pos];
        } else {
            let base = byte_pos & !(CORRUPTION_BLOCK_SIZE - 1);
            self.wave_ram
                .copy_within(base..base + CORRUPTION_BLOCK_SIZE, 0);
        }
    }

    fn timer_period(&self) -> u16 {
        (TIMER_PERIOD_BASE - self.frequency) * TIMER_MULTIPLIER
    }

    fn sample_byte_index(&self) -> usize {
        usize::from(self.sample_pos >> 1)
    }

    fn dac_enabled(&self) -> bool {
        (self.nr30 & DAC_ENABLE_BIT) != 0
    }

    fn volume_code(&self) -> u8 {
        (self.nr32 >> VOLUME_SHIFT) & VOLUME_MASK
    }
}
