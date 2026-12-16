mod common;

use gb_core::audio::NullAudio;
use gb_core::{Buttons, GameBoy, RtcState};

const MENU_READY_FRAMES: usize = 30;
const BUTTON_HOLD_FRAMES: usize = 4;
const BUTTON_RELEASE_FRAMES: usize = 4;
const FRAMES_PER_SECOND: u64 = 60;
const ROM_SIZE: usize = 32 * 1024;
const CARTRIDGE_TYPE_ADDR: usize = 0x0147;
const TYPE_MBC3_TIMER_BATTERY: u8 = 0x0F;
const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3_600;
const SECONDS_PER_DAY: u64 = 86_400;
const START_SECONDS: u8 = 10;
const START_MINUTES: u8 = 20;
const START_HOURS: u8 = 5;
const START_DAYS: u16 = 100;
const DAYS_TO_OVERFLOW: u64 = 411;
const HALTED_ADVANCE_SECONDS: u64 = 123_456;

struct Rtc3Test {
    menu_downs: usize,
    wait_seconds: u64,
    reference: &'static str,
}

const BASIC_TESTS: Rtc3Test = Rtc3Test {
    menu_downs: 0,
    wait_seconds: 15,
    reference: "rtc3test/rtc3test-basic-tests-dmg.png",
};
const RANGE_TESTS: Rtc3Test = Rtc3Test {
    menu_downs: 1,
    wait_seconds: 10,
    reference: "rtc3test/rtc3test-range-tests-dmg.png",
};
const SUB_SECOND_WRITES_TESTS: Rtc3Test = Rtc3Test {
    menu_downs: 2,
    wait_seconds: 28,
    reference: "rtc3test/rtc3test-sub-second-writes-dmg.png",
};

fn press_button(gb: &mut GameBoy<Vec<u8>, Vec<u8>>, button: Buttons) {
    gb.set_buttons(button);
    for _ in 0..BUTTON_HOLD_FRAMES {
        gb.skip_frame(&mut NullAudio);
    }
    gb.set_buttons(Buttons::empty());
    for _ in 0..BUTTON_RELEASE_FRAMES {
        gb.skip_frame(&mut NullAudio);
    }
}

fn run_rtc3test(test: &Rtc3Test) {
    let mut gb = common::game_boy(common::load_rom("rtc3test/rtc3test.gb"));
    for _ in 0..MENU_READY_FRAMES {
        gb.skip_frame(&mut NullAudio);
    }
    for _ in 0..test.menu_downs {
        press_button(&mut gb, Buttons::DOWN);
    }
    press_button(&mut gb, Buttons::A);

    let reference = common::load_reference_png(test.reference);
    let mut sink = common::FrameSink::new();
    for _ in 0..test.wait_seconds * FRAMES_PER_SECOND {
        gb.run_frame(&mut sink, &mut NullAudio);
        if sink.pixels == reference {
            return;
        }
    }

    let diffs = sink
        .pixels
        .iter()
        .zip(reference.iter())
        .filter(|&(a, b)| a != b)
        .count();
    panic!(
        "rtc3test did not match {} within {}s ({diffs} differing pixels)",
        test.reference, test.wait_seconds
    );
}

#[test]
fn rtc3test_basic() {
    run_rtc3test(&BASIC_TESTS);
}

#[test]
fn rtc3test_range() {
    run_rtc3test(&RANGE_TESTS);
}

#[test]
fn rtc3test_sub_second_writes() {
    run_rtc3test(&SUB_SECOND_WRITES_TESTS);
}

fn mbc3_timer_rom() -> Vec<u8> {
    let mut rom = vec![0u8; ROM_SIZE];
    rom[CARTRIDGE_TYPE_ADDR] = TYPE_MBC3_TIMER_BATTERY;
    common::write_header_checksum(&mut rom);
    rom
}

#[test]
fn advance_rtc_public_api() {
    let mut gb = common::game_boy(mbc3_timer_rom());

    gb.set_rtc(RtcState {
        seconds: START_SECONDS,
        minutes: START_MINUTES,
        hours: START_HOURS,
        days: START_DAYS,
        ..RtcState::default()
    });
    gb.advance_rtc(SECONDS_PER_DAY + SECONDS_PER_HOUR + SECONDS_PER_MINUTE + 1);
    let after = gb.rtc().expect("RTC present");
    assert_eq!(after.seconds, START_SECONDS + 1);
    assert_eq!(after.minutes, START_MINUTES + 1);
    assert_eq!(after.hours, START_HOURS + 1);
    assert_eq!(after.days, START_DAYS + 1);
    assert!(!after.day_carry);

    gb.advance_rtc(DAYS_TO_OVERFLOW * SECONDS_PER_DAY);
    let carried = gb.rtc().expect("RTC present");
    assert_eq!(carried.days, 0);
    assert!(carried.day_carry);

    gb.set_rtc(RtcState {
        halted: true,
        ..carried
    });
    gb.advance_rtc(HALTED_ADVANCE_SECONDS);
    assert_eq!(
        gb.rtc(),
        Some(RtcState {
            halted: true,
            ..carried
        })
    );
}
