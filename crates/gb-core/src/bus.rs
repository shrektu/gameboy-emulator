use core::ops::{Deref, DerefMut};

use crate::apu::Apu;
use crate::cartridge::{Cartridge, RAM_END, RAM_START, ROM_END, RtcState};
use crate::cgb::CgbRegisters;
use crate::cpu::Bus;
use crate::dma::Dma;
use crate::hdma::{Hdma, REG_HDMA1, REG_HDMA5};
use crate::interrupts::{Interrupt, InterruptController};
use crate::joypad::{Buttons, Joypad};
use crate::model::{ColorMode, Model, PALETTE_RAM_BYTES, WRAM_BANKS};
use crate::ppu::Ppu;
use crate::serial::Serial;
use crate::timer::Timer;
use crate::video::{Pixel, SCREEN_WIDTH};

const WRAM_BANK_SIZE: usize = 4 * 1024;
const WRAM_SIZE: usize = WRAM_BANK_SIZE * WRAM_BANKS;
const WRAM_BANK_MASK: u8 = (WRAM_BANKS - 1) as u8;
const DEFAULT_WRAM_BANK: u8 = 1;
const HRAM_SIZE: usize = 127;
const CPU_CLOCKS_PER_M_CYCLE: u8 = 4;
const SPEED_SWITCH_PAUSE_M_CYCLES: u32 = 0x8000;
const OPEN_BUS: u8 = 0xFF;
const UNUSABLE_OAM_VALUE: u8 = 0x00;

const VRAM_START: u16 = 0x8000;
const VRAM_END: u16 = 0x9FFF;
const WRAM_START: u16 = 0xC000;
const WRAM_END: u16 = 0xDFFF;
const ECHO_START: u16 = 0xE000;
const ECHO_END: u16 = 0xFDFF;
const OAM_START: u16 = 0xFE00;
const OAM_END: u16 = 0xFE9F;
const UNUSABLE_START: u16 = 0xFEA0;
const UNUSABLE_END: u16 = 0xFEFF;
const JOYPAD_P1: u16 = 0xFF00;
const SERIAL_SB: u16 = 0xFF01;
const SERIAL_SC: u16 = 0xFF02;
const TIMER_DIV: u16 = 0xFF04;
const TIMER_TIMA: u16 = 0xFF05;
const TIMER_TMA: u16 = 0xFF06;
const TIMER_TAC: u16 = 0xFF07;
const REG_IF: u16 = 0xFF0F;
const APU_START: u16 = 0xFF10;
const APU_END: u16 = 0xFF3F;
const PPU_START: u16 = 0xFF40;
const DMA_REG: u16 = 0xFF46;
const PPU_END: u16 = 0xFF4B;
const REG_VBK: u16 = 0xFF4F;
const PCM_START: u16 = 0xFF76;
const PCM_END: u16 = 0xFF77;
const CGB_PPU_START: u16 = 0xFF68;
const CGB_PPU_END: u16 = 0xFF6C;
const HDMA_UNITS_PER_BYTE: u8 = 2;
const HRAM_START: u16 = 0xFF80;
const HRAM_END: u16 = 0xFFFE;
const REG_IE: u16 = 0xFFFF;

#[cfg(feature = "save-state")]
mod state;
#[cfg(feature = "save-state")]
pub(crate) use state::FIXED_BULK_BYTES;

