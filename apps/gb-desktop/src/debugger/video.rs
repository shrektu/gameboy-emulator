use gb_core::{Model, PALETTE_RAM_BYTES};

use crate::session::Machine;

pub(crate) const VRAM_BANK_COUNT: usize = 2;
pub(crate) const VRAM_BANK_BYTES: usize = 0x2000;

pub(crate) struct VideoSnapshot {
    pub(crate) model: Model,
    compatibility: bool,
    pub(crate) vram: [Vec<u8>; VRAM_BANK_COUNT],
    pub(crate) bg_palette: [u8; PALETTE_RAM_BYTES],
    pub(crate) obj_palette: [u8; PALETTE_RAM_BYTES],
}

fn read_bank(gb: &Machine, bank: u8) -> Vec<u8> {
    (0..VRAM_BANK_BYTES)
        .map(|offset| gb.vram_byte(bank, u16::try_from(offset).unwrap_or(u16::MAX)))
        .collect()
}

impl VideoSnapshot {
    pub(crate) fn capture(gb: &Machine) -> Self {
        Self {
            model: gb.model(),
            compatibility: gb.is_compatibility_mode(),
            vram: [read_bank(gb, 0), read_bank(gb, 1)],
            bg_palette: gb.background_palette_ram(),
            obj_palette: gb.object_palette_ram(),
        }
    }

    pub(crate) fn is_color(&self) -> bool {
        self.model == Model::Cgb && !self.compatibility
    }

    pub(crate) fn is_compatibility(&self) -> bool {
        self.compatibility
    }
}
