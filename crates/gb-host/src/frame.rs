use std::ops::{Deref, DerefMut};

use gb_core::audio::AudioSink;
use gb_core::video::{DMG_SHADES, Pixel, SCREEN_HEIGHT, SCREEN_WIDTH, VideoSink, to_rgba8888};
use gb_core::{CpuSnapshot, GameBoy, RunOutcome};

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
        self.render_until(gb, audio, |_| false).cycles
    }

    pub fn render_until<R, S, A, F>(
        &mut self,
        gb: &mut GameBoy<R, S>,
        audio: &mut A,
        stop: F,
    ) -> RunOutcome
    where
        R: Deref<Target = [u8]>,
        S: DerefMut<Target = [u8]>,
        A: AudioSink,
        F: FnMut(CpuSnapshot) -> bool,
    {
        let outcome = gb.run_until(self, audio, stop);
        if outcome.frame_finished {
            if !self.delivered_any {
                self.fill_white();
            }
            self.delivered_any = false;
        }
        outcome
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

#[cfg(test)]
mod tests {
    use gb_core::audio::NullAudio;

    use super::*;
    use crate::test_rom::{RAM_SIZE_NONE, TYPE_ROM_ONLY, build_rom};

    const SAMPLE_RATE: u32 = 48_000;
    const ENTRY_POINT: usize = 0x0100;
    const FRAMES: usize = 4;
    const STEPS_PER_PIECE: u32 = 1_000;
    const LD_A_IMM: u8 = 0x3E;
    const LDH_ADDR_A: u8 = 0xE0;
    const XOR_A: u8 = 0xAF;
    const JR: u8 = 0x18;
    const JR_SELF_OFFSET: u8 = 0xFE;
    const BGP_LOW: u8 = 0x47;
    const LCDC_LOW: u8 = 0x40;
    const BGP_ALL_BLACK: u8 = 0xFF;

    type Machine = GameBoy<Vec<u8>, Vec<u8>>;

    fn machine(code: &[u8]) -> Machine {
        let mut rom = build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE);
        rom[ENTRY_POINT..ENTRY_POINT + code.len()].copy_from_slice(code);
        GameBoy::new(rom, Vec::new(), SAMPLE_RATE).expect("create gameboy")
    }

    fn render_in_pieces(sink: &mut RgbaVideoSink, gb: &mut Machine) {
        let mut pieces = 0;
        loop {
            let mut steps = 0;
            let outcome = sink.render_until(gb, &mut NullAudio, |_| {
                steps += 1;
                steps == STEPS_PER_PIECE
            });
            pieces += 1;
            if outcome.frame_finished {
                assert!(pieces > 1);
                return;
            }
        }
    }

    fn frames_whole(code: &[u8]) -> Vec<Vec<u8>> {
        let (mut gb, mut sink) = (machine(code), RgbaVideoSink::new());
        (0..FRAMES)
            .map(|_| {
                sink.render_frame(&mut gb, &mut NullAudio);
                sink.pixels().to_vec()
            })
            .collect()
    }

    fn frames_in_pieces(code: &[u8]) -> Vec<Vec<u8>> {
        let (mut gb, mut sink) = (machine(code), RgbaVideoSink::new());
        (0..FRAMES)
            .map(|_| {
                render_in_pieces(&mut sink, &mut gb);
                sink.pixels().to_vec()
            })
            .collect()
    }

    #[test]
    fn pieces_match_whole_frames_with_and_without_lines() {
        let lcd_on = [
            LD_A_IMM,
            BGP_ALL_BLACK,
            LDH_ADDR_A,
            BGP_LOW,
            JR,
            JR_SELF_OFFSET,
        ];
        let lcd_off = [
            LD_A_IMM,
            BGP_ALL_BLACK,
            LDH_ADDR_A,
            BGP_LOW,
            XOR_A,
            LDH_ADDR_A,
            LCDC_LOW,
            JR,
            JR_SELF_OFFSET,
        ];
        let on = frames_in_pieces(&lcd_on);
        assert_eq!(on, frames_whole(&lcd_on));
        let off = frames_in_pieces(&lcd_off);
        assert_eq!(off, frames_whole(&lcd_off));
        assert_ne!(on[FRAMES - 1], off[FRAMES - 1]);
    }
}
