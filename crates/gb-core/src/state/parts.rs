use crate::apu::Apu;
use crate::cartridge::Mapper;
use crate::cgb::CgbRegisters;
use crate::cpu::Cpu;
use crate::dma::Dma;
use crate::hdma::Hdma;
use crate::interrupts::InterruptController;
use crate::joypad::Joypad;
use crate::ppu::PpuState;
use crate::serial::Serial;
use crate::timer::Timer;

macro_rules! bus_parts {
    ($($field:ident: $kind:ty),* $(,)?) => {
        #[derive(serde::Serialize)]
        pub(crate) struct BusPartsRef<'a> {
            $(pub(crate) $field: &'a $kind),*
        }

        #[derive(serde::Deserialize)]
        pub(crate) struct BusParts {
            $(pub(crate) $field: $kind),*
        }
    };
}

bus_parts! {
    interrupts: InterruptController,
    timer: Timer,
    serial: Serial,
    ppu: PpuState,
    apu: Apu,
    dma: Dma,
    joypad: Joypad,
    cgb: CgbRegisters,
    hdma: Hdma,
    mapper: Mapper,
    cpu_halted: bool,
    stall_m_cycles: u32,
    t_cycles: u64,
}

#[derive(serde::Serialize)]
pub(crate) struct PartsRef<'a> {
    pub(crate) cpu: &'a Cpu,
    pub(crate) frame_cycles: &'a u32,
    pub(crate) bus: BusPartsRef<'a>,
}

#[derive(serde::Deserialize)]
pub(crate) struct Parts {
    pub(crate) cpu: Cpu,
    pub(crate) frame_cycles: u32,
    pub(crate) bus: BusParts,
}
