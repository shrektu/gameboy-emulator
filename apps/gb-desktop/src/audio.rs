use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    Device, Error, ErrorKind, FromSample, OutputCallbackInfo, SampleFormat, SizedSample, Stream,
    StreamConfig, SupportedStreamConfig, SupportedStreamConfigRange,
};
use gb_core::audio::{MAX_SAMPLE_RATE, MIN_SAMPLE_RATE};
use rtrb::{Consumer, Producer, RingBuffer};

const RING_DURATION_MS: usize = 1_000;
const MS_PER_SEC: usize = 1_000;
const MIN_RING_FRAMES: usize = 1;
const PREFERRED_SAMPLE_RATE: u32 = 48_000;
const MONO_CHANNELS: usize = 1;
const STEREO_LEFT_CHANNEL: usize = 0;
const STEREO_RIGHT_CHANNEL: usize = 1;

#[derive(Debug)]
pub enum AudioError {
    NoDevice,
    Config(Error),
    UnsupportedFormat(SampleFormat),
    UnsupportedSampleRate(u32),
    BuildStream(Error),
    PlayStream(Error),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AudioError::NoDevice => write!(f, "no default output audio device"),
            AudioError::Config(err) => write!(f, "failed to get default output config: {err}"),
            AudioError::UnsupportedFormat(fmt) => write!(f, "unsupported sample format: {fmt}"),
            AudioError::UnsupportedSampleRate(rate) => {
                write!(f, "unsupported sample rate: {rate} Hz")
            }
            AudioError::BuildStream(err) => write!(f, "failed to build audio stream: {err}"),
            AudioError::PlayStream(err) => write!(f, "failed to start audio stream: {err}"),
        }
    }
}

#[derive(Clone)]
pub struct AudioFlags {
    muted: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    callback_frames: Arc<AtomicUsize>,
}

