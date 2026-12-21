use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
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
use crate::link::pump::{Host, Pump, PumpState};
use crate::slots::{SharedNotice, SlotFiles};

mod debug;
mod slots;

pub(crate) const T_CYCLES_PER_FRAME: u64 = 70_224;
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
const LINK_POLL_STEPS: u32 = 64;
const CATCH_UP_STEPS: u32 = 32;
const IDLE_SLICE: Duration = Duration::from_millis(8);
const PAUSED_LINK_POLL: Duration = Duration::from_millis(50);

pub(crate) type Machine = GameBoy<Vec<u8>, Vec<u8>>;

pub(crate) enum Command {
    SetButtons(Buttons),
    SetPaused(bool),
    SaveState(Slot),
    LoadState(Slot),
    Debug(DebugCommand),
    AttachLink(Pump),
    DetachLink,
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
    link: Option<Pump>,
    halted: bool,
    last_housekeeping: Instant,
}

struct Piece {
    outcome: RunOutcome,
    polled: bool,
}

impl Host for Session {
    fn machine(&mut self) -> &mut Machine {
        &mut self.gb
    }

    fn catch_up(&mut self, cycles: u64) -> u64 {
        let mut ran = 0;
        while ran < cycles {
            let piece = self.render_piece(Some(CATCH_UP_STEPS));
            if piece.outcome.frame_finished {
                self.publish_frame();
            }
            if piece.outcome.cycles == 0 {
                break;
            }
            ran += u64::from(piece.outcome.cycles);
            if piece.outcome.stopped {
                self.halted = true;
                break;
            }
        }
        self.backup_rule.ran(ran);
        self.deadline += cycles_to_duration(ran);
        ran
    }

    fn holding(&self) -> bool {
        self.halted || self.pause.is_paused()
    }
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
            link: None,
            halted: false,
            last_housekeeping: origin,
        }
    }

    pub(crate) fn run(mut self) {
        loop {
            if self.drain_commands().is_break() {
                return;
            }

            if self.halted {
                self.set_paused(true);
                continue;
            }

            if self.pause.is_paused() {
                if self.wait_paused().is_break() {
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
            self.pump_link();
            if self.halted {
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

    fn wait_paused(&mut self) -> ControlFlow<()> {
        if self.link.is_none() {
            let cmd = self.rx.recv().unwrap_or(Command::Stop);
            return self.apply_command(cmd);
        }
        match self.rx.recv_timeout(PAUSED_LINK_POLL) {
            Ok(cmd) => self.apply_command(cmd),
            Err(RecvTimeoutError::Timeout) => {
                self.pump_link();
                ControlFlow::Continue(())
            }
            Err(RecvTimeoutError::Disconnected) => self.apply_command(Command::Stop),
        }
    }

    fn render_frame(&mut self) -> RunOutcome {
        let mut total = RunOutcome {
            cycles: 0,
            frame_finished: false,
            stopped: false,
        };
        loop {
            let limit = self.link.is_some().then_some(LINK_POLL_STEPS);
            let piece = self.render_piece(limit);
            total.cycles += piece.outcome.cycles;
            total.frame_finished = piece.outcome.frame_finished;
            total.stopped = piece.outcome.stopped;
            if let Some(pump) = self.link.as_mut() {
                pump.advance(piece.outcome.cycles);
            }
            if !piece.polled || total.frame_finished {
                return total;
            }
            self.pump_link();
            self.await_link_answer();
            if self.halted {
                total.stopped = true;
                return total;
            }
        }
    }

    fn render_piece(&mut self, step_limit: Option<u32>) -> Piece {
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
        let mut steps = 0;
        let mut polled = false;
        let stop = |cpu| {
            if debug
                .as_mut()
                .is_some_and(|control| control.after_step(cpu))
            {
                return true;
            }
            steps += 1;
            polled = step_limit == Some(steps);
            polled
        };
        let outcome = match audio.as_mut().filter(|a| a.is_active()) {
            Some(a) => sink.render_until(gb, &mut a.sink, stop),
            None => sink.render_until(gb, &mut NullAudio, stop),
        };
        Piece {
            outcome: RunOutcome {
                stopped: outcome.stopped && !polled,
                ..outcome
            },
            polled,
        }
    }

    fn drive_link(&mut self, step: impl FnOnce(&mut Pump, &mut Self) -> PumpState) {
        let Some(mut pump) = self.link.take() else {
            return;
        };
        if step(&mut pump, self) == PumpState::Active {
            self.link = Some(pump);
        } else {
            self.report_late_transfers(&pump);
        }
    }

    fn report_late_transfers(&self, pump: &Pump) {
        if pump.late_transfers() > 0 {
            eprintln!(
                "link: {} transfers answered without catching up",
                pump.late_transfers()
            );
        }
    }

    fn pump_link(&mut self) {
        self.drive_link(|pump, session| pump.pump(session));
    }

    fn await_link_answer(&mut self) {
        self.drive_link(|pump, session| pump.await_answer(session));
    }

    fn detach_link(&mut self) {
        self.gb.set_link_attached(false);
        if let Some(pump) = self.link.take() {
            self.report_late_transfers(&pump);
        }
    }

    fn idle_until(&mut self, until: Instant) {
        while self.link.is_some() && !self.halted {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            let mut idle = true;
            self.drive_link(|pump, session| match pump.wait(session, left) {
                Some(state) => {
                    idle = false;
                    state
                }
                None => PumpState::Active,
            });
            if idle {
                return;
            }
        }
        thread::sleep(until.saturating_duration_since(Instant::now()));
    }

    fn housekeeping(&mut self) {
        if self.last_housekeeping.elapsed() < FRAME_DURATION {
            return;
        }
        self.last_housekeeping = Instant::now();
        self.publish_debug();
        if let Some(battery) = self.battery.as_mut() {
            battery.maybe_save(&self.gb, self.origin);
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
        self.sleep_wall_clock(frame_time)?;
        self.wait_for_audio()
    }

    fn drain_commands(&mut self) -> ControlFlow<()> {
        while let Ok(cmd) = self.rx.try_recv() {
            self.apply_command(cmd)?;
        }
        self.pump_link();
        ControlFlow::Continue(())
    }

    fn apply_command(&mut self, cmd: Command) -> ControlFlow<()> {
        match cmd {
            Command::SetButtons(buttons) => self.set_buttons(buttons),
            Command::SetPaused(paused) => self.set_paused(paused),
            Command::SaveState(slot) => self.save_slot(slot),
            Command::LoadState(slot) => self.load_slot(slot),
            Command::Debug(command) => self.apply_debug(command),
            Command::AttachLink(pump) => self.link = Some(pump),
            Command::DetachLink => self.detach_link(),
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
        self.halted = false;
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

    fn sleep_wall_clock(&mut self, frame_time: Duration) -> ControlFlow<()> {
        let now = Instant::now();
        while self.link.is_some() {
            self.idle_until(self.deadline.min(Instant::now() + IDLE_SLICE));
            self.drain_commands()?;
            self.housekeeping();
            if self.holding() || Instant::now() >= self.deadline {
                break;
            }
        }
        if self.link.is_none() && !self.pause.is_paused() {
            self.idle_until(self.deadline);
        }
        if now.saturating_duration_since(self.deadline) > FRAME_DURATION * MAX_FRAMES_BEHIND {
            self.deadline = now + frame_time;
        } else {
            self.deadline += frame_time;
        }
        ControlFlow::Continue(())
    }

    fn request_repaint(&self) {
        if let Some(ctx) = self.ui.ctx.as_ref() {
            ctx.request_repaint();
        }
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
