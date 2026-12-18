mod envelope;
mod length;
mod mixer;
mod noise;
mod square;
#[cfg(feature = "save-state")]
mod state;
mod wave;

use crate::model::SoundQuirks;
use mixer::Mixer;
use noise::NoiseChannel;
use square::SquareChannel;
use wave::WaveChannel;

const AUDIO_BUFFER_SIZE: usize = 512;

const LENGTH_ENABLE_BIT: u8 = 0x40;
const TRIGGER_BIT: u8 = 0x80;
const TIMER_PERIOD_BASE: u16 = 2048;
const FREQ_LOW_MASK: u16 = 0x00FF;
const FREQ_HIGH_MASK: u8 = 0x07;
const FREQ_HIGH_SHIFT: u16 = 8;

const NR10_ADDR: u16 = 0xFF10;
const NR11_ADDR: u16 = 0xFF11;
const NR12_ADDR: u16 = 0xFF12;
const NR13_ADDR: u16 = 0xFF13;
const NR14_ADDR: u16 = 0xFF14;
const NR21_ADDR: u16 = 0xFF16;
const NR22_ADDR: u16 = 0xFF17;
const NR23_ADDR: u16 = 0xFF18;
const NR24_ADDR: u16 = 0xFF19;
const NR30_ADDR: u16 = 0xFF1A;
const NR31_ADDR: u16 = 0xFF1B;
const NR32_ADDR: u16 = 0xFF1C;
const NR33_ADDR: u16 = 0xFF1D;
const NR34_ADDR: u16 = 0xFF1E;
const NR41_ADDR: u16 = 0xFF20;
const NR42_ADDR: u16 = 0xFF21;
const NR43_ADDR: u16 = 0xFF22;
const NR44_ADDR: u16 = 0xFF23;
const NR50_ADDR: u16 = 0xFF24;
const NR51_ADDR: u16 = 0xFF25;
const NR52_ADDR: u16 = 0xFF26;
const WAVE_RAM_START: u16 = 0xFF30;
const WAVE_RAM_END: u16 = 0xFF3F;

const NR10_MASK: u8 = 0x80;
const NR11_MASK: u8 = 0x3F;
const NR12_MASK: u8 = 0x00;
const NR13_MASK: u8 = 0xFF;
const NR14_MASK: u8 = 0xBF;
const NR21_MASK: u8 = 0x3F;
const NR22_MASK: u8 = 0x00;
const NR23_MASK: u8 = 0xFF;
const NR24_MASK: u8 = 0xBF;
const NR30_MASK: u8 = 0x7F;
const NR31_MASK: u8 = 0xFF;
const NR32_MASK: u8 = 0x9F;
const NR33_MASK: u8 = 0xFF;
const NR34_MASK: u8 = 0xBF;
const NR41_MASK: u8 = 0xFF;
const NR42_MASK: u8 = 0x00;
const NR43_MASK: u8 = 0x00;
const NR44_MASK: u8 = 0xBF;
const NR50_MASK: u8 = 0x00;
const NR51_MASK: u8 = 0x00;
const NR52_MASK: u8 = 0x70;
const PCM12_ADDR: u16 = 0xFF76;
const PCM34_ADDR: u16 = 0xFF77;
const OPEN_BUS: u8 = 0xFF;
const PCM_CHANNEL_SHIFT: u8 = 4;

const POWER_BIT: u8 = 0x80;
const CH1_BIT: u8 = 0x01;
const CH2_BIT: u8 = 0x02;
const CH3_BIT: u8 = 0x04;
const CH4_BIT: u8 = 0x08;
const FRAME_SEQ_STEPS: u8 = 8;

const DMG_NR50: u8 = 0x77;
const DMG_NR51: u8 = 0xF3;

#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Apu {
    ch1: SquareChannel,
    ch2: SquareChannel,
    ch3: WaveChannel,
    ch4: NoiseChannel,
    mixer: Mixer,
    nr50: u8,
    nr51: u8,
    quirks: SoundQuirks,
    powered: bool,
    frame_seq_step: u8,
    frame_sequencer_lag: bool,
    deferred_frame_step: bool,
    last_t_cycle: u64,
    #[cfg_attr(feature = "save-state", serde(skip, default = "state::empty_buffer"))]
    buffer: [[i16; 2]; AUDIO_BUFFER_SIZE],
    #[cfg_attr(feature = "save-state", serde(skip))]
    buffer_len: usize,
}

