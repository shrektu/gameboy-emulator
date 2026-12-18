const DMG_COUNTER: u16 = 1;
const LENGTH_SKIPPED_STEP_BIT: u8 = 0x01;

#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum ControlWrite {
    Trigger,
    Disable,
    None,
}

#[derive(Copy, Clone)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct LengthCounter {
    max: u16,
    counter: u16,
    enabled: bool,
}

impl LengthCounter {
    pub(crate) fn new(max: u16) -> Self {
        Self {
            max,
            counter: 0,
            enabled: false,
        }
    }

    pub(crate) fn new_dmg(max: u16) -> Self {
        Self {
            counter: DMG_COUNTER,
            ..Self::new(max)
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self, max: u16) -> bool {
        self.max == max && self.counter <= max
    }

    pub(crate) fn power_off(&mut self, clear: bool) {
        self.enabled = false;
        if clear {
            self.counter = 0;
        }
    }

    pub(crate) fn load(&mut self, length: u8) {
        self.counter = self.max - u16::from(length);
    }

    pub(crate) fn clock(&mut self) -> bool {
        self.enabled && self.decrement()
    }

    pub(crate) fn write_control(
        &mut self,
        length_enabled: bool,
        trigger: bool,
        frame_seq_step: u8,
    ) -> ControlWrite {
        let expired = self.write_enable(length_enabled, frame_seq_step);
        if trigger {
            ControlWrite::Trigger
        } else if expired {
            ControlWrite::Disable
        } else {
            ControlWrite::None
        }
    }

    pub(crate) fn write_enable(&mut self, enabled: bool, frame_seq_step: u8) -> bool {
        let extra_clock = !self.enabled && enabled && length_clock_skipped(frame_seq_step);
        self.enabled = enabled;
        extra_clock && self.decrement()
    }

    pub(crate) fn trigger(&mut self, frame_seq_step: u8) {
        if self.counter == 0 {
            self.counter = self.max;
            if self.enabled && length_clock_skipped(frame_seq_step) {
                self.counter -= 1;
            }
        }
    }

    fn decrement(&mut self) -> bool {
        if self.counter == 0 {
            return false;
        }
        self.counter -= 1;
        self.counter == 0
    }
}

fn length_clock_skipped(frame_seq_step: u8) -> bool {
    (frame_seq_step & LENGTH_SKIPPED_STEP_BIT) != 0
}
