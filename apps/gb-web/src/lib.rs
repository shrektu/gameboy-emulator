mod pacing;

use std::time::Duration;

use gb_core::audio::{AudioSink, NullAudio};
use gb_core::{Buttons, CartridgeError, CartridgeHeader, GameBoy, Model};
use gb_host::age::age_text;
use gb_host::autosave::AutoSave;
use gb_host::backup::{BackupRule, same_ram};
use gb_host::clock::{PauseState, restore_rtc};
use gb_host::frame::RgbaVideoSink;
use gb_host::save::{decode, encode};
use gb_host::slot::{self, SlotFile};
use wasm_bindgen::prelude::*;

use crate::pacing::{MAX_FRAMES_BEHIND, Pacer, ms_to_duration};

const SAMPLE_SCALE: f32 = 32_768.0;
const TITLE_START: usize = 0x0134;
const TITLE_END: usize = 0x0143;
const ASCII_PRINTABLE_MIN: u8 = 0x20;
const ASCII_PRINTABLE_MAX: u8 = 0x7E;

fn unix_to_duration(unix_secs: f64) -> Duration {
    if unix_secs <= 0.0 || !unix_secs.is_finite() {
        return Duration::ZERO;
    }
    Duration::try_from_secs_f64(unix_secs).unwrap_or(Duration::ZERO)
}

fn unix_to_timestamp(unix_secs: f64) -> u64 {
    unix_secs.max(0.0) as u64
}

#[wasm_bindgen(js_name = slotSavedAt)]
pub fn slot_saved_at(bytes: &[u8]) -> Option<f64> {
    slot::saved_at(bytes).map(|saved_at| saved_at as f64)
}

#[wasm_bindgen(js_name = slotAgeText)]
pub fn slot_age_text(saved_at: f64, unix_secs: f64) -> String {
    age_text(unix_to_timestamp(saved_at), unix_to_timestamp(unix_secs))
}

fn parse_title(rom: &[u8]) -> String {
    let bytes = rom.get(TITLE_START..=TITLE_END).unwrap_or(&[]);
    let end = bytes
        .iter()
        .position(|&b| !(ASCII_PRINTABLE_MIN..=ASCII_PRINTABLE_MAX).contains(&b))
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_owned()
}

type Machine = GameBoy<Vec<u8>, Vec<u8>>;

fn build_machine(
    rom: Vec<u8>,
    ram: Vec<u8>,
    sample_rate: u32,
    colorize_monochrome: bool,
) -> Result<Machine, CartridgeError> {
    if colorize_monochrome {
        GameBoy::with_model(rom, ram, sample_rate, Model::Cgb)
    } else {
        GameBoy::new(rom, ram, sample_rate)
    }
}

#[wasm_bindgen]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Button {
    Right,
    Left,
    Up,
    Down,
    A,
    B,
    Select,
    Start,
}

impl Button {
    fn to_core(self) -> Buttons {
        match self {
            Button::Right => Buttons::RIGHT,
            Button::Left => Buttons::LEFT,
            Button::Up => Buttons::UP,
            Button::Down => Buttons::DOWN,
            Button::A => Buttons::A,
            Button::B => Buttons::B,
            Button::Select => Buttons::SELECT,
            Button::Start => Buttons::START,
        }
    }
}

#[derive(Default)]
struct VecAudioSink {
    samples: Vec<f32>,
}

impl AudioSink for VecAudioSink {
    fn samples(&mut self, samples: &[[i16; 2]]) {
        self.samples.reserve(samples.len() * 2);
        for &[left, right] in samples {
            self.samples.push(f32::from(left) / SAMPLE_SCALE);
            self.samples.push(f32::from(right) / SAMPLE_SCALE);
        }
    }
}

fn encode_autosave(
    autosave: &mut AutoSave,
    gb: &Machine,
    now: Duration,
    unix_secs: f64,
) -> Vec<u8> {
    let ram = gb.cartridge_ram();
    let rtc = gb.rtc();
    autosave.saved(now, ram, rtc.is_some());
    encode(ram, rtc, unix_to_timestamp(unix_secs))
}

