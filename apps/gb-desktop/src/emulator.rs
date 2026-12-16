use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use gb_core::audio::{AudioSink, NullAudio};
use gb_core::video::{DMG_SHADES, Pixel, SCREEN_HEIGHT, SCREEN_WIDTH, VideoSink, to_rgba8888};
use gb_core::{Buttons, CartridgeError, CartridgeHeader, GameBoy, RtcState};
use rtrb::Producer;

use crate::audio::{AudioFlags, AudioOutput};
use crate::battery::{self, LoadedSave};

const T_CYCLES_PER_FRAME: u64 = 70_224;
const CPU_CLOCK_HZ: u64 = 4_194_304;
const NANOS_PER_SEC: u64 = 1_000_000_000;
const FRAME_DURATION: Duration = cycles_to_duration(T_CYCLES_PER_FRAME);
const MAX_FRAMES_BEHIND: u32 = 4;
const SAVE_INTERVAL: Duration = Duration::from_secs(2);
const RTC_SAVE_INTERVAL: Duration = Duration::from_secs(60);
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const PACING_TARGET_FRAMES: u64 = 3;
const SINGLE_FRAME: u64 = 1;
const AUDIO_WAIT_SLEEP: Duration = Duration::from_millis(1);
const AUDIO_STALL_TIMEOUT: Duration = Duration::from_secs(1);
const AUDIO_CATCHUP_DIVISOR: usize = 2;
const RGBA_BYTES_PER_PIXEL: usize = 4;
const ROW_BYTE_LEN: usize = SCREEN_WIDTH * RGBA_BYTES_PER_PIXEL;
pub const FRAME_BYTE_LEN: usize = ROW_BYTE_LEN * SCREEN_HEIGHT;

type Machine = GameBoy<Vec<u8>, Vec<u8>>;

pub enum Command {
    SetButtons(Buttons),
    SetPaused(bool),
    Stop,
}

#[derive(Debug)]
pub enum StartError {
    Io(std::io::Error),
    Cartridge(CartridgeError),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Io(err) => write!(f, "failed to read ROM: {err}"),
            StartError::Cartridge(err) => write!(f, "invalid ROM: {err:?}"),
        }
    }
}

struct RgbaVideoSink {
    pixels: Vec<u8>,
    delivered_any: bool,
}

impl RgbaVideoSink {
    fn new() -> Self {
        Self {
            pixels: vec![0; FRAME_BYTE_LEN],
            delivered_any: false,
        }
    }

    fn reset_frame(&mut self) {
        self.delivered_any = false;
    }

    fn fill_white(&mut self) {
        self.pixels
            .as_chunks_mut::<RGBA_BYTES_PER_PIXEL>()
            .0
            .fill(to_rgba8888(DMG_SHADES[0]));
    }
}

impl VideoSink for RgbaVideoSink {
    fn line(&mut self, y: u8, pixels: &[Pixel; SCREEN_WIDTH]) {
        self.delivered_any = true;
        let row = usize::from(y);
        if row >= SCREEN_HEIGHT {
            return;
        }
        let row_start = row * ROW_BYTE_LEN;
        let row_bytes = &mut self.pixels[row_start..row_start + ROW_BYTE_LEN];
        let row_pixels = row_bytes.as_chunks_mut::<RGBA_BYTES_PER_PIXEL>().0;
        for (rgba, &pixel) in row_pixels.iter_mut().zip(pixels) {
            *rgba = to_rgba8888(pixel);
        }
    }
}

struct BatteryState {
    path: PathBuf,
    last_saved: Vec<u8>,
    last_check: Instant,
    last_rtc_save: Instant,
    warning: Arc<Mutex<Option<String>>>,
}

impl BatteryState {
    fn maybe_save(&mut self, gb: &Machine) {
        if self.last_check.elapsed() < SAVE_INTERVAL {
            return;
        }
        self.last_check = Instant::now();
        let rtc_due = self.last_rtc_save.elapsed() >= RTC_SAVE_INTERVAL;
        self.save_if_dirty(gb.cartridge_ram(), gb.rtc(), rtc_due);
    }

