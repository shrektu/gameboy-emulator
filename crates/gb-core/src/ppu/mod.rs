mod compat_palettes;
mod palette;
mod render;
mod render_cgb;

use crate::model::{ColorMode, PALETTE_RAM_BYTES, VRAM_BANKS};
use crate::video::{DMG_SHADES, Pixel, SCREEN_WIDTH};
use compat_palettes::DEFAULT_COMPAT_PALETTES;
use palette::ColorPalette;

const VRAM_SIZE: usize = 8 * 1024;
const VRAM_BANK_MASK: u8 = (VRAM_BANKS - 1) as u8;
const VRAM_BANK_UNUSED_BITS: u8 = 0xFE;
const RENDER_VRAM_BANK: usize = 0;
const OPRI_UNUSED_BITS: u8 = 0xFE;
const OAM_ENTRIES: usize = 40;
const OAM_ENTRY_BYTES: usize = 4;
const OAM_SIZE: usize = OAM_ENTRIES * OAM_ENTRY_BYTES;
const MAX_OBJECTS_PER_LINE: usize = 10;

const DMG_LCDC: u8 = 0x91;
const DMG_BGP: u8 = 0xFC;
const LCDC_ENABLE_BIT: u8 = 0x80;
const LCDC_WINDOW_MAP_BIT: u8 = 0x40;
const LCDC_WINDOW_ENABLE_BIT: u8 = 0x20;
const LCDC_TILE_DATA_BIT: u8 = 0x10;
const LCDC_BG_MAP_BIT: u8 = 0x08;
const LCDC_OBJ_SIZE_BIT: u8 = 0x04;
const LCDC_OBJ_ENABLE_BIT: u8 = 0x02;
const LCDC_BG_ENABLE_BIT: u8 = 0x01;

const STAT_UNUSED_BIT: u8 = 0x80;
const STAT_LYC_INT_BIT: u8 = 0x40;
const STAT_MODE2_INT_BIT: u8 = 0x20;
const STAT_MODE1_INT_BIT: u8 = 0x10;
const STAT_MODE0_INT_BIT: u8 = 0x08;
const STAT_LYC_FLAG_BIT: u8 = 0x04;
const STAT_WRITABLE_MASK: u8 = 0x78;
const STAT_MODE_MASK: u8 = 0x03;

const MODE_HBLANK: u8 = 0;
const MODE_VBLANK: u8 = 1;
const MODE_OAM_SCAN: u8 = 2;
const MODE_DRAWING: u8 = 3;

const TILE_SIZE: u8 = 8;
const OBJ_Y_OFFSET: u8 = 16;
const OBJ_HEIGHT_8: u8 = 8;
const OBJ_HEIGHT_16: u8 = 16;

const CYCLES_PER_LINE: u16 = 456;
const OAM_SCAN_DOTS: u16 = 80;
const BASE_MODE3_DOTS: u16 = 172;
const WINDOW_PENALTY_DOTS: u16 = 6;
const OBJ_BASE_PENALTY_DOTS: u16 = 6;
const OBJ_MAX_TILE_PENALTY_DOTS: u16 = 5;
const MAX_WX_FOR_WINDOW: u8 = 166;
const MAX_OBJ_X_FOR_PENALTY: u8 = 168;
const LINE_153_LY_RESET_DOT: u16 = 4;
const LY_EARLY_INCREMENT_DOT: u16 = CYCLES_PER_LINE - 4;
const VBLANK_LINE: u8 = 144;
const LINE_153: u8 = 153;
const TOTAL_LINES: u8 = 154;
const OPEN_BUS: u8 = 0xFF;

const REG_LCDC: u16 = 0xFF40;
const REG_STAT: u16 = 0xFF41;
const REG_SCY: u16 = 0xFF42;
const REG_SCX: u16 = 0xFF43;
const REG_LY: u16 = 0xFF44;
const REG_LYC: u16 = 0xFF45;
const REG_BGP: u16 = 0xFF47;
const REG_OBP0: u16 = 0xFF48;
const REG_OBP1: u16 = 0xFF49;
const REG_WY: u16 = 0xFF4A;
const REG_WX: u16 = 0xFF4B;
const REG_BCPS: u16 = 0xFF68;
const REG_BCPD: u16 = 0xFF69;
const REG_OCPS: u16 = 0xFF6A;
const REG_OCPD: u16 = 0xFF6B;
const REG_OPRI: u16 = 0xFF6C;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PpuEvents {
    pub(crate) vblank: bool,
    pub(crate) stat: bool,
    pub(crate) hblank: bool,
}

