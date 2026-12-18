const ZOMBIE_STEP_ZERO_PERIOD: u8 = 1;
const ZOMBIE_STEP_DECREASE: u8 = 2;
const ZOMBIE_INVERT_BASE: u8 = 16;
const VOLUME_MASK: u8 = 0x0F;
const MAX_VOLUME: u8 = 15;
const DAC_ENABLE_MASK: u8 = 0xF8;
const INITIAL_VOLUME_SHIFT: u8 = 4;
const ADD_BIT: u8 = 0x08;
const PERIOD_MASK: u8 = 0x07;
#[cfg(feature = "save-state")]
const MAX_TIMER: u8 = PERIOD_MASK + 1;
const ENVELOPE_FRAME_SEQ_STEP: u8 = 7;

#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Envelope {
    register: u8,
    volume: u8,
    timer: u8,
    running: bool,
}

impl Envelope {
    pub(crate) fn new() -> Self {
        Self::from_register(0)
    }

    pub(crate) fn from_register(register: u8) -> Self {
        Self {
            register,
            volume: 0,
            timer: 0,
            running: false,
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self) -> bool {
        self.volume <= MAX_VOLUME && self.timer <= MAX_TIMER
    }

    pub(crate) fn read(&self) -> u8 {
        self.register
    }

    pub(crate) fn volume(&self) -> u8 {
        self.volume
    }

    pub(crate) fn dac_enabled(&self) -> bool {
        (self.register & DAC_ENABLE_MASK) != 0
    }

    pub(crate) fn write(&mut self, value: u8, channel_enabled: bool) {
        if channel_enabled {
            self.volume = self.zombie_volume(value);
        }
        self.register = value;
    }

    pub(crate) fn trigger(&mut self, frame_seq_step: u8) {
        self.volume = self.register >> INITIAL_VOLUME_SHIFT;
        self.running = true;
        self.timer = if frame_seq_step == ENVELOPE_FRAME_SEQ_STEP {
            self.period() + 1
        } else {
            self.period()
        };
    }

    pub(crate) fn clock(&mut self) {
        let period = self.period();
        if !self.running || period == 0 {
            return;
        }
        if self.timer > 0 {
            self.timer -= 1;
        }
        if self.timer == 0 {
            self.timer = period;
            self.step_volume();
        }
    }

    fn step_volume(&mut self) {
        let add = self.adds();
        if add && self.volume < MAX_VOLUME {
            self.volume += 1;
            if self.volume == MAX_VOLUME {
                self.running = false;
            }
        } else if !add && self.volume > 0 {
            self.volume -= 1;
            if self.volume == 0 {
                self.running = false;
            }
        } else {
            self.running = false;
        }
    }

    fn zombie_volume(&self, new_register: u8) -> u8 {
        let mut volume = self.volume;
        if self.period() == 0 && self.running {
            volume = volume.wrapping_add(ZOMBIE_STEP_ZERO_PERIOD);
        } else if !self.adds() {
            volume = volume.wrapping_add(ZOMBIE_STEP_DECREASE);
        }
        if self.adds() != ((new_register & ADD_BIT) != 0) {
            volume = ZOMBIE_INVERT_BASE.wrapping_sub(volume);
        }
        volume & VOLUME_MASK
    }

    fn period(&self) -> u8 {
        self.register & PERIOD_MASK
    }

    fn adds(&self) -> bool {
        (self.register & ADD_BIT) != 0
    }
}
