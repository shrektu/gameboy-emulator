use core::ops::{Deref, DerefMut};

use crate::audio::AudioSink;
use crate::bus::SystemBus;
use crate::cartridge::{Cartridge, CartridgeError, RtcState};
use crate::cpu::Cpu;
use crate::cpu::registers::Flags;
use crate::joypad::Buttons;
use crate::video::{Pixel, SCREEN_WIDTH, VideoSink};

const T_CYCLES_PER_FRAME: u32 = 70_224;

struct NoopVideoSink;

impl VideoSink for NoopVideoSink {
    fn line(&mut self, _y: u8, _pixels: &[Pixel; SCREEN_WIDTH]) {}
}

pub struct GameBoy<R, S> {
    cpu: Cpu,
    bus: SystemBus<R, S>,
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> GameBoy<R, S> {
    pub fn new(rom: R, ram: S, sample_rate: u32) -> Result<GameBoy<R, S>, CartridgeError> {
        let cartridge = Cartridge::new(rom, ram)?;
        let mut cpu = Cpu::new_dmg();
        if cartridge.header().header_checksum() == 0 {
            cpu.registers.f = Flags::ZERO;
        }
        Ok(GameBoy {
            cpu,
            bus: SystemBus::new(cartridge, sample_rate),
        })
    }

    pub fn step(&mut self) -> u32 {
        let start = self.bus.t_cycles();
        self.cpu.step(&mut self.bus);
        self.bus.t_cycles().wrapping_sub(start) as u32
    }

    pub fn run_frame<V: VideoSink, A: AudioSink>(&mut self, video: &mut V, audio: &mut A) -> u32 {
        self.run_frame_inner(Some(video), audio)
    }

    pub fn skip_frame<A: AudioSink>(&mut self, audio: &mut A) -> u32 {
        self.run_frame_inner(None::<&mut NoopVideoSink>, audio)
    }

    fn deliver_ready_line<V: VideoSink>(&mut self, video: Option<&mut V>) {
        if let Some((y, line)) = self.bus.take_ready_line()
            && let Some(sink) = video
        {
            sink.line(y, line);
        }
    }

    fn deliver_audio<A: AudioSink>(&mut self, audio: &mut A) {
        let samples = self.bus.take_audio_samples();
        if !samples.is_empty() {
            audio.samples(samples);
        }
    }

    fn run_frame_inner<V: VideoSink, A: AudioSink>(
        &mut self,
        mut video: Option<&mut V>,
        audio: &mut A,
    ) -> u32 {
        self.bus.set_ppu_render_enabled(video.is_some());
        self.bus.take_frame_finished();
        self.deliver_ready_line(video.as_deref_mut());
        let mut cycles: u32 = 0;
        loop {
            cycles = cycles.wrapping_add(self.step());
            self.bus.advance_apu();
            self.deliver_ready_line(video.as_deref_mut());
            self.deliver_audio(audio);
            if self.bus.is_lcd_on() {
                if self.bus.take_frame_finished() {
                    break;
                }
            } else if cycles >= T_CYCLES_PER_FRAME {
                break;
            }
        }
        self.bus.advance_apu();
        self.deliver_audio(audio);
        self.bus.set_ppu_render_enabled(true);
        cycles
    }

    pub fn take_serial_output(&mut self) -> Option<u8> {
        self.bus.take_serial_output()
    }

    pub fn cartridge_ram(&self) -> &[u8] {
        self.bus.cartridge_ram()
    }

    pub fn set_buttons(&mut self, pressed: Buttons) {
        self.bus.set_buttons(pressed);
    }

    pub fn rtc(&self) -> Option<RtcState> {
        self.bus.rtc()
    }

    pub fn set_rtc(&mut self, state: RtcState) {
        self.bus.set_rtc(state);
    }

    pub fn advance_rtc(&mut self, seconds: u64) {
        self.bus.advance_rtc(seconds);
    }
}