#[derive(Copy, Clone, Debug, Default)]
struct OamObject {
    y: u8,
    x: u8,
    tile: u8,
    attr: u8,
}

pub(crate) struct Ppu {
    vram: [[u8; VRAM_SIZE]; VRAM_BANKS],
    vram_bank: u8,
    cgb_mode: bool,
    compat_mode: bool,
    bg_palette: ColorPalette,
    obj_palette: ColorPalette,
    object_priority_by_x: bool,
    oam: [u8; OAM_SIZE],
    lcdc: u8,
    stat_enable: u8,
    scy: u8,
    scx: u8,
    ly: u8,
    lyc: u8,
    bgp: u8,
    obp0: u8,
    obp1: u8,
    wy: u8,
    wx: u8,
    line_clock: u16,
    mode: u8,
    mode3_len: u16,
    stat_line: bool,
    lyc_eq: bool,
    wy_triggered: bool,
    first_line_after_enable: bool,
    line_objects: [OamObject; MAX_OBJECTS_PER_LINE],
    line_object_count: usize,
    window_line: u8,
    render_enabled: bool,
    frame_finished: bool,
    ready_line: Option<u8>,
    line_buffer: [Pixel; SCREEN_WIDTH],
}

impl Ppu {
    pub(crate) fn new(mode: ColorMode) -> Ppu {
        let cgb_mode = mode == ColorMode::Color;
        let compat_mode = mode == ColorMode::Compatibility;
        let (bg_palette, obj_palette) = initial_palettes(compat_mode);
        let mut ppu = Ppu {
            vram: [[0; VRAM_SIZE]; VRAM_BANKS],
            vram_bank: 0,
            cgb_mode,
            compat_mode,
            bg_palette,
            obj_palette,
            object_priority_by_x: !cgb_mode,
            oam: [0; OAM_SIZE],
            lcdc: DMG_LCDC,
            stat_enable: 0,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            bgp: DMG_BGP,
            obp0: 0,
            obp1: 0,
            wy: 0,
            wx: 0,
            line_clock: 0,
            mode: MODE_OAM_SCAN,
            mode3_len: BASE_MODE3_DOTS,
            stat_line: false,
            lyc_eq: true,
            wy_triggered: true,
            first_line_after_enable: false,
            line_objects: [OamObject::default(); MAX_OBJECTS_PER_LINE],
            line_object_count: 0,
            window_line: 0,
            render_enabled: true,
            frame_finished: false,
            ready_line: None,
            line_buffer: [DMG_SHADES[0]; SCREEN_WIDTH],
        };
        ppu.update_stat_line();
        ppu
    }

    pub(crate) fn set_render_enabled(&mut self, enabled: bool) {
        self.render_enabled = enabled;
    }

    pub(crate) fn is_lcd_on(&self) -> bool {
        self.lcdc_flag(LCDC_ENABLE_BIT)
    }

    pub(crate) fn take_frame_finished(&mut self) -> bool {
        core::mem::take(&mut self.frame_finished)
    }

    pub(crate) fn take_ready_line(&mut self) -> Option<(u8, &[Pixel; SCREEN_WIDTH])> {
        self.ready_line.take().map(|y| (y, &self.line_buffer))
    }

    pub(crate) fn tick(&mut self, t_cycles: u8) -> PpuEvents {
        let mut events = PpuEvents::default();
        if !self.is_lcd_on() {
            return events;
        }

        for _ in 0..t_cycles {
            self.step_dot(&mut events);
        }
        events
    }

    fn step_dot(&mut self, events: &mut PpuEvents) {
        self.line_clock += 1;
        if self.line_clock >= CYCLES_PER_LINE {
            self.line_clock = 0;
            self.first_line_after_enable = false;
            self.ly += 1;
            if self.ly >= TOTAL_LINES {
                self.ly = 0;
                self.wy_triggered = false;
                self.window_line = 0;
            }
            if self.ly == VBLANK_LINE {
                self.mode = MODE_VBLANK;
                events.vblank = true;
                self.frame_finished = true;
                self.ready_line = None;
            } else if self.ly < VBLANK_LINE {
                self.mode = MODE_OAM_SCAN;
                if self.ly == self.wy {
                    self.wy_triggered = true;
                }
            }
        } else if self.ly < VBLANK_LINE {
            if self.line_clock == OAM_SCAN_DOTS {
                self.scan_oam();
                self.mode3_len = self.compute_mode3_len();
                self.mode = MODE_DRAWING;
            } else if self.line_clock == OAM_SCAN_DOTS + self.mode3_len {
                self.mode = MODE_HBLANK;
                events.hblank = true;
                if self.render_enabled {
                    self.render_scanline();
                    self.ready_line = Some(self.ly);
                }
                if self.is_window_visible_on_line() {
                    self.window_line = self.window_line.wrapping_add(1);
                }
            }
        }

        events.stat |= self.update_stat_line();
    }

