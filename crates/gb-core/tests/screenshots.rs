mod common;

const MAX_EMULATED_SECONDS: u64 = 20;
const MAX_T_CYCLES: u64 = MAX_EMULATED_SECONDS * common::T_CYCLES_PER_SECOND;
const SKIP_FRAMES_COUNT: usize = 60;

fn assert_screenshot(rom_relative: &str, ref_relative: &str) {
    let mut gb = common::game_boy(common::load_rom(rom_relative));
    let reference = common::load_reference_png(ref_relative);
    let mut sink = common::FrameSink::new();
    let mut elapsed: u64 = 0;

    while elapsed < MAX_T_CYCLES {
        elapsed += u64::from(gb.run_frame(&mut sink, &mut gb_core::audio::NullAudio));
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
        "{rom_relative} did not match {ref_relative} within {MAX_EMULATED_SECONDS}s ({diffs} differing pixels)"
    );
}

#[test]
fn dmg_acid2() {
    assert_screenshot("dmg-acid2/dmg-acid2.gb", "dmg-acid2/dmg-acid2-dmg.png");
}

#[test]
fn blargg_halt_bug() {
    assert_screenshot("blargg/halt_bug.gb", "blargg/halt_bug-dmg-cgb.png");
}

#[test]
fn blargg_mem_timing_2() {
    assert_screenshot(
        "blargg/mem_timing-2/mem_timing.gb",
        "blargg/mem_timing-2/mem_timing-dmg-cgb.png",
    );
}

#[test]
fn mbc3_tester() {
    assert_screenshot(
        "mbc3-tester/mbc3-tester.gb",
        "mbc3-tester/mbc3-tester-dmg.png",
    );
}

#[test]
fn skip_frame_keeps_state() {
    let mut gb = common::game_boy(common::load_rom("dmg-acid2/dmg-acid2.gb"));
    let reference = common::load_reference_png("dmg-acid2/dmg-acid2-dmg.png");
    let mut sink = common::FrameSink::new();

    for _ in 0..SKIP_FRAMES_COUNT {
        gb.skip_frame(&mut gb_core::audio::NullAudio);
    }
    gb.run_frame(&mut sink, &mut gb_core::audio::NullAudio);
    assert_eq!(sink.pixels, reference);
}