    fn save_if_dirty(&mut self, ram: &[u8], rtc: Option<RtcState>, force_rtc: bool) {
        let ram_dirty = ram != self.last_saved.as_slice();
        let rtc_due = force_rtc && rtc.is_some();
        if !ram_dirty && !rtc_due {
            return;
        }
        if let Err(err) =
            battery::store_with_rtc(&self.path, ram, rtc, battery::unix_timestamp_now())
        {
            let msg = format!(
                "failed to write battery save {}: {err}",
                self.path.display()
            );
            eprintln!("{msg}");
            *lock(&self.warning) = Some(msg);
            return;
        }
        *lock(&self.warning) = None;
        self.last_saved.clear();
        self.last_saved.extend_from_slice(ram);
        if rtc.is_some() {
            self.last_rtc_save = Instant::now();
        }
    }
}

struct RingAudioSink {
    producer: Producer<[i16; 2]>,
}

impl AudioSink for RingAudioSink {
    fn samples(&mut self, frames: &[[i16; 2]]) {
        for &frame in frames {
            let _ = self.producer.push(frame);
        }
    }
}

struct AudioState {
    sink: RingAudioSink,
    flags: AudioFlags,
    base_target_frames: usize,
    one_gb_frame_samples: usize,
}

impl AudioState {
    fn is_active(&self) -> bool {
        !self.flags.is_failed()
    }

    fn set_muted(&self, muted: bool) {
        self.flags.set_muted(muted);
    }

    fn capacity(&self) -> usize {
        self.sink.producer.buffer().capacity()
    }

    fn queued_frames(&self) -> usize {
        self.capacity() - self.sink.producer.slots()
    }

    fn target_frames(&self) -> usize {
        let target = self
            .base_target_frames
            .max(self.flags.callback_frames() + self.one_gb_frame_samples);
        target.min(self.capacity().saturating_sub(self.one_gb_frame_samples))
    }
}

pub struct EmulatorHandle {
    tx: Sender<Command>,
    frame: Arc<Mutex<Vec<u8>>>,
    save_warning: Arc<Mutex<Option<String>>>,
    _audio: Option<AudioOutput>,
    join: Option<JoinHandle<()>>,
}

impl EmulatorHandle {
    pub fn start(rom_path: &Path, ctx: Option<egui::Context>) -> Result<Self, StartError> {
        let rom = std::fs::read(rom_path).map_err(StartError::Io)?;
        let header = CartridgeHeader::parse(&rom).map_err(StartError::Cartridge)?;
        let ram_size = header.ram_size();
        let save_path = battery::save_path(rom_path);
        let LoadedSave {
            data: ram,
            rtc: loaded_rtc,
            can_save,
            warning: initial_warning,
            resolved_path,
        } = if header.has_battery() && (ram_size > 0 || header.has_rtc()) {
            battery::load(&save_path, ram_size, header.has_rtc())
        } else {
            LoadedSave {
                data: vec![0; ram_size],
                rtc: None,
                can_save: false,
                warning: None,
                resolved_path: save_path,
            }
        };
        let last_saved = ram.clone();
        let (audio_output, audio_state, sample_rate) = match AudioOutput::open() {
            Ok((output, producer)) => {
                let rate = output.sample_rate();
                let state = AudioState {
                    sink: RingAudioSink { producer },
                    flags: output.flags(),
                    base_target_frames: frames_to_samples(rate, PACING_TARGET_FRAMES),
                    one_gb_frame_samples: frames_to_samples(rate, SINGLE_FRAME),
                };
                (Some(output), Some(state), rate)
            }
            Err(err) => {
                eprintln!("failed to open audio output: {err}");
                (None, None, DEFAULT_SAMPLE_RATE)
            }
        };
        let mut gb = GameBoy::new(rom, ram, sample_rate).map_err(StartError::Cartridge)?;
        if let Some(rtc) = loaded_rtc {
            gb.set_rtc(rtc.state);
            let elapsed = battery::unix_timestamp_now().saturating_sub(rtc.timestamp);
            gb.advance_rtc(elapsed);
        }

        let frame = Arc::new(Mutex::new(vec![0; FRAME_BYTE_LEN]));
        let thread_frame = Arc::clone(&frame);
        let save_warning = Arc::new(Mutex::new(initial_warning));
        let (tx, rx) = mpsc::channel();
        let battery = can_save.then(|| BatteryState {
            path: resolved_path,
            last_saved,
            last_check: Instant::now(),
            last_rtc_save: Instant::now(),
            warning: Arc::clone(&save_warning),
        });

        let join = thread::spawn(move || run_loop(gb, rx, thread_frame, ctx, battery, audio_state));

        Ok(Self {
            tx,
            frame,
            save_warning,
            _audio: audio_output,
            join: Some(join),
        })
    }