    fn lcdc_flag(&self, bit: u8) -> bool {
        (self.lcdc & bit) != 0
    }

    fn stat_source_enabled(&self, bit: u8) -> bool {
        (self.stat_enable & bit) != 0
    }

    fn obj_height(&self) -> u8 {
        if self.lcdc_flag(LCDC_OBJ_SIZE_BIT) {
            OBJ_HEIGHT_16
        } else {
            OBJ_HEIGHT_8
        }
    }

    fn visible_objects(&self) -> &[OamObject] {
        &self.line_objects[..self.line_object_count]
    }

    fn is_window_visible_on_line(&self) -> bool {
        (self.cgb_mode || self.lcdc_flag(LCDC_BG_ENABLE_BIT))
            && self.lcdc_flag(LCDC_WINDOW_ENABLE_BIT)
            && self.wy_triggered
            && self.wx <= MAX_WX_FOR_WINDOW
    }

    fn effective_ly(&self) -> u8 {
        if self.ly == LINE_153 && self.line_clock >= LINE_153_LY_RESET_DOT {
            0
        } else {
            self.ly
        }
    }

    fn reported_mode(&self) -> u8 {
        if !self.is_lcd_on() || (self.first_line_after_enable && self.line_clock < OAM_SCAN_DOTS) {
            MODE_HBLANK
        } else {
            self.mode
        }
    }

    fn update_stat_line(&mut self) -> bool {
        if !self.is_lcd_on() {
            return false;
        }
        self.lyc_eq = self.effective_ly() == self.lyc;
        let mode_source = match self.reported_mode() {
            MODE_HBLANK => self.stat_source_enabled(STAT_MODE0_INT_BIT),
            MODE_VBLANK => {
                let mode2_on_vblank_start = self.ly == VBLANK_LINE
                    && self.line_clock == 0
                    && self.stat_source_enabled(STAT_MODE2_INT_BIT);
                self.stat_source_enabled(STAT_MODE1_INT_BIT) || mode2_on_vblank_start
            }
            MODE_OAM_SCAN => self.stat_source_enabled(STAT_MODE2_INT_BIT),
            _ => false,
        };
        let lyc_source = self.lyc_eq && self.stat_source_enabled(STAT_LYC_INT_BIT);
        let new_line = mode_source || lyc_source;
        let rising = !self.stat_line && new_line;
        self.stat_line = new_line;
        rising
    }

    fn scan_oam(&mut self) {
        let height = u16::from(self.obj_height());
        let line = u16::from(self.ly) + u16::from(OBJ_Y_OFFSET);
        self.line_object_count = 0;

        let (entries, _) = self.oam.as_chunks::<OAM_ENTRY_BYTES>();
        for &[y, x, tile, attr] in entries {
            let obj_y = u16::from(y);
            if (obj_y..obj_y + height).contains(&line) {
                self.line_objects[self.line_object_count] = OamObject { y, x, tile, attr };
                self.line_object_count += 1;
                if self.line_object_count == MAX_OBJECTS_PER_LINE {
                    break;
                }
            }
        }
    }

