use std::fmt;
use std::ops::{Deref, DerefMut};

use gb_core::audio::NullAudio;
use gb_core::{GameBoy, MAX_STATE_BYTES, StateError};

use crate::clock::restore_rtc;
use crate::frame::RgbaVideoSink;
use crate::save::SavedRtc;

pub const SLOT_COUNT: usize = 4;
const PREVIEW_FRAMES: usize = 2;
const FILE_MAGIC: [u8; MAGIC_LEN] = *b"GBSL";
const MAGIC_LEN: usize = 4;
const TIME_LEN: usize = size_of::<u64>();
pub const HEADER_LEN: usize = MAGIC_LEN + TIME_LEN;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Slot(u8);

impl Slot {
    pub const ALL: [Slot; SLOT_COUNT] = [Slot(1), Slot(2), Slot(3), Slot(4)];

    pub fn new(number: u8) -> Option<Slot> {
        Self::ALL.into_iter().find(|slot| slot.0 == number)
    }

    pub fn number(self) -> u8 {
        self.0
    }

    pub fn index(self) -> usize {
        usize::from(self.0).saturating_sub(1)
    }
}

impl Default for Slot {
    fn default() -> Self {
        Self::ALL[0]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SlotError {
    NotASlotFile,
    State(StateError),
}

impl fmt::Display for SlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlotError::NotASlotFile => write!(f, "not a save state slot file"),
            SlotError::State(err) => err.fmt(f),
        }
    }
}

impl From<StateError> for SlotError {
    fn from(err: StateError) -> Self {
        SlotError::State(err)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SlotFile<'a> {
    pub saved_at: u64,
    pub state: &'a [u8],
}

impl<'a> SlotFile<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, SlotError> {
        let saved_at = saved_at(bytes).ok_or(SlotError::NotASlotFile)?;
        let state = bytes.get(HEADER_LEN..).ok_or(SlotError::NotASlotFile)?;
        Ok(Self { saved_at, state })
    }
}

pub fn saved_at(bytes: &[u8]) -> Option<u64> {
    let (magic, rest) = bytes.split_first_chunk::<MAGIC_LEN>()?;
    let (time, _) = rest.split_first_chunk::<TIME_LEN>()?;
    (*magic == FILE_MAGIC).then(|| u64::from_le_bytes(*time))
}

pub fn capture<R, S>(gb: &GameBoy<R, S>, now_unix: u64) -> Result<Vec<u8>, SlotError>
where
    R: Deref<Target = [u8]>,
    S: DerefMut<Target = [u8]>,
{
    let mut state = vec![0; MAX_STATE_BYTES];
    let len = gb.save_state(&mut state)?;
    let mut file = Vec::with_capacity(HEADER_LEN + len);
    file.extend_from_slice(&FILE_MAGIC);
    file.extend_from_slice(&now_unix.to_le_bytes());
    file.extend_from_slice(&state[..len]);
    Ok(file)
}

