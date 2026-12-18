use crate::model::{CRAM_BYTES, PALETTE_RAM_BYTES};
use crate::video::Pixel;

const CRAM_INDEX_MASK: usize = CRAM_BYTES - 1;
const INDEX_REGISTER_MASK: u8 = 0x3F;
const INDEX_UNUSED_BIT: u8 = 0x40;
const INDEX_WRITABLE_MASK: u8 = 0xBF;
const AUTO_INCREMENT_BIT: u8 = 0x80;
const COLOR_MASK: u16 = 0x7FFF;
const COLOR_BYTES: usize = 2;
pub(super) const COLORS_PER_PALETTE: usize = 4;
const PALETTE_BYTES: usize = COLOR_BYTES * COLORS_PER_PALETTE;
const WHITE_LOW_BYTE: u8 = 0xFF;
const WHITE_HIGH_BYTE: u8 = 0x7F;
const BLOCKED_READ: u8 = 0xFF;

#[derive(Copy, Clone)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(super) struct ColorPalette {
    #[cfg_attr(feature = "save-state", serde(with = "serde_big_array::BigArray"))]
    data: [u8; CRAM_BYTES],
    index: u8,
    auto_increment: bool,
}

impl ColorPalette {
    pub(super) fn white() -> ColorPalette {
        let mut data = [WHITE_LOW_BYTE; CRAM_BYTES];
        for high in data.iter_mut().skip(1).step_by(COLOR_BYTES) {
            *high = WHITE_HIGH_BYTE;
        }
        ColorPalette {
            data,
            index: 0,
            auto_increment: false,
        }
    }

    pub(super) fn preloaded(palettes: &[[Pixel; COLORS_PER_PALETTE]]) -> ColorPalette {
        let mut palette = ColorPalette::white();
        palette.auto_increment = true;
        for color in palettes.iter().flatten() {
            for byte in color.to_le_bytes() {
                palette.write_data(false, byte);
            }
        }
        palette
    }

    #[cfg(feature = "save-state")]
    pub(super) fn is_valid(&self) -> bool {
        self.index <= INDEX_REGISTER_MASK
    }

    pub(super) fn black() -> ColorPalette {
        ColorPalette {
            data: [0; CRAM_BYTES],
            index: 0,
            auto_increment: false,
        }
    }

    pub(super) fn read_index(&self) -> u8 {
        let increment = if self.auto_increment {
            AUTO_INCREMENT_BIT
        } else {
            0
        };
        increment | INDEX_UNUSED_BIT | self.index
    }

    pub(super) fn write_index(&mut self, value: u8) {
        let value = value & INDEX_WRITABLE_MASK;
        self.auto_increment = (value & AUTO_INCREMENT_BIT) != 0;
        self.index = value & INDEX_REGISTER_MASK;
    }

    pub(super) fn read_data(&self, blocked: bool) -> u8 {
        if blocked {
            BLOCKED_READ
        } else {
            self.data[self.slot()]
        }
    }

    pub(super) fn write_data(&mut self, blocked: bool, value: u8) {
        if !blocked {
            let slot = self.slot();
            self.data[slot] = value;
        }
        if self.auto_increment {
            self.index = (self.index + 1) & INDEX_REGISTER_MASK;
        }
    }

    pub(super) fn color(&self, palette: u8, color: u8) -> Pixel {
        let base = usize::from(palette) * PALETTE_BYTES + usize::from(color) * COLOR_BYTES;
        let low = self.data[base & CRAM_INDEX_MASK];
        let high = self.data[(base + 1) & CRAM_INDEX_MASK];
        u16::from_le_bytes([low, high]) & COLOR_MASK
    }

    pub(super) fn bytes(&self) -> [u8; PALETTE_RAM_BYTES] {
        let mut bytes = [0; PALETTE_RAM_BYTES];
        for (target, source) in bytes.iter_mut().zip(self.data) {
            *target = source;
        }
        bytes
    }

    fn slot(&self) -> usize {
        usize::from(self.index) & CRAM_INDEX_MASK
    }
}
