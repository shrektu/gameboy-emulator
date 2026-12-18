use super::{
    BASE_MODE3_DOTS, CYCLES_PER_LINE, MAX_OBJECTS_PER_LINE, MODE_DRAWING, OAM_SCAN_DOTS, Ppu,
    PpuState, TOTAL_LINES, VBLANK_LINE, VRAM_BANKS,
};

const MAX_MODE3_DOTS: u16 = CYCLES_PER_LINE - OAM_SCAN_DOTS;

pub(super) fn default_render_enabled() -> bool {
    true
}

impl PpuState {
    pub(crate) fn is_valid(&self, live: &PpuState) -> bool {
        self.has_live_configuration(live)
            && self.has_valid_position()
            && self.line_object_count <= MAX_OBJECTS_PER_LINE
            && self.ready_line.is_none_or(|y| y < VBLANK_LINE)
            && self.bg_palette.is_valid()
            && self.obj_palette.is_valid()
    }

    fn has_live_configuration(&self, live: &PpuState) -> bool {
        self.cgb_mode == live.cgb_mode
            && self.compat_mode == live.compat_mode
            && self.object_priority_by_x == live.object_priority_by_x
    }

    fn has_valid_position(&self) -> bool {
        usize::from(self.vram_bank) < VRAM_BANKS
            && (self.cgb_mode || self.vram_bank == 0)
            && self.ly < TOTAL_LINES
            && self.line_clock < CYCLES_PER_LINE
            && self.mode <= MODE_DRAWING
            && (BASE_MODE3_DOTS..=MAX_MODE3_DOTS).contains(&self.mode3_len)
    }
}

impl Ppu {
    pub(crate) fn state(&self) -> &PpuState {
        &self.state
    }

    pub(crate) fn restore(&mut self, state: PpuState) {
        self.state = state;
    }

    pub(crate) fn vram(&self) -> &[u8] {
        self.vram.as_flattened()
    }

    pub(crate) fn vram_mut(&mut self) -> &mut [u8] {
        self.vram.as_flattened_mut()
    }
}
