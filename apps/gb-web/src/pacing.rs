use std::time::Duration;

const T_CYCLES_PER_FRAME: u64 = 70_224;
const CPU_CLOCK_HZ: u64 = 4_194_304;
const NANOS_PER_SEC: u64 = 1_000_000_000;
const MS_PER_SEC: f64 = 1_000.0;
const FRAME_DURATION_NANOS: u64 =
    (T_CYCLES_PER_FRAME * NANOS_PER_SEC + CPU_CLOCK_HZ / 2) / CPU_CLOCK_HZ;
const FRAME_DURATION: Duration = Duration::from_nanos(FRAME_DURATION_NANOS);
pub const MAX_FRAMES_BEHIND: u32 = 4;
const PACING_TARGET_FRAMES: u32 = 3;
const MAX_AUDIO_TARGET_FRAMES: u32 = 8;
const DECAY_WINDOW: Duration = Duration::from_secs(5);

fn cycles_to_duration(cycles: u32) -> Duration {
    Duration::from_nanos((u64::from(cycles) * NANOS_PER_SEC) / CPU_CLOCK_HZ)
}

pub fn ms_to_duration(ms: f64) -> Duration {
    if ms <= 0.0 || !ms.is_finite() {
        return Duration::ZERO;
    }
    Duration::from_secs_f64(ms / MS_PER_SEC)
}

pub struct Pacer {
    deadline: Duration,
    sample_rate: u32,
    samples_per_gb_frame: u32,
    last_call: Option<Duration>,
    max_interval: Duration,
    decay_at: Duration,
}

impl Pacer {
    pub fn new(now: Duration, sample_rate: u32) -> Self {
        let samples_per_gb_frame =
            ((u64::from(sample_rate) * T_CYCLES_PER_FRAME) / CPU_CLOCK_HZ).max(1) as u32;
        Self {
            deadline: now + FRAME_DURATION,
            sample_rate,
            samples_per_gb_frame,
            last_call: None,
            max_interval: Duration::ZERO,
            decay_at: now,
        }
    }

    pub fn reset_deadline(&mut self, now: Duration) {
        self.deadline = now + FRAME_DURATION;
        self.last_call = None;
    }

    pub fn wall_clock_due(&self, now: Duration) -> bool {
        now >= self.deadline
    }

    pub fn advance_wall_clock(&mut self, cycles: u32) {
        self.deadline += cycles_to_duration(cycles);
    }

    pub fn resync_wall_clock(&mut self, now: Duration) {
        if now >= self.deadline {
            self.deadline = now + FRAME_DURATION;
        }
    }

    pub fn audio_frames_to_run(&mut self, now: Duration, audio_queued_frames: u32) -> u32 {
        if now.saturating_sub(self.decay_at) >= DECAY_WINDOW {
            self.max_interval = Duration::ZERO;
            self.decay_at = now;
        }
        let max_cap_duration = FRAME_DURATION * MAX_AUDIO_TARGET_FRAMES;
        if let Some(prev) = self.last_call {
            let interval = now.saturating_sub(prev).min(max_cap_duration);
            self.max_interval = self.max_interval.max(interval);
        }
        self.last_call = Some(now);

        self.deadline = now + FRAME_DURATION;
        let min_target = self.samples_per_gb_frame * PACING_TARGET_FRAMES;
        let max_target = self.samples_per_gb_frame * MAX_AUDIO_TARGET_FRAMES;
        let interval_samples =
            (self.max_interval.as_secs_f64() * f64::from(self.sample_rate)) as u32;
        let target = min_target
            .max(interval_samples + self.samples_per_gb_frame)
            .min(max_target);
        if audio_queued_frames >= target {
            return 0;
        }
        let deficit = target - audio_queued_frames;
        deficit
            .div_ceil(self.samples_per_gb_frame)
            .min(MAX_AUDIO_TARGET_FRAMES)
    }
}
