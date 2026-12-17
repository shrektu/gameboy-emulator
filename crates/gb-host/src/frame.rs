use std::ops::{Deref, DerefMut};

use gb_core::GameBoy;
use gb_core::audio::AudioSink;
use gb_core::video::{DMG_SHADES, Pixel, SCREEN_HEIGHT, SCREEN_WIDTH, VideoSink, to_rgba8888};

const RGBA_BYTES_PER_PIXEL: usize = 4;
const ROW_BYTE_LEN: usize = SCREEN_WIDTH * RGBA_BYTES_PER_PIXEL;
pub const FRAME_BYTE_LEN: usize = ROW_BYTE_LEN * SCREEN_HEIGHT;

pub struct RgbaVideoSink {
    pixels: Vec<u8>,
    delivered_any: bool,
}

impl RgbaVideoSink {
    pub fn new() -> Self {
        Self {
            pixels: vec![0; FRAME_BYTE_LEN],
            delivered_any: false,
        }
    }

    pub fn render_frame<R, S, A>(&mut self, gb: &mut GameBoy<R, S>, audio: &mut A) -> u32
    where
        R: Deref<Target = [u8]>,
        S: DerefMut<Target = [u8]>,
        A: AudioSink,
    {
        self.delivered_any = false;
        let cycles = gb.run_frame(self, audio);
        if !self.delivered_any {
            self.fill_white();
        }
        cycles
    }

    fn fill_white(&mut self) {
        self.pixels
            .as_chunks_mut::<RGBA_BYTES_PER_PIXEL>()
            .0
            .fill(to_rgba8888(DMG_SHADES[0]));
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

impl Default for RgbaVideoSink {
    fn default() -> Self {
        Self::new()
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
