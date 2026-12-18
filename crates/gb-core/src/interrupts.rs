use bitflags::bitflags;

const INTERRUPT_MASK: u8 = 0x1F;
const IF_UNUSED_BITS: u8 = 0xE0;
const DMG_IF: u8 = 0xE1;
const DMG_IE: u8 = 0x00;

bitflags! {
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Interrupt: u8 {
        const VBLANK = 0x01;
        const STAT = 0x02;
        const TIMER = 0x04;
        const SERIAL = 0x08;
        const JOYPAD = 0x10;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct InterruptController {
    if_reg: u8,
    ie_reg: u8,
}

impl InterruptController {
    pub(crate) fn new_dmg() -> InterruptController {
        InterruptController {
            if_reg: DMG_IF,
            ie_reg: DMG_IE,
        }
    }

    pub(crate) fn request(&mut self, interrupt: Interrupt) {
        self.if_reg |= interrupt.bits();
    }

    pub(crate) fn pending(&self) -> u8 {
        self.ie_reg & self.if_reg & INTERRUPT_MASK
    }

    pub(crate) fn acknowledge(&mut self, mask: u8) {
        self.if_reg &= !(mask & INTERRUPT_MASK);
    }

    pub(crate) fn read_if(&self) -> u8 {
        self.if_reg | IF_UNUSED_BITS
    }

    pub(crate) fn write_if(&mut self, value: u8) {
        self.if_reg = value & INTERRUPT_MASK;
    }

    pub(crate) fn read_ie(&self) -> u8 {
        self.ie_reg
    }

    pub(crate) fn write_ie(&mut self, value: u8) {
        self.ie_reg = value;
    }
}
