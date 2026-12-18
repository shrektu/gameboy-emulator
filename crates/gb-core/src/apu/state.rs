use super::{AUDIO_BUFFER_SIZE, Apu, FRAME_SEQ_STEPS};

const MAX_LAG_T_CYCLES: u64 = 1 << 16;

pub(super) fn empty_buffer() -> [[i16; 2]; AUDIO_BUFFER_SIZE] {
    [[0; 2]; AUDIO_BUFFER_SIZE]
}

impl Apu {
    pub(crate) fn is_valid(&self, live: &Apu, now: u64) -> bool {
        self.quirks == live.quirks
            && self.frame_seq_step < FRAME_SEQ_STEPS
            && now
                .checked_sub(self.last_t_cycle)
                .is_some_and(|lag| lag <= MAX_LAG_T_CYCLES)
            && self.ch1.is_valid(true)
            && self.ch2.is_valid(false)
            && self.ch3.is_valid(&live.ch3)
            && self.ch4.is_valid()
            && self.mixer.is_valid()
    }

    pub(crate) fn restore(&mut self, mut loaded: Apu) {
        loaded.mixer.keep_output_rate_of(&self.mixer);
        *self = loaded;
    }
}