#[wasm_bindgen]
pub struct Emulator {
    gb: Machine,
    title: String,
    buttons: Buttons,
    video: RgbaVideoSink,
    audio: VecAudioSink,
    audio_active: bool,
    pacer: Pacer,
    pause: PauseState,
    autosave: Option<AutoSave>,
    backup_rule: BackupRule,
}

#[wasm_bindgen]
impl Emulator {
    #[wasm_bindgen(constructor)]
    pub fn new(
        rom: Vec<u8>,
        save: Option<Vec<u8>>,
        sample_rate: u32,
        now_ms: f64,
        unix_secs: f64,
        colorize_monochrome: bool,
    ) -> Result<Emulator, String> {
        let header = CartridgeHeader::parse(&rom).map_err(|err| format!("{err:?}"))?;
        let ram_len = header.ram_size();
        let has_rtc = header.has_rtc();
        let title = parse_title(&rom);

        let (ram, saved_rtc) = match save {
            Some(bytes) => {
                let decoded = decode(bytes, ram_len, has_rtc).map_err(|err| {
                    format!(
                        "battery save has wrong size ({} bytes, expected {})",
                        err.actual_len, err.expected_len
                    )
                })?;
                (decoded.ram, decoded.rtc)
            }
            None => (vec![0; ram_len], None),
        };

        let mut gb = build_machine(rom, ram, sample_rate, colorize_monochrome)
            .map_err(|err| format!("{err:?}"))?;
        if let Some(rtc) = saved_rtc {
            restore_rtc(&mut gb, rtc, unix_to_timestamp(unix_secs));
        }

        let now = ms_to_duration(now_ms);
        let autosave = header
            .has_battery()
            .then(|| AutoSave::new(gb.cartridge_ram(), now));

        Ok(Self {
            gb,
            title,
            buttons: Buttons::empty(),
            video: RgbaVideoSink::new(),
            audio: VecAudioSink::default(),
            audio_active: false,
            pacer: Pacer::new(now, sample_rate),
            pause: PauseState::new(),
            autosave,
            backup_rule: BackupRule::new(),
        })
    }

    pub fn title(&self) -> String {
        self.title.clone()
    }

    #[wasm_bindgen(js_name = hasBattery)]
    pub fn has_battery(&self) -> bool {
        self.autosave.is_some()
    }

    #[wasm_bindgen(js_name = setButton)]
    pub fn set_button(&mut self, button: Button, pressed: bool) {
        self.buttons.set(button.to_core(), pressed);
        self.gb.set_buttons(self.buttons);
    }

    #[wasm_bindgen(js_name = setAudioActive)]
    pub fn set_audio_active(&mut self, active: bool) {
        self.audio_active = active;
    }

    pub fn run(&mut self, now_ms: f64, audio_queued_frames: u32) -> bool {
        if self.pause.is_paused() {
            return false;
        }
        let now = ms_to_duration(now_ms);
        if self.audio_active {
            self.run_audio_paced(now, audio_queued_frames)
        } else {
            self.run_wall_clock_paced(now)
        }
    }

    fn run_audio_paced(&mut self, now: Duration, audio_queued_frames: u32) -> bool {
        let frames = self.pacer.audio_frames_to_run(now, audio_queued_frames);
        if frames == 0 {
            return false;
        }
        for _ in 0..frames - 1 {
            let cycles = self.gb.skip_frame(&mut self.audio);
            self.backup_rule.ran(u64::from(cycles));
        }
        let cycles = self.video.render_frame(&mut self.gb, &mut self.audio);
        self.backup_rule.ran(u64::from(cycles));
        true
    }

    fn run_wall_clock_paced(&mut self, now: Duration) -> bool {
        let mut count = 0;
        while self.pacer.wall_clock_due(now) && count < MAX_FRAMES_BEHIND {
            let cycles = self.video.render_frame(&mut self.gb, &mut NullAudio);
            self.pacer.advance_wall_clock(cycles);
            self.backup_rule.ran(u64::from(cycles));
            count += 1;
        }
        if count == MAX_FRAMES_BEHIND {
            self.pacer.resync_wall_clock(now);
        }
        count > 0
    }

    pub fn frame(&self) -> Vec<u8> {
        self.video.pixels().to_vec()
    }

