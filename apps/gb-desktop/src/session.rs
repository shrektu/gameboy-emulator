use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use gb_core::audio::{AudioSink, NullAudio};
use gb_core::{Buttons, GameBoy, RtcState, RunOutcome};
use gb_host::autosave::AutoSave;
use gb_host::backup::BackupRule;
use gb_host::clock::PauseState;
use gb_host::frame::RgbaVideoSink;
use gb_host::save::encode;
use gb_host::slot::Slot;
use rtrb::Producer;

use crate::audio::AudioFlags;
use crate::battery;
use crate::debugger::control::DebugControl;
use crate::debugger::{DebugCommand, SharedSnapshot};
use crate::slots::{SharedNotice, SlotFiles};

mod debug;
mod slots;

const T_CYCLES_PER_FRAME: u64 = 70_224;
const CPU_CLOCK_HZ: u64 = 4_194_304;
const NANOS_PER_SEC: u64 = 1_000_000_000;
const FRAME_DURATION: Duration = cycles_to_duration(T_CYCLES_PER_FRAME);
const PACING_TARGET_FRAMES: u64 = 3;
const SINGLE_FRAME: u64 = 1;
const MAX_FRAMES_BEHIND: u32 = 4;
const AUDIO_WAIT_SLEEP: Duration = Duration::from_millis(1);
const AUDIO_STALL_TIMEOUT: Duration = Duration::from_secs(1);
const AUDIO_CATCHUP_DIVISOR: usize = 2;
const AUDIO_FLUSH_TIMEOUT: Duration = Duration::from_millis(250);

pub(crate) type Machine = GameBoy<Vec<u8>, Vec<u8>>;

pub(crate) enum Command {
    SetButtons(Buttons),
    SetPaused(bool),
    SaveState(Slot),
    LoadState(Slot),
    Debug(DebugCommand),
    Stop,
}

pub(crate) struct BatteryState {
    path: PathBuf,
    autosave: AutoSave,
    warning: Arc<Mutex<Option<String>>>,
}

impl BatteryState {
    pub(crate) fn new(
        path: PathBuf,
        saved_ram: &[u8],
        warning: Arc<Mutex<Option<String>>>,
    ) -> Self {
        Self {
            path,
            autosave: AutoSave::new(saved_ram, Duration::ZERO),
            warning,
        }
    }

    fn write_backup(&self, gb: &Machine) -> std::io::Result<()> {
        let ram = gb.cartridge_ram();
        let encoded = encode(ram, gb.rtc(), battery::unix_timestamp_now());
        battery::rotate_backup(&self.path, &encoded, ram)
    }

    fn maybe_save(&mut self, gb: &Machine, origin: Instant) {
        let ram = gb.cartridge_ram();
        let rtc = gb.rtc();
        if self.autosave.due(origin.elapsed(), ram, rtc) {
            self.write_save(origin, ram, rtc);
        }
    }

    fn save_if_dirty(&mut self, gb: &Machine, origin: Instant) {
        let ram = gb.cartridge_ram();
        let rtc = gb.rtc();
        if self.autosave.dirty(ram, rtc, true) {
            self.write_save(origin, ram, rtc);
        }
    }