impl Apu {
    pub(crate) fn new(sample_rate: u32, quirks: SoundQuirks) -> Self {
        Self {
            ch1: SquareChannel::new_dmg_ch1(),
            ch2: SquareChannel::new_dmg_ch2(),
            ch3: WaveChannel::new_dmg(quirks.wave_access_window),
            ch4: NoiseChannel::new_dmg(),
            mixer: Mixer::new(sample_rate),
            nr50: DMG_NR50,
            nr51: DMG_NR51,
            quirks,
            powered: true,
            frame_seq_step: 0,
            frame_sequencer_lag: false,
            deferred_frame_step: false,
            last_t_cycle: 0,
            buffer: [[0; 2]; AUDIO_BUFFER_SIZE],
            buffer_len: 0,
        }
    }

    pub(crate) fn advance_to(&mut self, now: u64) {
        while self.last_t_cycle < now {
            let channels = if self.powered {
                self.ch1.tick_t_cycle();
                self.ch2.tick_t_cycle();
                self.ch3.tick_t_cycle();
                self.ch4.tick_t_cycle();
                [
                    self.ch1.output(),
                    self.ch2.output(),
                    self.ch3.output(),
                    self.ch4.output(),
                ]
            } else {
                [None, None, None, None]
            };
            if let Some(frame) = self.mixer.push_t_cycle(channels, self.nr50, self.nr51)
                && self.buffer_len < AUDIO_BUFFER_SIZE
            {
                self.buffer[self.buffer_len] = frame;
                self.buffer_len += 1;
            }
            self.last_t_cycle += 1;
        }
    }

    pub(crate) fn take_samples(&mut self) -> &[[i16; 2]] {
        let len = self.buffer_len;
        self.buffer_len = 0;
        &self.buffer[..len]
    }

    pub(crate) fn step_frame_sequencer(&mut self, now: u64) {
        self.advance_to(now);
        if !self.powered {
            return;
        }
        match self.frame_seq_step {
            0 | 4 => {
                self.clock_length();
            }
            2 | 6 => {
                self.clock_length();
                self.ch1.clock_sweep();
            }
            7 => {
                self.ch1.clock_envelope();
                self.ch2.clock_envelope();
                self.ch4.clock_envelope();
            }
            _ => {}
        }
        self.frame_seq_step = (self.frame_seq_step + 1) % FRAME_SEQ_STEPS;
    }

    fn clock_length(&mut self) {
        self.ch1.clock_length();
        self.ch2.clock_length();
        self.ch3.clock_length();
        self.ch4.clock_length();
    }

    pub(crate) fn read(&mut self, address: u16, now: u64) -> u8 {
        self.advance_to(now);
        self.peek(address)
    }

    pub(crate) fn peek(&self, address: u16) -> u8 {
        match address {
            NR10_ADDR => self.ch1.read_nrx0() | NR10_MASK,
            NR11_ADDR => self.ch1.read_nrx1() | NR11_MASK,
            NR12_ADDR => self.ch1.read_nrx2() | NR12_MASK,
            NR13_ADDR => self.ch1.read_nrx3() | NR13_MASK,
            NR14_ADDR => self.ch1.read_nrx4() | NR14_MASK,
            NR21_ADDR => self.ch2.read_nrx1() | NR21_MASK,
            NR22_ADDR => self.ch2.read_nrx2() | NR22_MASK,
            NR23_ADDR => self.ch2.read_nrx3() | NR23_MASK,
            NR24_ADDR => self.ch2.read_nrx4() | NR24_MASK,
            NR30_ADDR => self.ch3.read_nr30() | NR30_MASK,
            NR31_ADDR => self.ch3.read_nr31() | NR31_MASK,
            NR32_ADDR => self.ch3.read_nr32() | NR32_MASK,
            NR33_ADDR => self.ch3.read_nr33() | NR33_MASK,
            NR34_ADDR => self.ch3.read_nr34() | NR34_MASK,
            NR41_ADDR => self.ch4.read_nr41() | NR41_MASK,
            NR42_ADDR => self.ch4.read_nr42() | NR42_MASK,
            NR43_ADDR => self.ch4.read_nr43() | NR43_MASK,
            NR44_ADDR => self.ch4.read_nr44() | NR44_MASK,
            NR50_ADDR => self.nr50 | NR50_MASK,
            NR51_ADDR => self.nr51 | NR51_MASK,
            NR52_ADDR => self.read_nr52(),
            PCM12_ADDR => pcm_byte(self.ch1.output(), self.ch2.output()),
            PCM34_ADDR => pcm_byte(self.ch3.output(), self.ch4.output()),
            WAVE_RAM_START..=WAVE_RAM_END => self
                .ch3
                .read_wave_ram(usize::from(address - WAVE_RAM_START)),
            _ => OPEN_BUS,
        }
    }

