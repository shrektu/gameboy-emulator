use core::ops::{Deref, DerefMut};

use crate::audio::AudioSink;
use crate::bus::SystemBus;
use crate::cartridge::{Cartridge, CartridgeError, RtcState};
use crate::cpu::Cpu;
use crate::cpu::registers::Flags;
use crate::debug::{CpuSnapshot, RunOutcome};
use crate::joypad::Buttons;
use crate::model::{Model, PALETTE_RAM_BYTES};
use crate::video::{Pixel, SCREEN_WIDTH, VideoSink};

#[cfg(feature = "save-state")]
mod state;

const T_CYCLES_PER_FRAME: u32 = 70_224;

struct NoopVideoSink;

impl VideoSink for NoopVideoSink {
    fn line(&mut self, _y: u8, _pixels: &[Pixel; SCREEN_WIDTH]) {}
}

pub struct GameBoy<R, S> {
    cpu: Cpu,
    bus: SystemBus<R, S>,
    frame_cycles: u32,
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> GameBoy<R, S> {
    pub fn new(rom: R, ram: S, sample_rate: u32) -> Result<GameBoy<R, S>, CartridgeError> {
        let cartridge = Cartridge::new(rom, ram)?;
        let model = Model::from_header(cartridge.header());
        Ok(GameBoy::from_cartridge(cartridge, sample_rate, model))
    }

    pub fn with_model(
        rom: R,
        ram: S,
        sample_rate: u32,
        model: Model,
    ) -> Result<GameBoy<R, S>, CartridgeError> {
        let cartridge = Cartridge::new(rom, ram)?;
        Ok(GameBoy::from_cartridge(cartridge, sample_rate, model))
    }

    fn from_cartridge(cartridge: Cartridge<R, S>, sample_rate: u32, model: Model) -> GameBoy<R, S> {
        let spec = model.spec();
        let mut cpu = Cpu::new(spec, cartridge.header().supports_cgb());
        if spec.checksum_zero_clears_carries && cartridge.header().header_checksum() == 0 {
            cpu.registers.f = Flags::ZERO;
        }
        GameBoy {
            cpu,
            bus: SystemBus::new(cartridge, sample_rate, model),
            frame_cycles: 0,
        }
    }

    pub fn model(&self) -> Model {
        self.bus.model()
    }

    pub fn is_compatibility_mode(&self) -> bool {
        self.bus.is_compatibility_mode()
    }

    pub fn step(&mut self) -> u32 {
        let start = self.bus.t_cycles();
        self.bus.begin_step();
        if self.bus.is_stalled() {
            self.bus.step_stall();
        } else {
            self.cpu.step(&mut self.bus);
        }
        self.bus.advance_apu();
        self.bus.t_cycles().wrapping_sub(start) as u32
    }

    pub fn run_frame<V: VideoSink, A: AudioSink>(&mut self, video: &mut V, audio: &mut A) -> u32 {
        self.run_frame_inner(Some(video), audio, |_| false).cycles
    }

    pub fn skip_frame<A: AudioSink>(&mut self, audio: &mut A) -> u32 {
        self.run_frame_inner(None::<&mut NoopVideoSink>, audio, |_| false)
            .cycles
    }

    pub fn run_until<V: VideoSink, A: AudioSink, F: FnMut(CpuSnapshot) -> bool>(
        &mut self,
        video: &mut V,
        audio: &mut A,
        stop: F,
    ) -> RunOutcome {
        self.run_frame_inner(Some(video), audio, stop)
    }

    pub fn cpu_state(&self) -> CpuSnapshot {
        self.cpu.snapshot()
    }

    pub fn peek(&self, address: u16) -> u8 {
        self.bus.peek(address)
    }

    pub fn vram_byte(&self, bank: u8, offset: u16) -> u8 {
        self.bus.debug_vram(bank, offset)
    }

    pub fn background_palette_ram(&self) -> [u8; PALETTE_RAM_BYTES] {
        self.bus.debug_bg_palette()
    }

    pub fn object_palette_ram(&self) -> [u8; PALETTE_RAM_BYTES] {
        self.bus.debug_obj_palette()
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

    fn take_frame_end(&mut self) -> bool {
        let finished = if self.bus.is_lcd_on() {
            self.bus.take_frame_finished()
        } else {
            self.frame_cycles >= T_CYCLES_PER_FRAME
        };
        if finished {
            self.frame_cycles = 0;
        }
        finished
    }

    fn run_frame_inner<V: VideoSink, A: AudioSink, F: FnMut(CpuSnapshot) -> bool>(
        &mut self,
        mut video: Option<&mut V>,
        audio: &mut A,
        mut stop: F,
    ) -> RunOutcome {
        self.bus.set_ppu_render_enabled(video.is_some());
        self.bus.take_frame_finished();
        self.deliver_ready_line(video.as_deref_mut());
        let mut cycles: u32 = 0;
        let (frame_finished, stopped) = loop {
            let step_cycles = self.step();
            cycles = cycles.wrapping_add(step_cycles);
            self.frame_cycles = self.frame_cycles.wrapping_add(step_cycles);
            self.deliver_ready_line(video.as_deref_mut());
            self.deliver_audio(audio);
            let frame_finished = self.take_frame_end();
            let stopped = !self.bus.is_stalled() && stop(self.cpu_state());
            if frame_finished || stopped {
                break (frame_finished, stopped);
            }
        };
        self.deliver_audio(audio);
        self.bus.set_ppu_render_enabled(true);
        RunOutcome {
            cycles,
            frame_finished,
            stopped,
        }
    }

    pub fn set_link_attached(&mut self, attached: bool) {
        self.bus.set_link_attached(attached);
    }

    pub fn take_link_transfer(&mut self) -> Option<u8> {
        self.bus.take_link_transfer()
    }

    pub fn receive_link_transfer(&mut self, byte: u8) -> u8 {
        self.bus.receive_link_transfer(byte)
    }

    pub fn receive_link_answer(&mut self, byte: u8) {
        self.bus.receive_link_answer(byte);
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