    fn compute_mode3_len(&self) -> u16 {
        let mut dots = BASE_MODE3_DOTS + u16::from(self.scx % TILE_SIZE);
        if self.is_window_visible_on_line() {
            dots += WINDOW_PENALTY_DOTS;
        }

        if !self.lcdc_flag(LCDC_OBJ_ENABLE_BIT) {
            return dots;
        }

        let mut object_xs = [0u8; MAX_OBJECTS_PER_LINE];
        let sorted_xs = &mut object_xs[..self.line_object_count];
        for (slot, obj) in sorted_xs.iter_mut().zip(self.visible_objects()) {
            *slot = obj.x;
        }
        sorted_xs.sort_unstable();

        let tile_size = u16::from(TILE_SIZE);
        let mut seen_tiles: u64 = 0;
        for &obj_x in sorted_xs.iter() {
            if obj_x == 0 {
                dots += OBJ_BASE_PENALTY_DOTS + OBJ_MAX_TILE_PENALTY_DOTS;
            } else if obj_x < MAX_OBJ_X_FOR_PENALTY {
                dots += OBJ_BASE_PENALTY_DOTS;
                let scrolled_x = u16::from(obj_x) + u16::from(self.scx);
                let tile_bit = 1u64 << (scrolled_x / tile_size);
                if (seen_tiles & tile_bit) == 0 {
                    seen_tiles |= tile_bit;
                    dots += OBJ_MAX_TILE_PENALTY_DOTS.saturating_sub(scrolled_x % tile_size);
                }
            }
        }
        dots
    }

    fn is_vram_blocked(&self) -> bool {
        self.reported_mode() == MODE_DRAWING
    }

    fn is_palette_data_blocked(&self) -> bool {
        self.compat_mode || self.is_vram_blocked()
    }

    pub(crate) fn is_hblank(&self) -> bool {
        self.reported_mode() == MODE_HBLANK
    }

    fn is_oam_blocked(&self) -> bool {
        matches!(self.reported_mode(), MODE_OAM_SCAN | MODE_DRAWING)
    }

    fn vram_bank_data(&self, bank: usize) -> &[u8; VRAM_SIZE] {
        &self.vram[bank & usize::from(VRAM_BANK_MASK)]
    }

    fn active_vram(&self) -> &[u8] {
        &self.vram[usize::from(self.vram_bank)]
    }

    fn active_vram_mut(&mut self) -> &mut [u8] {
        &mut self.vram[usize::from(self.vram_bank)]
    }

    pub(crate) fn read_vram_bank(&self) -> u8 {
        self.vram_bank | VRAM_BANK_UNUSED_BITS
    }

    pub(crate) fn write_vram_bank(&mut self, value: u8) {
        if self.cgb_mode {
            self.vram_bank = value & VRAM_BANK_MASK;
        }
    }

    pub(crate) fn read_vram(&self, offset: u16) -> u8 {
        if self.is_vram_blocked() {
            return OPEN_BUS;
        }
        read_or_open_bus(self.active_vram(), offset)
    }

    pub(crate) fn write_vram(&mut self, offset: u16, value: u8) {
        if !self.is_vram_blocked() {
            write_if_mapped(self.active_vram_mut(), offset, value);
        }
    }

    pub(crate) fn read_cgb_register(&self, address: u16) -> u8 {
        let blocked = self.is_palette_data_blocked();
        match address {
            REG_BCPS => self.bg_palette.read_index(),
            REG_BCPD => self.bg_palette.read_data(blocked),
            REG_OCPS => self.obj_palette.read_index(),
            REG_OCPD => self.obj_palette.read_data(blocked),
            REG_OPRI => OPRI_UNUSED_BITS | u8::from(self.object_priority_by_x),
            _ => OPEN_BUS,
        }
    }

    pub(crate) fn write_cgb_register(&mut self, address: u16, value: u8) {
        let blocked = self.is_palette_data_blocked();
        match address {
            REG_BCPS => self.bg_palette.write_index(value),
            REG_BCPD => self.bg_palette.write_data(blocked, value),
            REG_OCPS => self.obj_palette.write_index(value),
            REG_OCPD => self.obj_palette.write_data(blocked, value),
            _ => {}
        }
    }

    pub(crate) fn debug_vram(&self, bank: u8, offset: u16) -> u8 {
        let bank = if self.cgb_mode { bank } else { 0 };
        read_or_open_bus(self.vram_bank_data(usize::from(bank)), offset)
    }

    pub(crate) fn debug_bg_palette(&self) -> [u8; PALETTE_RAM_BYTES] {
        self.debug_palette(&self.bg_palette)
    }

    pub(crate) fn debug_obj_palette(&self) -> [u8; PALETTE_RAM_BYTES] {
        self.debug_palette(&self.obj_palette)
    }

    fn debug_palette(&self, palette: &ColorPalette) -> [u8; PALETTE_RAM_BYTES] {
        if self.cgb_mode || self.compat_mode {
            palette.bytes()
        } else {
            [0; PALETTE_RAM_BYTES]
        }
    }

