const VRAM_SIZE: usize = 8 * 1024;
const OAM_SIZE: usize = 160;

const DMG_LCDC: u8 = 0x91;
const DMG_BGP: u8 = 0xFC;
const LCDC_ENABLE_BIT: u8 = 0x80;
const STAT_UNUSED_BIT: u8 = 0x80;

const CYCLES_PER_LINE: u16 = 456;
const VBLANK_LINE: u8 = 144;
const TOTAL_LINES: u8 = 154;
const OPEN_BUS: u8 = 0xFF;

const REG_LCDC: u16 = 0xFF40;
const REG_STAT: u16 = 0xFF41;
const REG_SCY: u16 = 0xFF42;
const REG_SCX: u16 = 0xFF43;
const REG_LY: u16 = 0xFF44;
const REG_LYC: u16 = 0xFF45;
const REG_DMA: u16 = 0xFF46;
const REG_BGP: u16 = 0xFF47;
const REG_OBP0: u16 = 0xFF48;
const REG_OBP1: u16 = 0xFF49;
const REG_WY: u16 = 0xFF4A;
const REG_WX: u16 = 0xFF4B;

pub(crate) struct Ppu {
    vram: [u8; VRAM_SIZE],
    oam: [u8; OAM_SIZE],
    lcdc: u8,
    stat: u8,
    scy: u8,
    scx: u8,
    ly: u8,
    lyc: u8,
    dma: u8,
    bgp: u8,
    obp0: u8,
    obp1: u8,
    wy: u8,
    wx: u8,
    line_clock: u16,
}

impl Ppu {
    pub(crate) fn new_dmg() -> Ppu {
        Ppu {
            vram: [0; VRAM_SIZE],
            oam: [0; OAM_SIZE],
            lcdc: DMG_LCDC,
            stat: 0,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            dma: 0,
            bgp: DMG_BGP,
            obp0: 0,
            obp1: 0,
            wy: 0,
            wx: 0,
            line_clock: 0,
        }
    }

    pub(crate) fn tick(&mut self, t_cycles: u8) -> bool {
        if (self.lcdc & LCDC_ENABLE_BIT) == 0 {
            self.ly = 0;
            self.line_clock = 0;
            return false;
        }

        self.line_clock += u16::from(t_cycles);
        if self.line_clock >= CYCLES_PER_LINE {
            self.line_clock -= CYCLES_PER_LINE;
            self.ly = (self.ly + 1) % TOTAL_LINES;
            return self.ly == VBLANK_LINE;
        }
        false
    }

    pub(crate) fn read_vram(&self, offset: u16) -> u8 {
        self.vram
            .get(usize::from(offset))
            .copied()
            .unwrap_or(OPEN_BUS)
    }

    pub(crate) fn write_vram(&mut self, offset: u16, value: u8) {
        if let Some(slot) = self.vram.get_mut(usize::from(offset)) {
            *slot = value;
        }
    }

    pub(crate) fn read_oam(&self, offset: u16) -> u8 {
        self.oam
            .get(usize::from(offset))
            .copied()
            .unwrap_or(OPEN_BUS)
    }

    pub(crate) fn write_oam(&mut self, offset: u16, value: u8) {
        if let Some(slot) = self.oam.get_mut(usize::from(offset)) {
            *slot = value;
        }
    }

    pub(crate) fn read_register(&self, address: u16) -> u8 {
        match address {
            REG_LCDC => self.lcdc,
            REG_STAT => self.stat | STAT_UNUSED_BIT,
            REG_SCY => self.scy,
            REG_SCX => self.scx,
            REG_LY => self.ly,
            REG_LYC => self.lyc,
            REG_DMA => self.dma,
            REG_BGP => self.bgp,
            REG_OBP0 => self.obp0,
            REG_OBP1 => self.obp1,
            REG_WY => self.wy,
            REG_WX => self.wx,
            _ => OPEN_BUS,
        }
    }

    pub(crate) fn write_register(&mut self, address: u16, value: u8) {
        match address {
            REG_LCDC => self.lcdc = value,
            REG_STAT => self.stat = value,
            REG_SCY => self.scy = value,
            REG_SCX => self.scx = value,
            REG_LY => {}
            REG_LYC => self.lyc = value,
            REG_DMA => self.dma = value,
            REG_BGP => self.bgp = value,
            REG_OBP0 => self.obp0 = value,
            REG_OBP1 => self.obp1 = value,
            REG_WY => self.wy = value,
            REG_WX => self.wx = value,
            _ => {}
        }
    }
}