    pub fn save_warning(&self) -> Option<String> {
        lock(&self.save_warning).clone()
    }

    pub fn set_buttons(&self, buttons: Buttons) {
        let _ = self.tx.send(Command::SetButtons(buttons));
    }

    pub fn set_paused(&self, paused: bool) {
        let _ = self.tx.send(Command::SetPaused(paused));
    }

    pub fn copy_frame(&self, out: &mut Vec<u8>) {
        out.clone_from(&lock(&self.frame));
    }

    pub fn stop(&mut self) -> Option<String> {
        let _ = self.tx.send(Command::Stop);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        self.save_warning()
    }
}

impl Drop for EmulatorHandle {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

const fn cycles_to_duration(cycles: u64) -> Duration {
    Duration::from_nanos((cycles * NANOS_PER_SEC) / CPU_CLOCK_HZ)
}

fn frames_to_samples(sample_rate: u32, gb_frames: u64) -> usize {
    ((u64::from(sample_rate) * T_CYCLES_PER_FRAME * gb_frames) / CPU_CLOCK_HZ) as usize
}

fn save_battery(battery: &mut Option<BatteryState>, gb: &Machine) {
    if let Some(bat) = battery.as_mut() {
        bat.save_if_dirty(gb.cartridge_ram(), gb.rtc(), true);
    }
}

struct PauseState {
    paused_at: Option<Instant>,
    rtc_remainder: Duration,
}

impl PauseState {
    fn new() -> Self {
        Self {
            paused_at: None,
            rtc_remainder: Duration::ZERO,
        }
    }

    fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    fn set_paused(&mut self, paused: bool, gb: &mut Machine) {
        if paused {
            self.paused_at.get_or_insert_with(Instant::now);
        } else {
            self.advance_rtc(gb);
        }
    }

    fn advance_rtc(&mut self, gb: &mut Machine) {
        let Some(start) = self.paused_at.take() else {
            return;
        };
        if gb.rtc().is_none_or(|rtc| rtc.halted) {
            self.rtc_remainder = Duration::ZERO;
            return;
        }
        let total = self.rtc_remainder + start.elapsed();
        let whole_secs = total.as_secs();
        self.rtc_remainder = total - Duration::from_secs(whole_secs);
        if whole_secs > 0 {
            gb.advance_rtc(whole_secs);
        }
    }
}

fn apply_command(
    cmd: Command,
    gb: &mut Machine,
    audio: Option<&AudioState>,
    battery: &mut Option<BatteryState>,
    pause: &mut PauseState,
    deadline: &mut Instant,
) -> ControlFlow<()> {
    match cmd {
        Command::SetButtons(buttons) => gb.set_buttons(buttons),
        Command::SetPaused(p) => {
            let was_paused = pause.is_paused();
            pause.set_paused(p, gb);
            if let Some(a) = audio {
                a.set_muted(p);
            }
            if p && !was_paused {
                save_battery(battery, gb);
            }
            *deadline = Instant::now() + FRAME_DURATION;
        }
        Command::Stop => {
            if let Some(a) = audio {
                a.set_muted(true);
            }
            pause.advance_rtc(gb);
            save_battery(battery, gb);
            return ControlFlow::Break(());
        }
    }
    ControlFlow::Continue(())
}

fn wait_for_audio(
    rx: &Receiver<Command>,
    gb: &mut Machine,
    audio: &AudioState,
    battery: &mut Option<BatteryState>,
    pause: &mut PauseState,
    deadline: &mut Instant,
) -> ControlFlow<()> {
    let mut last_queued = audio.queued_frames();
    let mut last_progress = Instant::now();
    while audio.is_active() && audio.queued_frames() > audio.target_frames() {
        while let Ok(cmd) = rx.try_recv() {
            apply_command(cmd, gb, Some(audio), battery, pause, deadline)?;
        }
        if pause.is_paused() {
            break;
        }
        let queued = audio.queued_frames();
        if queued < last_queued {
            last_queued = queued;
            last_progress = Instant::now();
        } else if last_progress.elapsed() >= AUDIO_STALL_TIMEOUT {
            eprintln!("audio output stalled; falling back to wall-clock pacing");
            audio.flags.fail();
            break;
        }
        thread::sleep(AUDIO_WAIT_SLEEP);
    }
    ControlFlow::Continue(())
}

fn sleep_wall_clock(deadline: &mut Instant, frame_time: Duration) {
    let now = Instant::now();
    if *deadline > now {
        thread::sleep(*deadline - now);
    }
    if now.saturating_duration_since(*deadline) > FRAME_DURATION * MAX_FRAMES_BEHIND {
        *deadline = now + frame_time;
    } else {
        *deadline += frame_time;
    }
}

fn run_loop(
    mut gb: Machine,
    rx: Receiver<Command>,
    frame: Arc<Mutex<Vec<u8>>>,
    ctx: Option<egui::Context>,
    mut battery: Option<BatteryState>,
    mut audio: Option<AudioState>,
) {
    let mut sink = RgbaVideoSink::new();
    let mut pause = PauseState::new();
    let mut deadline = Instant::now() + FRAME_DURATION;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            if apply_command(
                cmd,
                &mut gb,
                audio.as_ref(),
                &mut battery,
                &mut pause,
                &mut deadline,
            )
            .is_break()
            {
                return;
            }
        }

