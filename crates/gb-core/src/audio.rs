pub const MIN_SAMPLE_RATE: u32 = 8_000;
pub const MAX_SAMPLE_RATE: u32 = 192_000;

pub trait AudioSink {
    fn samples(&mut self, frames: &[[i16; 2]]);
}

pub struct NullAudio;

impl AudioSink for NullAudio {
    fn samples(&mut self, _frames: &[[i16; 2]]) {}
}