    fn write_save(&mut self, origin: Instant, ram: &[u8], rtc: Option<RtcState>) {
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
        self.autosave.saved(origin.elapsed(), ram, rtc.is_some());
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

pub(crate) struct AudioState {
    sink: RingAudioSink,
    flags: AudioFlags,
    base_target_frames: usize,
    one_gb_frame_samples: usize,
}

impl AudioState {
    pub(crate) fn new(producer: Producer<[i16; 2]>, flags: AudioFlags, sample_rate: u32) -> Self {
        Self {
            sink: RingAudioSink { producer },
            flags,
            base_target_frames: frames_to_samples(sample_rate, PACING_TARGET_FRAMES),
            one_gb_frame_samples: frames_to_samples(sample_rate, SINGLE_FRAME),
        }
    }

    fn fail(&self) {
        self.flags.fail();
    }

    fn is_active(&self) -> bool {
        !self.flags.is_failed()
    }

    fn set_muted(&self, muted: bool) {
        self.flags.set_muted(muted);
    }

    fn drain(&self) {
        self.flags.set_muted(true);
        let start = Instant::now();
        while self.queued_frames() > 0 && start.elapsed() < AUDIO_FLUSH_TIMEOUT {
            thread::sleep(AUDIO_WAIT_SLEEP);
        }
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

pub(crate) struct SaveFiles {
    pub(crate) battery: Option<BatteryState>,
    pub(crate) slots: SlotFiles,
}

pub(crate) struct UiLink {
    frame: Arc<Mutex<Vec<u8>>>,
    paused_flag: Arc<AtomicBool>,
    debug: SharedSnapshot,
    notice: SharedNotice,
    ctx: Option<egui::Context>,
}

impl UiLink {
    pub(crate) fn new(
        frame: Arc<Mutex<Vec<u8>>>,
        paused_flag: Arc<AtomicBool>,
        debug: SharedSnapshot,
        notice: SharedNotice,
        ctx: Option<egui::Context>,
    ) -> Self {
        Self {
            frame,
            paused_flag,
            debug,
            notice,
            ctx,
        }
    }
}

pub(crate) struct Session {
    gb: Machine,
    rx: Receiver<Command>,
    ui: UiLink,
    battery: Option<BatteryState>,
    slots: SlotFiles,
    backup_rule: BackupRule,
    buttons: Buttons,
    audio: Option<AudioState>,
    pause: PauseState,
    origin: Instant,
    deadline: Instant,
    sink: RgbaVideoSink,
    debug: Option<DebugControl>,
}

impl Session {
    pub(crate) fn new(
        gb: Machine,
        rx: Receiver<Command>,
        ui: UiLink,
        files: SaveFiles,
        audio: Option<AudioState>,
    ) -> Self {
        let origin = Instant::now();
        Self {
            gb,
            rx,
            ui,
            battery: files.battery,
            slots: files.slots,
            backup_rule: BackupRule::new(),
            buttons: Buttons::empty(),
            audio,
            pause: PauseState::new(),
            origin,
            deadline: origin + FRAME_DURATION,
            sink: RgbaVideoSink::new(),
            debug: None,
        }
    }

    pub(crate) fn run(mut self) {
        loop {
            if self.drain_commands().is_break() {
                return;
            }

            if self.pause.is_paused() {
                let cmd = self.rx.recv().unwrap_or(Command::Stop);
                if self.apply_command(cmd).is_break() {
                    return;
                }
                continue;
            }

            let outcome = self.render_frame();
            self.backup_rule.ran(u64::from(outcome.cycles));
            self.publish_frame();
            if outcome.stopped {
                self.set_paused(true);
                continue;
            }
            self.publish_debug();
            if let Some(bat) = self.battery.as_mut() {
                bat.maybe_save(&self.gb, self.origin);
            }

            let frame_time = cycles_to_duration(u64::from(outcome.cycles));
            if self.pace_frame(frame_time).is_break() {
                return;
            }
        }
    }

    fn render_frame(&mut self) -> RunOutcome {
        let Self {
            gb,
            sink,
            audio,
            debug,
            ..
        } = self;
        if let Some(control) = debug.as_mut() {
            control.sync(gb.cpu_state());
        }
        let stop = |cpu| {
            debug
                .as_mut()
                .is_some_and(|control| control.after_step(cpu))
        };
        match audio.as_mut().filter(|a| a.is_active()) {
            Some(a) => sink.render_until(gb, &mut a.sink, stop),
            None => sink.render_until(gb, &mut NullAudio, stop),
        }
    }

    fn publish_frame(&self) {
        lock(&self.ui.frame).copy_from_slice(self.sink.pixels());
        self.request_repaint();
    }

    fn active_audio(&self) -> Option<&AudioState> {
        self.audio.as_ref().filter(|a| a.is_active())
    }

    fn pace_frame(&mut self, frame_time: Duration) -> ControlFlow<()> {
        let audio_running_low = self
            .active_audio()
            .is_some_and(|a| a.queued_frames() < a.target_frames() / AUDIO_CATCHUP_DIVISOR);
        if audio_running_low {
            self.deadline = Instant::now() + frame_time;
            return ControlFlow::Continue(());
        }
        sleep_wall_clock(&mut self.deadline, frame_time);
        self.wait_for_audio()
    }

    fn drain_commands(&mut self) -> ControlFlow<()> {
        while let Ok(cmd) = self.rx.try_recv() {
            self.apply_command(cmd)?;
        }
        ControlFlow::Continue(())
    }

    fn apply_command(&mut self, cmd: Command) -> ControlFlow<()> {
        match cmd {
            Command::SetButtons(buttons) => self.set_buttons(buttons),
            Command::SetPaused(paused) => self.set_paused(paused),
            Command::SaveState(slot) => self.save_slot(slot),
            Command::LoadState(slot) => self.load_slot(slot),
            Command::Debug(command) => self.apply_debug(command),
            Command::Stop => {
                self.shut_down();
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }

    fn set_buttons(&mut self, buttons: Buttons) {
        self.buttons = buttons;
        self.gb.set_buttons(buttons);
    }

    fn set_paused(&mut self, paused: bool) {
        let now = self.origin.elapsed();
        let was_paused = self.pause.is_paused();
        let just_paused = paused && !was_paused;
        self.pause.set_paused(paused, now, &mut self.gb);
        self.set_muted(paused);
        if paused {
            self.clear_debug_goal();
        }
        if just_paused {
            self.publish_debug();
        }
        if paused != was_paused {
            self.ui.paused_flag.store(paused, Ordering::Release);
            self.request_repaint();
        }
        if just_paused {
            self.save_battery();
        }
        self.deadline = Instant::now() + FRAME_DURATION;
    }

    fn shut_down(&mut self) {
        let now = self.origin.elapsed();
        self.set_muted(true);
        self.pause.advance_rtc(now, &mut self.gb);
        self.save_battery();
    }

    fn set_muted(&self, muted: bool) {
        if let Some(audio) = self.audio.as_ref() {
            audio.set_muted(muted);
        }
    }

    fn save_battery(&mut self) {
        if let Some(battery) = self.battery.as_mut() {
            battery.save_if_dirty(&self.gb, self.origin);
        }
    }

    fn queued_above_target(&self) -> Option<usize> {
        let audio = self.active_audio()?;
        let queued = audio.queued_frames();
        (queued > audio.target_frames()).then_some(queued)
    }

    fn wait_for_audio(&mut self) -> ControlFlow<()> {
        let mut last_queued = usize::MAX;
        let mut last_progress = Instant::now();
        loop {
            self.drain_commands()?;
            if self.pause.is_paused() {
                break;
            }
            let Some(queued) = self.queued_above_target() else {
                break;
            };
            if queued < last_queued {
                last_queued = queued;
                last_progress = Instant::now();
            } else if last_progress.elapsed() >= AUDIO_STALL_TIMEOUT {
                eprintln!("audio output stalled; falling back to wall-clock pacing");
                if let Some(audio) = self.audio.as_ref() {
                    audio.fail();
                }
                break;
            }
            thread::sleep(AUDIO_WAIT_SLEEP);
        }
        ControlFlow::Continue(())
    }

    fn request_repaint(&self) {
        if let Some(ctx) = self.ui.ctx.as_ref() {
            ctx.request_repaint();
        }
    }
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

const fn cycles_to_duration(t_cycles: u64) -> Duration {
    Duration::from_nanos(t_cycles * NANOS_PER_SEC / CPU_CLOCK_HZ)
}

fn frames_to_samples(sample_rate: u32, gb_frames: u64) -> usize {
    ((u64::from(sample_rate) * T_CYCLES_PER_FRAME * gb_frames) / CPU_CLOCK_HZ) as usize
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