        if pause.is_paused() {
            let cmd = rx.recv().unwrap_or(Command::Stop);
            if apply_command(
                cmd,
                &mut gb,
                audio.as_ref(),
                &mut battery,
                &mut pause,
                &mut deadline,
            )
            .is_break()
            {
                return;
            }
            continue;
        }

        sink.reset_frame();
        let cycles = match audio.as_mut().filter(|a| a.is_active()) {
            Some(a) => gb.run_frame(&mut sink, &mut a.sink),
            None => gb.run_frame(&mut sink, &mut NullAudio),
        };
        if !sink.delivered_any {
            sink.fill_white();
        }
        lock(&frame).copy_from_slice(&sink.pixels);
        if let Some(ctx) = ctx.as_ref() {
            ctx.request_repaint();
        }
        if let Some(bat) = battery.as_mut() {
            bat.maybe_save(&gb);
        }

        let frame_time = cycles_to_duration(u64::from(cycles));
        if let Some(a) = audio.as_ref().filter(|a| a.is_active()) {
            if a.queued_frames() < a.target_frames() / AUDIO_CATCHUP_DIVISOR {
                deadline = Instant::now() + frame_time;
            } else {
                sleep_wall_clock(&mut deadline, frame_time);
                if wait_for_audio(&rx, &mut gb, a, &mut battery, &mut pause, &mut deadline)
                    .is_break()
                {
                    return;
                }
            }
        } else {
            sleep_wall_clock(&mut deadline, frame_time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::unique_temp_dir;
    use gb_core::RTC_REGISTER_COUNT;

    const ROM_LEN: usize = 32 * 1024;
    const ENTRY_POINT: usize = 0x0100;
    const CARTRIDGE_TYPE_ADDR: usize = 0x0147;
    const ROM_SIZE_ADDR: usize = 0x0148;
    const RAM_SIZE_ADDR: usize = 0x0149;
    const CHECKSUM_START: usize = 0x0134;
    const CHECKSUM_END: usize = 0x014C;
    const HEADER_CHECKSUM_ADDR: usize = 0x014D;
    const TYPE_MBC1_RAM_BATTERY: u8 = 0x03;
    const TYPE_MBC3_TIMER_RAM_BATTERY: u8 = 0x10;
    const ROM_SIZE_32_KIB: u8 = 0x00;
    const RAM_SIZE_8_KIB: u8 = 0x02;
    const RAM_LEN: usize = 8 * 1024;
    const FIRST_RAM_BYTE: u8 = 0x42;
    const SECOND_RAM_BYTE: u8 = 0xBE;
    const LD_A_IMM: u8 = 0x3E;
    const LD_ADDR_A: u8 = 0xEA;
    const JR: u8 = 0x18;
    const JR_SELF_OFFSET: u8 = 0xFE;
    const RAM_ENABLE_VALUE: u8 = 0x0A;
    const RAM_ENABLE_ADDR: u16 = 0x0000;
    const EXTERNAL_RAM_START: u16 = 0xA000;
    const SECONDS_PER_MINUTE: u64 = 60;
    const SECONDS_PER_HOUR: u64 = 3_600;
    const SECONDS_PER_DAY: u64 = 86_400;
    const POLL_INTERVAL: Duration = Duration::from_millis(5);
    const WAIT_TIMEOUT: Duration = Duration::from_secs(2);

    fn store_byte(value: u8, addr: u16) -> [u8; 5] {
        let [low, high] = addr.to_le_bytes();
        [LD_A_IMM, value, LD_ADDR_A, low, high]
    }

    fn build_battery_rom(cartridge_type: u8) -> Vec<u8> {
        let mut rom = vec![0; ROM_LEN];
        let mut code = [
            store_byte(RAM_ENABLE_VALUE, RAM_ENABLE_ADDR),
            store_byte(FIRST_RAM_BYTE, EXTERNAL_RAM_START),
            store_byte(SECOND_RAM_BYTE, EXTERNAL_RAM_START + 1),
        ]
        .concat();
        code.extend([JR, JR_SELF_OFFSET]);
        rom[ENTRY_POINT..ENTRY_POINT + code.len()].copy_from_slice(&code);
        rom[CARTRIDGE_TYPE_ADDR] = cartridge_type;
        rom[ROM_SIZE_ADDR] = ROM_SIZE_32_KIB;
        rom[RAM_SIZE_ADDR] = RAM_SIZE_8_KIB;
        let mut checksum: u8 = 0;
        for &byte in &rom[CHECKSUM_START..=CHECKSUM_END] {
            checksum = checksum.wrapping_sub(byte).wrapping_sub(1);
        }
        rom[HEADER_CHECKSUM_ADDR] = checksum;
        rom
    }

    fn wait_for_first_frame(handle: &EmulatorHandle) {
        let start = Instant::now();
        let mut frame_buf = Vec::new();
        loop {
            handle.copy_frame(&mut frame_buf);
            if frame_buf.iter().any(|&b| b != 0) {
                break;
            }
            assert!(
                start.elapsed() < WAIT_TIMEOUT,
                "timed out waiting for first frame"
            );
            thread::sleep(POLL_INTERVAL);
        }
    }

    #[test]
    fn emulator_thread_writes_battery_save_on_stop() {
        let dir = unique_temp_dir("emu_test");
        let rom_path = dir.join("test.gb");
        std::fs::write(&rom_path, build_battery_rom(TYPE_MBC1_RAM_BATTERY)).expect("write rom");

        let mut handle = EmulatorHandle::start(&rom_path, None).expect("start emulator");
        wait_for_first_frame(&handle);
        handle.stop();

        let sav = std::fs::read(battery::save_path(&rom_path)).expect("read sav");
        assert_eq!(sav.len(), RAM_LEN);
        assert_eq!(sav[0], FIRST_RAM_BYTE);
        assert_eq!(sav[1], SECOND_RAM_BYTE);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn rtc_total_seconds(rtc: RtcState) -> u64 {
        u64::from(rtc.days) * SECONDS_PER_DAY
            + u64::from(rtc.hours) * SECONDS_PER_HOUR
            + u64::from(rtc.minutes) * SECONDS_PER_MINUTE
            + u64::from(rtc.seconds)
    }

    #[test]
    fn mbc3_rtc_save_roundtrip_advances_elapsed_time() {
        const PAST_SECONDS: u64 = 3_605;
        const TOLERANCE_SECONDS: u64 = 30;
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
        let dir = unique_temp_dir("emu_rtc_test");
        let rom_path = dir.join("rtc.gb");
        std::fs::write(&rom_path, build_battery_rom(TYPE_MBC3_TIMER_RAM_BATTERY))
            .expect("write rom");

        let sav_path = battery::save_path(&rom_path);
        let past_ts = battery::unix_timestamp_now().saturating_sub(PAST_SECONDS);
        battery::store_with_rtc(&sav_path, &vec![0u8; RAM_LEN], Some(INITIAL_RTC), past_ts)
            .expect("write initial rtc save");

        let mut handle = EmulatorHandle::start(&rom_path, None).expect("start emulator");
        wait_for_first_frame(&handle);
        handle.stop();

        let loaded = battery::load(&sav_path, RAM_LEN, true);
        let saved_rtc = loaded.rtc.expect("rtc footer present").state;
        let expected_min = rtc_total_seconds(INITIAL_RTC) + PAST_SECONDS;
        let actual = rtc_total_seconds(saved_rtc);
        assert!(
            (expected_min..=expected_min + TOLERANCE_SECONDS).contains(&actual),
            "expected RTC seconds in {expected_min}..={}, got {actual}",
            expected_min + TOLERANCE_SECONDS
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