    pub(crate) fn write(&mut self, address: u16, value: u8, now: u64) {
        self.advance_to(now);
        if address == NR52_ADDR {
            self.write_nr52(value);
            return;
        }
        if (WAVE_RAM_START..=WAVE_RAM_END).contains(&address) {
            self.ch3
                .write_wave_ram(usize::from(address - WAVE_RAM_START), value);
            return;
        }
        if !self.powered {
            if self.quirks.length_follows_power {
                return;
            }
            match address {
                NR11_ADDR => self.ch1.write_nrx1(value, false),
                NR21_ADDR => self.ch2.write_nrx1(value, false),
                NR31_ADDR => self.ch3.write_nr31(value, false),
                NR41_ADDR => self.ch4.write_nr41(value, false),
                _ => {}
            }
            return;
        }
        match address {
            NR10_ADDR => self.ch1.write_nrx0(value),
            NR11_ADDR => self.ch1.write_nrx1(value, true),
            NR12_ADDR => self.ch1.write_nrx2(value),
            NR13_ADDR => self.ch1.write_nrx3(value),
            NR14_ADDR => self.ch1.write_nrx4(value, self.frame_seq_step),
            NR21_ADDR => self.ch2.write_nrx1(value, true),
            NR22_ADDR => self.ch2.write_nrx2(value),
            NR23_ADDR => self.ch2.write_nrx3(value),
            NR24_ADDR => self.ch2.write_nrx4(value, self.frame_seq_step),
            NR30_ADDR => self.ch3.write_nr30(value),
            NR31_ADDR => self.ch3.write_nr31(value, true),
            NR32_ADDR => self.ch3.write_nr32(value),
            NR33_ADDR => self.ch3.write_nr33(value),
            NR34_ADDR => self.ch3.write_nr34(value, self.frame_seq_step),
            NR41_ADDR => self.ch4.write_nr41(value, true),
            NR42_ADDR => self.ch4.write_nr42(value),
            NR43_ADDR => self.ch4.write_nr43(value),
            NR44_ADDR => self.ch4.write_nr44(value, self.frame_seq_step),
            NR50_ADDR => self.nr50 = value,
            NR51_ADDR => self.nr51 = value,
            _ => {}
        }
    }

    fn read_nr52(&self) -> u8 {
        let mut val = NR52_MASK;
        if self.powered {
            val |= POWER_BIT;
        }
        if self.ch1.enabled {
            val |= CH1_BIT;
        }
        if self.ch2.enabled {
            val |= CH2_BIT;
        }
        if self.ch3.enabled {
            val |= CH3_BIT;
        }
        if self.ch4.enabled {
            val |= CH4_BIT;
        }
        val
    }

    fn write_nr52(&mut self, value: u8) {
        let new_power = (value & POWER_BIT) != 0;
        if self.powered && !new_power {
            self.powered = false;
            self.nr50 = 0;
            self.nr51 = 0;
            let clear = self.quirks.length_follows_power;
            self.ch1.power_off(clear);
            self.ch2.power_off(clear);
            self.ch3.power_off(clear);
            self.ch4.power_off(clear);
        } else if !self.powered && new_power {
            self.powered = true;
            self.frame_seq_step = 0;
            self.frame_sequencer_lag = false;
            self.deferred_frame_step = false;
        }
    }

    pub(crate) fn toggle_frame_sequencer_lag(&mut self) {
        self.frame_sequencer_lag = !self.frame_sequencer_lag;
    }

    pub(crate) fn clock_frame_sequencer(&mut self, now: u64, double_speed: bool) {
        if double_speed && self.frame_sequencer_lag {
            self.deferred_frame_step = true;
        } else {
            self.step_frame_sequencer(now);
        }
    }

    pub(crate) fn release_deferred_frame_step(&mut self, now: u64) {
        if core::mem::take(&mut self.deferred_frame_step) {
            self.step_frame_sequencer(now);
        }
    }
}

fn pcm_byte(low: Option<u8>, high: Option<u8>) -> u8 {
    low.unwrap_or(0) | (high.unwrap_or(0) << PCM_CHANNEL_SHIFT)
}

fn with_frequency_low(frequency: u16, value: u8) -> u16 {
    (frequency & !FREQ_LOW_MASK) | u16::from(value)
}

fn with_frequency_high(frequency: u16, value: u8) -> u16 {
    (frequency & FREQ_LOW_MASK) | (u16::from(value & FREQ_HIGH_MASK) << FREQ_HIGH_SHIFT)
}

fn is_trigger(value: u8) -> bool {
    (value & TRIGGER_BIT) != 0
}

fn is_length_enabled(value: u8) -> bool {
    (value & LENGTH_ENABLE_BIT) != 0
}