    #[wasm_bindgen(js_name = takeAudio)]
    pub fn take_audio(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.audio.samples)
    }

    #[wasm_bindgen(js_name = isPaused)]
    pub fn is_paused(&self) -> bool {
        self.pause.is_paused()
    }

    #[wasm_bindgen(js_name = setPaused)]
    pub fn set_paused(&mut self, paused: bool, now_ms: f64, unix_secs: f64) {
        self.pause
            .set_paused(paused, unix_to_duration(unix_secs), &mut self.gb);
        if !paused {
            self.pacer.reset_deadline(ms_to_duration(now_ms));
        }
    }

    fn sync_paused_rtc(&mut self, unix_time: Duration) {
        self.pause.sync_rtc(unix_time, &mut self.gb);
    }

    #[wasm_bindgen(js_name = saveFailed)]
    pub fn save_failed(&mut self) {
        if let Some(autosave) = self.autosave.as_mut() {
            autosave.invalidate();
        }
    }

    #[wasm_bindgen(js_name = pollSave)]
    pub fn poll_save(&mut self, now_ms: f64, unix_secs: f64) -> Option<Vec<u8>> {
        if self.pause.is_paused() {
            return None;
        }
        let autosave = self.autosave.as_mut()?;
        let now = ms_to_duration(now_ms);
        if !autosave.due(now, self.gb.cartridge_ram(), self.gb.rtc()) {
            return None;
        }
        Some(encode_autosave(autosave, &self.gb, now, unix_secs))
    }

    #[wasm_bindgen(js_name = flushSave)]
    pub fn flush_save(&mut self, now_ms: f64, unix_secs: f64) -> Option<Vec<u8>> {
        self.sync_paused_rtc(unix_to_duration(unix_secs));
        let autosave = self.autosave.as_mut()?;
        if !autosave.dirty(self.gb.cartridge_ram(), self.gb.rtc(), true) {
            return None;
        }
        let now = ms_to_duration(now_ms);
        Some(encode_autosave(autosave, &self.gb, now, unix_secs))
    }

    #[wasm_bindgen(js_name = saveState)]
    pub fn save_state(&mut self, unix_secs: f64) -> Result<Vec<u8>, String> {
        self.sync_paused_rtc(unix_to_duration(unix_secs));
        slot::capture(&self.gb, unix_to_timestamp(unix_secs)).map_err(|err| err.to_string())
    }

    #[wasm_bindgen(js_name = batterySnapshot)]
    pub fn battery_snapshot(&mut self, unix_secs: f64) -> Option<Vec<u8>> {
        if !self.has_battery() {
            return None;
        }
        self.sync_paused_rtc(unix_to_duration(unix_secs));
        Some(encode(
            self.gb.cartridge_ram(),
            self.gb.rtc(),
            unix_to_timestamp(unix_secs),
        ))
    }

    #[wasm_bindgen(js_name = batteryBackup)]
    pub fn battery_backup(&mut self, unix_secs: f64) -> Option<Vec<u8>> {
        if !self.backup_rule.needs_backup(self.gb.cartridge_ram()) {
            return None;
        }
        self.battery_snapshot(unix_secs)
    }

    #[wasm_bindgen(js_name = matchesBackup)]
    pub fn matches_backup(&self, saved: &[u8]) -> bool {
        same_ram(saved, self.gb.cartridge_ram())
    }

    #[wasm_bindgen(js_name = checkState)]
    pub fn check_state(&self, bytes: &[u8]) -> Result<(), String> {
        let file = SlotFile::parse(bytes).map_err(|err| err.to_string())?;
        slot::check(&self.gb, &file).map_err(|err| err.to_string())
    }

    #[wasm_bindgen(js_name = loadState)]
    pub fn load_state(&mut self, bytes: &[u8], now_ms: f64, unix_secs: f64) -> Result<(), String> {
        let file = SlotFile::parse(bytes).map_err(|err| err.to_string())?;
        slot::apply(
            &mut self.gb,
            &mut self.video,
            &file,
            unix_to_timestamp(unix_secs),
        )
        .map_err(|err| err.to_string())?;
        self.backup_rule.loaded(self.gb.cartridge_ram());
        self.gb.set_buttons(self.buttons);
        self.audio.samples.clear();
        self.pause.restart(unix_to_duration(unix_secs));
        self.pacer.reset_deadline(ms_to_duration(now_ms));
        Ok(())
    }

    #[wasm_bindgen(js_name = exportSave)]
    pub fn export_save(&mut self, unix_secs: f64) -> Option<Vec<u8>> {
        if !self.has_battery() {
            return None;
        }
        self.sync_paused_rtc(unix_to_duration(unix_secs));
        Some(encode(
            self.gb.cartridge_ram(),
            self.gb.rtc(),
            unix_to_timestamp(unix_secs),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gb_core::RTC_REGISTER_COUNT;
    use gb_host::test_rom::{
        RAM_LEN, RAM_SIZE_8K, RAM_SIZE_NONE, TYPE_MBC3_TIMER_RAM_BATTERY, TYPE_ROM_ONLY, build_rom,
    };

    const SAMPLE_RATE: u32 = 48_000;
    const STEP_MS: f64 = 16.7;
    const ONE_SECOND_MS: f64 = 1_000.0;
    const MIN_FRAMES_PER_SEC: u32 = 55;
    const MAX_FRAMES_PER_SEC: u32 = 62;
    const EXCESS_AUDIO_FRAMES: u32 = 10_000;
    const UNIX_START: f64 = 1_700_000_000.0;
    const UNIX_ADVANCE: f64 = 3_605.0;
    const EXPECTED_SECONDS_ADVANCE: u64 = 3_605;

    #[test]
    fn wall_clock_pacing_renders_about_60_fps_and_caps_catchup() {
        let mut emu = Emulator::new(
            build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE),
            None,
            SAMPLE_RATE,
            0.0,
            UNIX_START,
            false,
        )
        .expect("create rom-only emulator");

        let mut rendered = 0;
        let mut now_ms = STEP_MS;
        while now_ms <= ONE_SECOND_MS {
            if emu.run(now_ms, 0) {
                rendered += 1;
            }
            now_ms += STEP_MS;
        }
        assert!(
            (MIN_FRAMES_PER_SEC..=MAX_FRAMES_PER_SEC).contains(&rendered),
            "expected ~60 frames, got {rendered}"
        );

        let before = emu.take_audio().len();
        assert_eq!(before, 0);
        emu.set_audio_active(true);
        assert!(emu.run(now_ms + ONE_SECOND_MS, 0));
        let samples = emu.take_audio().len();
        assert!(samples > 0);
    }

    #[test]
    fn audio_governor_skips_when_full_and_refills_when_empty() {
        let mut emu = Emulator::new(
            build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE),
            None,
            SAMPLE_RATE,
            0.0,
            UNIX_START,
            false,
        )
        .expect("create rom-only emulator");
        emu.set_audio_active(true);

        assert!(!emu.run(STEP_MS, EXCESS_AUDIO_FRAMES));
        assert_eq!(emu.take_audio().len(), 0);

        assert!(emu.run(1.0, 0));
        let stereo_frames = emu.take_audio().len() / 2;
        let expected_target = (SAMPLE_RATE as usize * 70_224 * 3) / 4_194_304;
        assert!(
            stereo_frames >= expected_target - 100,
            "expected ~{expected_target} stereo frames, got {stereo_frames}"
        );

        let mut slow_emu = Emulator::new(
            build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE),
            None,
            SAMPLE_RATE,
            0.0,
            UNIX_START,
            false,
        )
        .expect("create slow-raf emulator");
        slow_emu.set_audio_active(true);

        const SLOW_STEP_MS: f64 = 66.0;
        let drained_per_step = ((f64::from(SAMPLE_RATE) * SLOW_STEP_MS) / 1_000.0) as u32;
        let mut queued: u32 = 0;
        let mut total_samples: usize = 0;
        let mut t_ms = SLOW_STEP_MS;
        while t_ms <= ONE_SECOND_MS {
            queued = queued.saturating_sub(drained_per_step);
            if slow_emu.run(t_ms, queued) {
                let produced = slow_emu.take_audio().len() / 2;
                total_samples += produced;
                queued += produced as u32;
            }
            t_ms += SLOW_STEP_MS;
        }
        let approx_frames = total_samples / ((SAMPLE_RATE as usize * 70_224) / 4_194_304);
        assert!(
            (MIN_FRAMES_PER_SEC as usize..=MAX_FRAMES_PER_SEC as usize + 5)
                .contains(&approx_frames),
            "expected ~60 frames/s at 66 ms rAF, got ~{approx_frames}"
        );
    }

    #[test]
    fn colorize_option_runs_a_monochrome_rom_in_compatibility_mode() {
        let machine = |colorize| {
            Emulator::new(
                build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE),
                None,
                SAMPLE_RATE,
                0.0,
                UNIX_START,
                colorize,
            )
            .expect("create rom-only emulator")
            .gb
        };

        assert_eq!(machine(false).model(), Model::Dmg);
        assert!(!machine(false).is_compatibility_mode());
        assert_eq!(machine(true).model(), Model::Cgb);
        assert!(machine(true).is_compatibility_mode());
    }

    #[test]
    fn mbc3_flush_save_roundtrip_advances_rtc() {
        let mut emu = Emulator::new(
            build_rom(TYPE_MBC3_TIMER_RAM_BATTERY, RAM_SIZE_8K),
            None,
            SAMPLE_RATE,
            0.0,
            UNIX_START,
            false,
        )
        .expect("create mbc3 emulator");

        let saved = emu.flush_save(0.0, UNIX_START).expect("flush initial save");
        let mut restored = Emulator::new(
            build_rom(TYPE_MBC3_TIMER_RAM_BATTERY, RAM_SIZE_8K),
            Some(saved),
            SAMPLE_RATE,
            0.0,
            UNIX_START + UNIX_ADVANCE,
            false,
        )
        .expect("restore mbc3 emulator");

        let exported = restored
            .export_save(UNIX_START + UNIX_ADVANCE)
            .expect("export save");
        let decoded = decode(exported, RAM_LEN, true).expect("decode save");
        let rtc = decoded.rtc.expect("rtc present");
        let total_secs = u64::from(rtc.state.seconds)
            + u64::from(rtc.state.minutes) * 60
            + u64::from(rtc.state.hours) * 3600
            + u64::from(rtc.state.days) * 86_400;
        assert_eq!(total_secs, EXPECTED_SECONDS_ADVANCE);
        assert_eq!(rtc.state.latched, [0; RTC_REGISTER_COUNT]);
    }

    #[test]
    fn state_slot_round_trip_through_the_exported_api() {
        let machine = |colorize| {
            Emulator::new(
                build_rom(TYPE_MBC3_TIMER_RAM_BATTERY, RAM_SIZE_8K),
                None,
                SAMPLE_RATE,
                0.0,
                UNIX_START,
                colorize,
            )
            .expect("create mbc3 emulator")
        };
        let mut source = machine(false);
        let state = source.save_state(UNIX_START).expect("save state");
        assert_eq!(slot_saved_at(&state), Some(UNIX_START));

        let mut target = machine(false);
        assert!(target.battery_backup(UNIX_START).is_some());
        target
            .load_state(&state, 0.0, UNIX_START + UNIX_ADVANCE)
            .expect("load state");
        assert!(target.battery_backup(UNIX_START).is_none());

        let exported = target
            .export_save(UNIX_START + UNIX_ADVANCE)
            .expect("export save");
        let rtc = decode(exported, RAM_LEN, true)
            .expect("decode save")
            .rtc
            .expect("rtc present");
        let total_secs = u64::from(rtc.state.seconds)
            + u64::from(rtc.state.minutes) * 60
            + u64::from(rtc.state.hours) * 3600;
        assert_eq!(total_secs, EXPECTED_SECONDS_ADVANCE);

        let other_mode = machine(true);
        assert!(other_mode.check_state(&state).is_err());
        assert!(target.check_state(&state).is_ok());
        let mut other_mode = other_mode;
        let refused = other_mode.load_state(&state, 0.0, UNIX_START);
        assert!(
            refused
                .expect_err("other mode")
                .contains("another console model")
        );
        assert!(target.load_state(&[1, 2, 3], 0.0, UNIX_START).is_err());
    }
}