pub(crate) struct SystemBus<R, S> {
    cartridge: Cartridge<R, S>,
    wram: [u8; WRAM_SIZE],
    hram: [u8; HRAM_SIZE],
    interrupts: InterruptController,
    timer: Timer,
    serial: Serial,
    ppu: Ppu,
    apu: Apu,
    dma: Dma,
    joypad: Joypad,
    cgb: CgbRegisters,
    hdma: Hdma,
    model: Model,
    color_mode: ColorMode,
    cpu_halted: bool,
    stall_m_cycles: u32,
    t_cycles: u64,
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> SystemBus<R, S> {
    pub(crate) fn new(
        cartridge: Cartridge<R, S>,
        sample_rate: u32,
        model: Model,
    ) -> SystemBus<R, S> {
        let color_mode = model.color_mode(cartridge.header());
        let spec = model.spec();
        let compatibility = color_mode == ColorMode::Compatibility;
        let serial_spec = if compatibility {
            Model::Dmg.spec()
        } else {
            spec
        };
        SystemBus {
            cartridge,
            wram: [0; WRAM_SIZE],
            hram: [0; HRAM_SIZE],
            interrupts: InterruptController::new_dmg(),
            timer: Timer::new(spec.timer_counter),
            serial: Serial::new(serial_spec.serial_control, serial_spec.serial_fast_clock),
            ppu: Ppu::new(color_mode),
            apu: Apu::new(sample_rate, spec.sound),
            dma: Dma::new(spec.dma_register),
            joypad: Joypad::new_dmg(),
            cgb: CgbRegisters::new(compatibility),
            hdma: Hdma::new(),
            model,
            color_mode,
            cpu_halted: false,
            stall_m_cycles: 0,
            t_cycles: 0,
        }
    }

    pub(crate) fn advance_apu(&mut self) {
        self.apu.advance_to(self.t_cycles);
    }

    pub(crate) fn take_audio_samples(&mut self) -> &[[i16; 2]] {
        self.apu.take_samples()
    }

    pub(crate) fn model(&self) -> Model {
        self.model
    }

    pub(crate) fn is_compatibility_mode(&self) -> bool {
        self.color_mode == ColorMode::Compatibility
    }

    pub(crate) fn debug_vram(&self, bank: u8, offset: u16) -> u8 {
        self.ppu.debug_vram(bank, offset)
    }

    pub(crate) fn debug_bg_palette(&self) -> [u8; PALETTE_RAM_BYTES] {
        self.ppu.debug_bg_palette()
    }

    pub(crate) fn debug_obj_palette(&self) -> [u8; PALETTE_RAM_BYTES] {
        self.ppu.debug_obj_palette()
    }

    pub(crate) fn t_cycles(&self) -> u64 {
        self.t_cycles
    }

    pub(crate) fn set_link_attached(&mut self, attached: bool) {
        self.serial.set_link_attached(attached);
    }

    pub(crate) fn take_link_transfer(&mut self) -> Option<u8> {
        self.serial.take_link_transfer()
    }

    pub(crate) fn receive_link_transfer(&mut self, byte: u8) -> u8 {
        let received = self.serial.receive_link_transfer(byte);
        if received.interrupt {
            self.interrupts.request(Interrupt::SERIAL);
        }
        received.reply
    }

    pub(crate) fn receive_link_answer(&mut self, byte: u8) {
        self.serial.receive_link_answer(byte);
    }

    pub(crate) fn take_serial_output(&mut self) -> Option<u8> {
        self.serial.take_output()
    }

    pub(crate) fn cartridge_ram(&self) -> &[u8] {
        self.cartridge.ram()
    }

    pub(crate) fn rtc(&self) -> Option<RtcState> {
        self.cartridge.rtc_state()
    }

    pub(crate) fn set_rtc(&mut self, state: RtcState) {
        self.cartridge.set_rtc_state(state);
    }

    pub(crate) fn advance_rtc(&mut self, seconds: u64) {
        self.cartridge.advance_rtc(seconds);
    }

    pub(crate) fn set_buttons(&mut self, pressed: Buttons) {
        if self.joypad.set_pressed(pressed) {
            self.interrupts.request(Interrupt::JOYPAD);
        }
    }

    pub(crate) fn set_ppu_render_enabled(&mut self, enabled: bool) {
        self.ppu.set_render_enabled(enabled);
    }

    pub(crate) fn is_lcd_on(&self) -> bool {
        self.ppu.is_lcd_on()
    }

    pub(crate) fn take_frame_finished(&mut self) -> bool {
        self.ppu.take_frame_finished()
    }

    pub(crate) fn take_ready_line(&mut self) -> Option<(u8, &[Pixel; SCREEN_WIDTH])> {
        self.ppu.take_ready_line()
    }

    fn read_dma_source(&self, address: u16) -> u8 {
        match address {
            0x0000..=ROM_END | RAM_START..=RAM_END => self.cartridge.read(address),
            VRAM_START..=VRAM_END => self.ppu.read_vram_unblocked(address - VRAM_START),
            WRAM_START..=WRAM_END => self.wram[self.wram_index(address - WRAM_START)],
            ECHO_START..=u16::MAX => self.wram[self.wram_index(address - ECHO_START)],
        }
    }

    fn wram_bank(&self) -> usize {
        usize::from((self.cgb.wram_bank() & WRAM_BANK_MASK).max(DEFAULT_WRAM_BANK))
    }

    fn wram_index(&self, offset: u16) -> usize {
        let offset = usize::from(offset);
        if offset < WRAM_BANK_SIZE {
            offset
        } else {
            self.wram_bank() * WRAM_BANK_SIZE + offset - WRAM_BANK_SIZE
        }
    }

    fn step_oam_dma(&mut self) {
        if let Some((source_address, index)) = self.dma.next_transfer() {
            let byte = self.read_dma_source(source_address);
            self.ppu.write_oam_dma(u16::from(index), byte);
        }
    }

    fn advance_fixed_clock(&mut self, units: u8) {
        self.t_cycles = self.t_cycles.wrapping_add(u64::from(units));
        self.cartridge.tick(u32::from(units));
    }

    fn step_cpu_clocked_peripherals(&mut self) {
        let timer_events = self.timer.tick();
        if timer_events.timer_interrupt {
            self.interrupts.request(Interrupt::TIMER);
        }
        self.apu.release_deferred_frame_step(self.t_cycles);
        if timer_events.div_apu {
            self.clock_frame_sequencer();
        }
        if self.serial.tick(CPU_CLOCKS_PER_M_CYCLE) {
            self.interrupts.request(Interrupt::SERIAL);
        }
    }

    fn step_ppu(&mut self, units: u8) {
        let ppu_events = self.ppu.tick(units);
        if ppu_events.vblank {
            self.interrupts.request(Interrupt::VBLANK);
        }
        if ppu_events.stat {
            self.interrupts.request(Interrupt::STAT);
        }
        if ppu_events.hblank && !self.cpu_halted && self.stall_m_cycles == 0 {
            self.hdma.hblank_started();
        }
    }

    fn tick_m_cycle(&mut self) {
        let units = self.cgb.units_per_m_cycle();
        self.step_oam_dma();
        self.advance_fixed_clock(units);
        self.step_cpu_clocked_peripherals();
        self.step_ppu(units);
    }

    pub(crate) fn is_stalled(&self) -> bool {
        self.stall_m_cycles > 0 || self.hdma.is_busy()
    }

    pub(crate) fn begin_step(&mut self) {
        self.hdma.start_pending_block();
    }

    pub(crate) fn step_stall(&mut self) {
        if self.hdma.is_busy() {
            self.step_dma_stall();
        } else {
            self.tick_m_cycle();
        }
        self.stall_m_cycles = self.stall_m_cycles.saturating_sub(1);
    }

    fn step_dma_stall(&mut self) {
        self.tick_m_cycle();
        if self.hdma.consume_handshake() {
            return;
        }
        for _ in 0..self.cgb.units_per_m_cycle() / HDMA_UNITS_PER_BYTE {
            self.copy_hdma_byte();
        }
    }

    fn copy_hdma_byte(&mut self) {
        if let Some(transfer) = self.hdma.next_transfer() {
            let byte = self.read_hdma_source(transfer.source);
            self.ppu.write_vram(transfer.destination, byte);
        }
    }

    fn read_hdma_source(&self, address: u16) -> u8 {
        match address {
            0x0000..=ROM_END | RAM_START..=RAM_END => self.cartridge.read(address),
            WRAM_START..=WRAM_END => self.wram[self.wram_index(address - WRAM_START)],
            _ => OPEN_BUS,
        }
    }

    fn perform_speed_switch(&mut self) {
        if self.timer.clear_high_counter_bits() {
            self.apu.step_frame_sequencer(self.t_cycles);
        }
        self.tick_m_cycle();
        self.cgb.complete_speed_switch();
        let double_speed = self.cgb.is_double_speed();
        if double_speed {
            self.apu.toggle_frame_sequencer_lag();
        }
        self.timer.clear_low_counter_bits();
        self.timer.set_double_speed(double_speed);
        self.stall_m_cycles = SPEED_SWITCH_PAUSE_M_CYCLES;
    }

    fn reset_div(&mut self) {
        if self.timer.write_div() {
            self.clock_frame_sequencer();
        }
    }

    fn clock_frame_sequencer(&mut self) {
        self.apu
            .clock_frame_sequencer(self.t_cycles, self.cgb.is_double_speed());
    }

    fn read_model_register(&self, address: u16) -> u8 {
        if !self.model.is_cgb() {
            return OPEN_BUS;
        }
        match address {
            REG_VBK => self.ppu.read_vram_bank(),
            REG_HDMA1..=REG_HDMA5 if self.color_mode == ColorMode::Color => self.hdma.read(address),
            CGB_PPU_START..=CGB_PPU_END => self.ppu.read_cgb_register(address),
            PCM_START..=PCM_END => self.apu.peek(address),
            _ => self.cgb.read(address),
        }
    }

    fn write_model_register(&mut self, address: u16, value: u8) {
        if !self.model.is_cgb() {
            return;
        }
        match address {
            REG_VBK => self.ppu.write_vram_bank(value),
            REG_HDMA1..=REG_HDMA5 if self.color_mode == ColorMode::Color => {
                self.hdma.write(address, value, self.ppu.is_hblank());
            }
            CGB_PPU_START..=CGB_PPU_END => self.ppu.write_cgb_register(address, value),
            _ => self.cgb.write(address, value),
        }
    }

    pub(crate) fn peek(&self, address: u16) -> u8 {
        match address {
            VRAM_START..=VRAM_END => self.ppu.read_vram_unblocked(address - VRAM_START),
            OAM_START..=OAM_END => self.ppu.read_oam_unblocked(address - OAM_START),
            _ => self.read_mapped(address),
        }
    }

    fn read_mapped(&self, address: u16) -> u8 {
        match address {
            0x0000..=ROM_END | RAM_START..=RAM_END => self.cartridge.read(address),
            WRAM_START..=WRAM_END => self.wram[self.wram_index(address - WRAM_START)],
            ECHO_START..=ECHO_END => self.wram[self.wram_index(address - ECHO_START)],
            UNUSABLE_START..=UNUSABLE_END => UNUSABLE_OAM_VALUE,
            JOYPAD_P1 => self.joypad.read_p1(),
            SERIAL_SB => self.serial.read_sb(),
            SERIAL_SC => self.serial.read_sc(),
            TIMER_DIV => self.timer.read_div(),
            TIMER_TIMA => self.timer.read_tima(),
            TIMER_TMA => self.timer.read_tma(),
            TIMER_TAC => self.timer.read_tac(),
            REG_IF => self.interrupts.read_if(),
            APU_START..=APU_END => self.apu.peek(address),
            DMA_REG => self.dma.read(),
            PPU_START..=PPU_END => self.ppu.read_register(address),
            HRAM_START..=HRAM_END => self.hram[usize::from(address - HRAM_START)],
            REG_IE => self.interrupts.read_ie(),
            _ => self.read_model_register(address),
        }
    }
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> Bus for SystemBus<R, S> {
    fn read(&mut self, address: u16) -> u8 {
        self.tick_m_cycle();
        match address {
            VRAM_START..=VRAM_END => self.ppu.read_vram(address - VRAM_START),
            OAM_START..=OAM_END => {
                if self.dma.is_active() {
                    OPEN_BUS
                } else {
                    self.ppu.read_oam(address - OAM_START)
                }
            }
            APU_START..=APU_END => self.apu.read(address, self.t_cycles),
            PCM_START..=PCM_END if self.model.is_cgb() => self.apu.read(address, self.t_cycles),
            _ => self.read_mapped(address),
        }
    }

    fn write(&mut self, address: u16, value: u8) {
        self.tick_m_cycle();
        match address {
            0x0000..=ROM_END | RAM_START..=RAM_END => self.cartridge.write(address, value),
            VRAM_START..=VRAM_END => self.ppu.write_vram(address - VRAM_START, value),
            WRAM_START..=WRAM_END => {
                let index = self.wram_index(address - WRAM_START);
                self.wram[index] = value;
            }
            ECHO_START..=ECHO_END => {
                let index = self.wram_index(address - ECHO_START);
                self.wram[index] = value;
            }
            OAM_START..=OAM_END => {
                if !self.dma.is_active() {
                    self.ppu.write_oam(address - OAM_START, value);
                }
            }
            UNUSABLE_START..=UNUSABLE_END => {}
            JOYPAD_P1 => {
                if self.joypad.write_p1(value) {
                    self.interrupts.request(Interrupt::JOYPAD);
                }
            }
            SERIAL_SB => self.serial.write_sb(value),
            SERIAL_SC => self.serial.write_sc(value),
            TIMER_DIV => self.reset_div(),
            TIMER_TIMA => self.timer.write_tima(value),
            TIMER_TMA => self.timer.write_tma(value),
            TIMER_TAC => self.timer.write_tac(value),
            REG_IF => self.interrupts.write_if(value),
            APU_START..=APU_END => self.apu.write(address, value, self.t_cycles),
            DMA_REG => self.dma.write(value),
            PPU_START..=PPU_END => {
                if self.ppu.write_register(address, value) {
                    self.interrupts.request(Interrupt::STAT);
                }
            }
            HRAM_START..=HRAM_END => self.hram[usize::from(address - HRAM_START)] = value,
            REG_IE => self.interrupts.write_ie(value),
            _ => self.write_model_register(address, value),
        }
    }

    fn idle(&mut self) {
        self.tick_m_cycle();
    }

    fn switch_speed(&mut self) -> bool {
        let allowed = self.model.is_cgb()
            && !self.joypad.has_selected_held_button()
            && self.cgb.is_switch_armed();
        if allowed {
            self.perform_speed_switch();
        }
        allowed
    }

    fn set_halted(&mut self, halted: bool) {
        self.cpu_halted = halted;
    }

    fn pending_interrupts(&self) -> u8 {
        self.interrupts.pending()
    }

    fn acknowledge_interrupt(&mut self, mask: u8) {
        self.interrupts.acknowledge(mask);
    }
}