pub fn check<R, S>(gb: &GameBoy<R, S>, file: &SlotFile<'_>) -> Result<(), SlotError>
where
    R: Deref<Target = [u8]>,
    S: DerefMut<Target = [u8]>,
{
    Ok(gb.check_state(file.state)?)
}

pub fn apply<R, S>(
    gb: &mut GameBoy<R, S>,
    sink: &mut RgbaVideoSink,
    file: &SlotFile<'_>,
    now_unix: u64,
) -> Result<(), SlotError>
where
    R: Deref<Target = [u8]>,
    S: DerefMut<Target = [u8]>,
{
    gb.load_state(file.state)?;
    for _ in 0..PREVIEW_FRAMES {
        sink.render_frame(gb, &mut NullAudio);
    }
    gb.load_state(file.state)?;
    if let Some(state) = gb.rtc() {
        let saved = SavedRtc {
            state,
            timestamp: file.saved_at,
        };
        restore_rtc(gb, saved, now_unix);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use gb_core::{RTC_REGISTER_COUNT, RtcState};

    use super::*;
    use crate::test_rom::{
        RAM_LEN, RAM_SIZE_8K, RAM_SIZE_NONE, TYPE_MBC3_TIMER_RAM_BATTERY, TYPE_ROM_ONLY, build_rom,
    };

    const SAMPLE_RATE: u32 = 48_000;
    const SAVED_AT: u64 = 1_700_000_000;
    const ELAPSED: u64 = 3_605;
    const BACKWARDS: u64 = 500;
    const CORRUPT_BYTE: usize = HEADER_LEN + 40;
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

    type Machine = GameBoy<Vec<u8>, Vec<u8>>;

    fn clock_machine() -> Machine {
        let rom = build_rom(TYPE_MBC3_TIMER_RAM_BATTERY, RAM_SIZE_8K);
        let mut gb = GameBoy::new(rom, vec![0; RAM_LEN], SAMPLE_RATE).expect("create machine");
        gb.set_rtc(INITIAL_RTC);
        gb
    }

    fn rtc_seconds(gb: &Machine) -> u64 {
        let rtc = gb.rtc().expect("rtc present");
        u64::from(rtc.seconds)
            + u64::from(rtc.minutes) * 60
            + u64::from(rtc.hours) * 3_600
            + u64::from(rtc.days) * 86_400
    }

    #[test]
    fn slot_file_round_trip_advances_the_clock_by_the_elapsed_time() {
        let file = capture(&clock_machine(), SAVED_AT).expect("capture");
        assert_eq!(saved_at(&file), Some(SAVED_AT));
        let parsed = SlotFile::parse(&file).expect("parse");
        let start = rtc_seconds(&clock_machine());

        let mut later = clock_machine();
        apply(
            &mut later,
            &mut RgbaVideoSink::new(),
            &parsed,
            SAVED_AT + ELAPSED,
        )
        .expect("apply later");
        assert_eq!(rtc_seconds(&later), start + ELAPSED);

        let mut earlier = clock_machine();
        apply(
            &mut earlier,
            &mut RgbaVideoSink::new(),
            &parsed,
            SAVED_AT - BACKWARDS,
        )
        .expect("apply with a clock that went backwards");
        assert_eq!(rtc_seconds(&earlier), start);
    }

    #[test]
    fn preview_is_a_complete_picture_also_for_a_state_saved_mid_frame() {
        const STEPS_INTO_FRAME: u32 = 3_000;
        const OPAQUE: u8 = 0xFF;
        let mut source = clock_machine();
        let mut steps = 0;
        let outcome = RgbaVideoSink::new().render_until(&mut source, &mut NullAudio, |_| {
            steps += 1;
            steps == STEPS_INTO_FRAME
        });
        assert!(!outcome.frame_finished);
        let file = capture(&source, SAVED_AT).expect("capture mid-frame");

        let mut target = clock_machine();
        let mut sink = RgbaVideoSink::new();
        apply(
            &mut target,
            &mut sink,
            &SlotFile::parse(&file).expect("parse"),
            SAVED_AT,
        )
        .expect("apply");
        assert!(sink.pixels().chunks(4).all(|pixel| pixel[3] == OPAQUE));
    }

    #[test]
    fn damaged_and_foreign_files_are_refused_with_a_reason() {
        let file = capture(&clock_machine(), SAVED_AT).expect("capture");
        let mut gb = clock_machine();
        let mut sink = RgbaVideoSink::new();
        let load = |gb: &mut Machine, sink: &mut RgbaVideoSink, bytes: &[u8]| {
            let parsed = SlotFile::parse(bytes)?;
            let checked = check(gb, &parsed);
            let applied = apply(gb, sink, &parsed, SAVED_AT);
            assert_eq!(checked, applied);
            applied
        };

        assert_eq!(
            load(&mut gb, &mut sink, &[1, 2, 3]),
            Err(SlotError::NotASlotFile)
        );
        assert_eq!(
            load(&mut gb, &mut sink, &file[..HEADER_LEN + 10]),
            Err(SlotError::State(StateError::Damaged))
        );
        let mut flipped = file.clone();
        flipped[CORRUPT_BYTE] ^= 0xFF;
        assert_eq!(
            load(&mut gb, &mut sink, &flipped),
            Err(SlotError::State(StateError::Damaged))
        );

        let other_rom = build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE);
        let mut other = GameBoy::new(other_rom, Vec::new(), SAMPLE_RATE).expect("other machine");
        let err = load(&mut other, &mut sink, &file).expect_err("foreign state");
        assert!(matches!(err, SlotError::State(_)));
    }
}
