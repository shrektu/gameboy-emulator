use std::time::Duration;

use gb_core::RtcState;

pub const SAVE_INTERVAL: Duration = Duration::from_secs(2);
pub const RTC_SAVE_INTERVAL: Duration = Duration::from_secs(60);

pub struct AutoSave {
    last_saved: Vec<u8>,
    last_check: Duration,
    last_rtc_save: Duration,
    pending_retry: bool,
}

impl AutoSave {
    pub fn new(ram: &[u8], now: Duration) -> Self {
        Self {
            last_saved: ram.to_vec(),
            last_check: now,
            last_rtc_save: now,
            pending_retry: false,
        }
    }

    pub fn due(&mut self, now: Duration, ram: &[u8], rtc: Option<RtcState>) -> bool {
        if now.saturating_sub(self.last_check) < SAVE_INTERVAL {
            return false;
        }
        self.last_check = now;
        let rtc_due = now.saturating_sub(self.last_rtc_save) >= RTC_SAVE_INTERVAL;
        self.dirty(ram, rtc, rtc_due)
    }

    pub fn dirty(&self, ram: &[u8], rtc: Option<RtcState>, force_rtc: bool) -> bool {
        if self.pending_retry {
            return true;
        }
        let ram_dirty = ram != self.last_saved.as_slice();
        let rtc_due = force_rtc && rtc.is_some();
        ram_dirty || rtc_due
    }

    pub fn saved(&mut self, now: Duration, ram: &[u8], rtc_present: bool) {
        self.pending_retry = false;
        self.last_saved.clear();
        self.last_saved.extend_from_slice(ram);
        if rtc_present {
            self.last_rtc_save = now;
        }
    }

    pub fn invalidate(&mut self) {
        self.pending_retry = true;
        self.last_saved.clear();
        self.last_rtc_save = Duration::ZERO;
    }
}
