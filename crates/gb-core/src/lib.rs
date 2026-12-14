#![cfg_attr(not(test), no_std)]

mod bus;
mod cartridge;
mod cpu;
mod interrupts;
mod machine;
mod ppu;
mod serial;
mod timer;

pub use cartridge::{CartridgeError, CartridgeHeader};
pub use machine::GameBoy;