impl AudioFlags {
    fn new() -> Self {
        Self {
            muted: Arc::new(AtomicBool::new(false)),
            failed: Arc::new(AtomicBool::new(false)),
            callback_frames: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn fail(&self) {
        self.set_muted(true);
        self.failed.store(true, Ordering::Relaxed);
    }

    pub fn is_failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    pub fn callback_frames(&self) -> usize {
        self.callback_frames.load(Ordering::Relaxed)
    }

    fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    fn record_callback_frames(&self, frames: usize) {
        self.callback_frames.fetch_max(frames, Ordering::Relaxed);
    }
}

pub struct AudioOutput {
    _stream: Stream,
    sample_rate: u32,
    flags: AudioFlags,
}

impl AudioOutput {
    pub fn open() -> Result<(Self, Producer<[i16; 2]>), AudioError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(AudioError::NoDevice)?;
        let supported = select_output_config(&device)?;
        let sample_rate = supported.sample_rate();
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();

        let capacity =
            ((sample_rate as usize * RING_DURATION_MS) / MS_PER_SEC).max(MIN_RING_FRAMES);
        let (producer, consumer) = RingBuffer::new(capacity);
        let flags = AudioFlags::new();

        let stream = match sample_format {
            SampleFormat::I8 => build_stream::<i8>(&device, config, consumer, &flags),
            SampleFormat::I16 => build_stream::<i16>(&device, config, consumer, &flags),
            SampleFormat::I32 => build_stream::<i32>(&device, config, consumer, &flags),
            SampleFormat::I64 => build_stream::<i64>(&device, config, consumer, &flags),
            SampleFormat::U8 => build_stream::<u8>(&device, config, consumer, &flags),
            SampleFormat::U16 => build_stream::<u16>(&device, config, consumer, &flags),
            SampleFormat::U32 => build_stream::<u32>(&device, config, consumer, &flags),
            SampleFormat::U64 => build_stream::<u64>(&device, config, consumer, &flags),
            SampleFormat::F32 => build_stream::<f32>(&device, config, consumer, &flags),
            SampleFormat::F64 => build_stream::<f64>(&device, config, consumer, &flags),
            other => Err(AudioError::UnsupportedFormat(other)),
        }?;
        stream.play().map_err(AudioError::PlayStream)?;

        Ok((
            Self {
                _stream: stream,
                sample_rate,
                flags,
            },
            producer,
        ))
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn flags(&self) -> AudioFlags {
        self.flags.clone()
    }
}

fn is_supported_format(format: SampleFormat) -> bool {
    matches!(
        format,
        SampleFormat::I8
            | SampleFormat::I16
            | SampleFormat::I32
            | SampleFormat::I64
            | SampleFormat::U8
            | SampleFormat::U16
            | SampleFormat::U32
            | SampleFormat::U64
            | SampleFormat::F32
            | SampleFormat::F64
    )
}

fn pick_rate_from_ranges<'a>(
    ranges: impl Iterator<Item = &'a SupportedStreamConfigRange> + Clone,
) -> Option<SupportedStreamConfig> {
    if let Some(range) = ranges.clone().find(|range| {
        range.min_sample_rate() <= PREFERRED_SAMPLE_RATE
            && PREFERRED_SAMPLE_RATE <= range.max_sample_rate()
    }) {
        return Some((*range).with_sample_rate(PREFERRED_SAMPLE_RATE));
    }

    ranges
        .filter_map(|range| {
            let candidate = range.max_sample_rate().min(MAX_SAMPLE_RATE);
            (candidate >= range.min_sample_rate() && candidate >= MIN_SAMPLE_RATE)
                .then_some((candidate, range))
        })
        .max_by_key(|(rate, _)| *rate)
        .map(|(rate, range)| (*range).with_sample_rate(rate))
}

fn select_output_config(device: &Device) -> Result<SupportedStreamConfig, AudioError> {
    let default = device.default_output_config().map_err(AudioError::Config)?;
    let default_rate = default.sample_rate();
    if (MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&default_rate)
        && is_supported_format(default.sample_format())
    {
        return Ok(default);
    }

    let target_format = default.sample_format();
    let ranges: Vec<SupportedStreamConfigRange> = device
        .supported_output_configs()
        .map_err(AudioError::Config)?
        .filter(|range| is_supported_format(range.sample_format()))
        .collect();

    pick_rate_from_ranges(
        ranges
            .iter()
            .filter(|range| range.sample_format() == target_format),
    )
    .or_else(|| pick_rate_from_ranges(ranges.iter()))
    .ok_or(AudioError::UnsupportedSampleRate(default_rate))
}

fn build_stream<T>(
    device: &Device,
    config: StreamConfig,
    mut consumer: Consumer<[i16; 2]>,
    flags: &AudioFlags,
) -> Result<Stream, AudioError>
where
    T: SizedSample + FromSample<i16>,
{
    let channels = usize::from(config.channels);
    let data_flags = flags.clone();
    let error_flags = flags.clone();

    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &OutputCallbackInfo| {
                write_audio(data, channels, &mut consumer, &data_flags);
            },
            move |err: Error| {
                eprintln!("audio stream error: {err}");
                if !matches!(err.kind(), ErrorKind::DeviceChanged) {
                    error_flags.fail();
                }
            },
            None,
        )
        .map_err(AudioError::BuildStream)
}

fn write_audio<T>(
    output: &mut [T],
    channels: usize,
    consumer: &mut Consumer<[i16; 2]>,
    flags: &AudioFlags,
) where
    T: SizedSample + FromSample<i16>,
{
    if channels == 0 {
        return;
    }
    flags.record_callback_frames(output.len() / channels);
    if flags.is_muted() {
        while consumer.pop().is_ok() {}
        output.fill(T::EQUILIBRIUM);
        return;
    }

    for frame in output.chunks_mut(channels) {
        match consumer.pop() {
            Ok([left, right]) => write_frame(frame, left, right),
            Err(_) => frame.fill(T::EQUILIBRIUM),
        }
    }
}

fn write_frame<T>(frame: &mut [T], left: i16, right: i16)
where
    T: SizedSample + FromSample<i16>,
{
    if frame.len() == MONO_CHANNELS {
        let mono = ((i32::from(left) + i32::from(right)) / 2) as i16;
        frame[STEREO_LEFT_CHANNEL] = T::from_sample(mono);
        return;
    }
    frame.fill(T::EQUILIBRIUM);
    frame[STEREO_LEFT_CHANNEL] = T::from_sample(left);
    frame[STEREO_RIGHT_CHANNEL] = T::from_sample(right);
}
