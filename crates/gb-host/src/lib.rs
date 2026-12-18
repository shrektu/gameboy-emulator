pub mod age;
pub mod autosave;
pub mod backup;
pub mod clock;
pub mod frame;
pub mod save;
pub mod slot;
#[cfg(any(test, feature = "test-rom"))]
pub mod test_rom;

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gb_core::{GameBoy, RTC_REGISTER_COUNT, RtcState};

    use crate::autosave::{AutoSave, RTC_SAVE_INTERVAL, SAVE_INTERVAL};
    use crate::clock::PauseState;
    use crate::test_rom::{RAM_LEN, RAM_SIZE_8K, TYPE_MBC3_TIMER_RAM_BATTERY, build_rom};

    const SAMPLE_RATE: u32 = 48_000;
    const BEFORE_SAVE_INTERVAL: Duration = Duration::from_secs(1);
    const PAUSE_ADVANCE: Duration = Duration::from_secs(5);
    const INITIAL_RTC: RtcState = RtcState {
        seconds: 10,
        minutes: 20,
        hours: 4,
        days: 12,
        halted: false,
        day_carry: false,
        latched: [0; RTC_REGISTER_COUNT],
        sub_second: 0,
    };

    #[test]
    fn autosave_and_pause_clock_behaviour() {
        let mut gb = GameBoy::new(
            build_rom(TYPE_MBC3_TIMER_RAM_BATTERY, RAM_SIZE_8K),
            vec![0u8; RAM_LEN],
            SAMPLE_RATE,
        )
        .expect("create mbc3 gameboy");
        gb.set_rtc(INITIAL_RTC);

        let mut ram = vec![0u8; RAM_LEN];
        let mut autosave = AutoSave::new(&ram, Duration::ZERO);

        ram[0] = 0x42;
        assert!(!autosave.due(BEFORE_SAVE_INTERVAL, &ram, gb.rtc()));
        assert!(autosave.due(SAVE_INTERVAL, &ram, gb.rtc()));
        autosave.saved(SAVE_INTERVAL, &ram, true);

        let before_rtc = SAVE_INTERVAL + SAVE_INTERVAL;
        assert!(!autosave.due(before_rtc, &ram, gb.rtc()));
        let at_rtc = SAVE_INTERVAL + RTC_SAVE_INTERVAL;
        assert!(autosave.due(at_rtc, &ram, gb.rtc()));

        let mut pause = PauseState::new();
        pause.set_paused(true, Duration::ZERO, &mut gb);
        pause.set_paused(false, PAUSE_ADVANCE, &mut gb);
        let rtc_after_pause = gb.rtc().expect("rtc present");
        assert_eq!(
            rtc_after_pause.seconds,
            INITIAL_RTC.seconds + PAUSE_ADVANCE.as_secs() as u8
        );

        let mut halted = rtc_after_pause;
        halted.halted = true;
        gb.set_rtc(halted);
        pause.set_paused(true, PAUSE_ADVANCE, &mut gb);
        pause.set_paused(false, PAUSE_ADVANCE + PAUSE_ADVANCE, &mut gb);
        assert_eq!(
            gb.rtc().expect("rtc present").seconds,
            rtc_after_pause.seconds
        );
    }
}