    pub(crate) fn read_oam(&self, offset: u16) -> u8 {
        if self.is_oam_blocked() {
            return OPEN_BUS;
        }
        read_or_open_bus(&self.oam, offset)
    }

    pub(crate) fn write_oam(&mut self, offset: u16, value: u8) {
        if !self.is_oam_blocked() {
            write_if_mapped(&mut self.oam, offset, value);
        }
    }

    pub(crate) fn write_oam_dma(&mut self, offset: u16, value: u8) {
        write_if_mapped(&mut self.oam, offset, value);
    }

    pub(crate) fn read_vram_unblocked(&self, offset: u16) -> u8 {
        read_or_open_bus(self.active_vram(), offset)
    }

    pub(crate) fn read_oam_unblocked(&self, offset: u16) -> u8 {
        read_or_open_bus(&self.oam, offset)
    }

    pub(crate) fn read_register(&self, address: u16) -> u8 {
        match address {
            REG_LCDC => self.lcdc,
            REG_STAT => {
                let lyc_bit = if self.lyc_eq { STAT_LYC_FLAG_BIT } else { 0 };
                STAT_UNUSED_BIT
                    | (self.stat_enable & STAT_WRITABLE_MASK)
                    | lyc_bit
                    | (self.reported_mode() & STAT_MODE_MASK)
            }
            REG_SCY => self.scy,
            REG_SCX => self.scx,
            REG_LY => {
                if !self.is_lcd_on() {
                    0
                } else if self.ly < LINE_153 && self.line_clock >= LY_EARLY_INCREMENT_DOT {
                    self.ly + 1
                } else {
                    self.effective_ly()
                }
            }
            REG_LYC => self.lyc,
            REG_BGP => self.bgp,
            REG_OBP0 => self.obp0,
            REG_OBP1 => self.obp1,
            REG_WY => self.wy,
            REG_WX => self.wx,
            _ => OPEN_BUS,
        }
    }

    pub(crate) fn write_register(&mut self, address: u16, value: u8) -> bool {
        match address {
            REG_LCDC => return self.write_lcdc(value),
            REG_STAT => {
                self.stat_enable = value & STAT_WRITABLE_MASK;
                return self.update_stat_line();
            }
            REG_LYC => {
                self.lyc = value;
                return self.update_stat_line();
            }
            REG_SCY => self.scy = value,
            REG_SCX => self.scx = value,
            REG_BGP => self.bgp = value,
            REG_OBP0 => self.obp0 = value,
            REG_OBP1 => self.obp1 = value,
            REG_WY => self.wy = value,
            REG_WX => self.wx = value,
            _ => {}
        }
        false
    }

    fn write_lcdc(&mut self, value: u8) -> bool {
        let was_on = self.is_lcd_on();
        self.lcdc = value;
        match (was_on, self.is_lcd_on()) {
            (true, false) => {
                self.turn_lcd_off();
                false
            }
            (false, true) => self.turn_lcd_on(),
            _ => false,
        }
    }

    fn turn_lcd_off(&mut self) {
        self.ly = 0;
        self.line_clock = 0;
        self.mode = MODE_HBLANK;
        self.wy_triggered = false;
        self.window_line = 0;
        self.frame_finished = false;
        self.ready_line = None;
        self.first_line_after_enable = false;
    }

    fn turn_lcd_on(&mut self) -> bool {
        self.ly = 0;
        self.line_clock = 0;
        self.mode = MODE_OAM_SCAN;
        self.first_line_after_enable = true;
        if self.ly == self.wy {
            self.wy_triggered = true;
        }
        self.update_stat_line()
    }
}

fn initial_palettes(compat_mode: bool) -> (ColorPalette, ColorPalette) {
    if compat_mode {
        let palettes = &DEFAULT_COMPAT_PALETTES;
        (
            ColorPalette::preloaded(&[palettes.background]),
            ColorPalette::preloaded(&[palettes.object0, palettes.object1]),
        )
    } else {
        (ColorPalette::white(), ColorPalette::black())
    }
}

fn read_or_open_bus(memory: &[u8], offset: u16) -> u8 {
    memory.get(usize::from(offset)).copied().unwrap_or(OPEN_BUS)
}

fn write_if_mapped(memory: &mut [u8], offset: u16, value: u8) {
    if let Some(slot) = memory.get_mut(usize::from(offset)) {
        *slot = value;
    }
}
