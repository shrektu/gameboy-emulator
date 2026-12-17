use core::ops::{Deref, DerefMut};

use crate::apu::Apu;
use crate::cartridge::{Cartridge, RAM_END, RAM_START, ROM_END, RtcState};
use crate::cpu::Bus;
use crate::dma::Dma;
use crate::interrupts::{Interrupt, InterruptController};
use crate::joypad::{Buttons, Joypad};
use crate::ppu::Ppu;
use crate::serial::Serial;
use crate::timer::Timer;
use crate::video::{Pixel, SCREEN_WIDTH};

const WRAM_SIZE: usize = 8 * 1024;
const HRAM_SIZE: usize = 127;
const T_CYCLES_PER_M_CYCLE: u8 = 4;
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
const HRAM_START: u16 = 0xFF80;
const HRAM_END: u16 = 0xFFFE;
const REG_IE: u16 = 0xFFFF;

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
    t_cycles: u64,
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> SystemBus<R, S> {
    pub(crate) fn new(cartridge: Cartridge<R, S>, sample_rate: u32) -> SystemBus<R, S> {
        SystemBus {
            cartridge,
            wram: [0; WRAM_SIZE],
            hram: [0; HRAM_SIZE],
            interrupts: InterruptController::new_dmg(),
            timer: Timer::new_dmg(),
            serial: Serial::new(),
            ppu: Ppu::new_dmg(),
            apu: Apu::new_dmg(sample_rate),
            dma: Dma::new(),
            joypad: Joypad::new_dmg(),
            t_cycles: 0,
        }
    }

    pub(crate) fn advance_apu(&mut self) {
        self.apu.advance_to(self.t_cycles);
    }

    pub(crate) fn take_audio_samples(&mut self) -> &[[i16; 2]] {
        self.apu.take_samples()
    }

    pub(crate) fn t_cycles(&self) -> u64 {
        self.t_cycles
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
            WRAM_START..=WRAM_END => self.wram[usize::from(address - WRAM_START)],
            ECHO_START..=u16::MAX => self.wram[usize::from(address - ECHO_START)],
        }
    }

    fn tick_m_cycle(&mut self) {
        if let Some((source_address, index)) = self.dma.next_transfer() {
            let byte = self.read_dma_source(source_address);
            self.ppu.write_oam_dma(u16::from(index), byte);
        }
        self.t_cycles = self.t_cycles.wrapping_add(u64::from(T_CYCLES_PER_M_CYCLE));
        self.cartridge.tick(u32::from(T_CYCLES_PER_M_CYCLE));
        let timer_events = self.timer.tick();
        if timer_events.timer_interrupt {
            self.interrupts.request(Interrupt::TIMER);
        }
        if timer_events.div_apu {
            self.apu.step_frame_sequencer(self.t_cycles);
        }
        if self.serial.tick(T_CYCLES_PER_M_CYCLE) {
            self.interrupts.request(Interrupt::SERIAL);
        }
        let ppu_events = self.ppu.tick(T_CYCLES_PER_M_CYCLE);
        if ppu_events.vblank {
            self.interrupts.request(Interrupt::VBLANK);
        }
        if ppu_events.stat {
            self.interrupts.request(Interrupt::STAT);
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
            WRAM_START..=WRAM_END => self.wram[usize::from(address - WRAM_START)],
            ECHO_START..=ECHO_END => self.wram[usize::from(address - ECHO_START)],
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
            _ => OPEN_BUS,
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
            _ => self.read_mapped(address),
        }
    }

    fn write(&mut self, address: u16, value: u8) {
        self.tick_m_cycle();
        match address {
            0x0000..=ROM_END | RAM_START..=RAM_END => self.cartridge.write(address, value),
            VRAM_START..=VRAM_END => self.ppu.write_vram(address - VRAM_START, value),
            WRAM_START..=WRAM_END => self.wram[usize::from(address - WRAM_START)] = value,
            ECHO_START..=ECHO_END => self.wram[usize::from(address - ECHO_START)] = value,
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
            TIMER_DIV => {
                if self.timer.write_div() {
                    self.apu.step_frame_sequencer(self.t_cycles);
                }
            }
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
            _ => {}
        }
    }

    fn idle(&mut self) {
        self.tick_m_cycle();
    }

    fn pending_interrupts(&self) -> u8 {
        self.interrupts.pending()
    }

    fn acknowledge_interrupt(&mut self, mask: u8) {
        self.interrupts.acknowledge(mask);
    }
}
