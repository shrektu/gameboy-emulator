#![cfg_attr(not(test), no_std)]

mod apu;
pub mod audio;
mod bus;
mod cartridge;
mod cgb;
mod cpu;
mod debug;
mod dma;
mod hdma;
mod interrupts;
mod joypad;
mod machine;
mod model;
mod ppu;
mod serial;
mod timer;
pub mod video;

pub use cartridge::{CartridgeError, CartridgeHeader, RTC_REGISTER_COUNT, RtcState};
pub use debug::{CpuMode, CpuSnapshot, RunOutcome};
pub use joypad::Buttons;
pub use machine::GameBoy;
pub use model::{Model, PALETTE_RAM_BYTES};
