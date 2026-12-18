use std::ops::{Deref, DerefMut};
use std::time::Duration;

use gb_core::GameBoy;

use crate::save::SavedRtc;

pub struct PauseState {
    paused_at: Option<Duration>,
    rtc_remainder: Duration,
}

impl PauseState {
    pub fn new() -> Self {
        Self {
            paused_at: None,
            rtc_remainder: Duration::ZERO,
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn set_paused<R, S>(&mut self, paused: bool, now: Duration, gb: &mut GameBoy<R, S>)
    where
        R: Deref<Target = [u8]>,
        S: DerefMut<Target = [u8]>,
    {
        if paused {
            self.paused_at.get_or_insert(now);
        } else {
            self.advance_rtc(now, gb);
        }
    }

    pub fn sync_rtc<R, S>(&mut self, now: Duration, gb: &mut GameBoy<R, S>)
    where
        R: Deref<Target = [u8]>,
        S: DerefMut<Target = [u8]>,
    {
        if self.is_paused() {
            self.advance_rtc(now, gb);
            self.paused_at = Some(now);
        }
    }

    pub fn restart(&mut self, now: Duration) {
        if self.is_paused() {
            self.paused_at = Some(now);
        }
        self.rtc_remainder = Duration::ZERO;
    }

    pub fn advance_rtc<R, S>(&mut self, now: Duration, gb: &mut GameBoy<R, S>)
    where
        R: Deref<Target = [u8]>,
        S: DerefMut<Target = [u8]>,
    {
        let Some(start) = self.paused_at.take() else {
            return;
        };
        if gb.rtc().is_none_or(|rtc| rtc.halted) {
            self.rtc_remainder = Duration::ZERO;
            return;
        }
        let total = self.rtc_remainder + now.saturating_sub(start);
        let whole_secs = total.as_secs();
        self.rtc_remainder = total - Duration::from_secs(whole_secs);
        if whole_secs > 0 {
            gb.advance_rtc(whole_secs);
        }
    }
}

impl Default for PauseState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn restore_rtc<R, S>(gb: &mut GameBoy<R, S>, saved: SavedRtc, now_unix: u64)
where
    R: Deref<Target = [u8]>,
    S: DerefMut<Target = [u8]>,
{
    gb.set_rtc(saved.state);
    let elapsed = now_unix.saturating_sub(saved.timestamp);
    gb.advance_rtc(elapsed);
}
