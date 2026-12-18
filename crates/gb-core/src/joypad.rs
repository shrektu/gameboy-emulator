use bitflags::bitflags;

const P1_BOOT_SELECT: u8 = 0x30;
const P1_SELECT_MASK: u8 = 0x30;
const P1_SELECT_DPAD_BIT: u8 = 0x10;
const P1_SELECT_BUTTONS_BIT: u8 = 0x20;
const P1_UNUSED_BITS: u8 = 0xC0;
const P1_KEYS_MASK: u8 = 0x0F;
const BUTTONS_SHIFT: u8 = 4;

bitflags! {
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct Buttons: u8 {
        const RIGHT = 1 << 0;
        const LEFT = 1 << 1;
        const UP = 1 << 2;
        const DOWN = 1 << 3;
        const A = 1 << 4;
        const B = 1 << 5;
        const SELECT = 1 << 6;
        const START = 1 << 7;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Joypad {
    select: u8,
    #[cfg_attr(feature = "save-state", serde(with = "crate::state::bits"))]
    pressed: Buttons,
}

impl Joypad {
    pub(crate) fn new_dmg() -> Joypad {
        Joypad {
            select: P1_BOOT_SELECT,
            pressed: Buttons::empty(),
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self) -> bool {
        self.select & !P1_SELECT_MASK == 0
    }

    pub(crate) fn read_p1(&self) -> u8 {
        P1_UNUSED_BITS | self.select | self.input_lines()
    }

    pub(crate) fn write_p1(&mut self, value: u8) -> bool {
        let prev = self.input_lines();
        self.select = value & P1_SELECT_MASK;
        self.lines_fell_since(prev)
    }

    pub(crate) fn set_pressed(&mut self, pressed: Buttons) -> bool {
        let prev = self.input_lines();
        self.pressed = pressed;
        self.lines_fell_since(prev)
    }

    pub(crate) fn has_selected_held_button(&self) -> bool {
        self.input_lines() != P1_KEYS_MASK
    }

    fn input_lines(&self) -> u8 {
        let mut keys = P1_KEYS_MASK;
        if (self.select & P1_SELECT_DPAD_BIT) == 0 {
            keys &= !(self.pressed.bits() & P1_KEYS_MASK);
        }
        if (self.select & P1_SELECT_BUTTONS_BIT) == 0 {
            keys &= !((self.pressed.bits() >> BUTTONS_SHIFT) & P1_KEYS_MASK);
        }
        keys
    }

    fn lines_fell_since(&self, prev: u8) -> bool {
        (prev & !self.input_lines()) != 0
    }
}
