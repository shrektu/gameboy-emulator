use crate::cartridge::CartridgeHeader;

pub(crate) const WRAM_BANKS: usize = if cfg!(feature = "cgb") { 8 } else { 2 };
pub(crate) const VRAM_BANKS: usize = if cfg!(feature = "cgb") { 2 } else { 1 };
pub const PALETTE_RAM_BYTES: usize = 64;
pub(crate) const CRAM_BYTES: usize = if cfg!(feature = "cgb") {
    PALETTE_RAM_BYTES
} else {
    1
};

#[cfg(feature = "cgb")]
const CGB_CARTRIDGE_MODEL: Model = Model::Cgb;
#[cfg(not(feature = "cgb"))]
const CGB_CARTRIDGE_MODEL: Model = Model::Dmg;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Model {
    Dmg,
    #[cfg(feature = "cgb")]
    Cgb,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "cgb"), allow(dead_code))]
pub(crate) enum ColorMode {
    Monochrome,
    Compatibility,
    Color,
}

#[derive(Copy, Clone, PartialEq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct SoundQuirks {
    pub(crate) length_follows_power: bool,
    pub(crate) wave_access_window: bool,
}

pub(crate) struct ModelSpec {
    pub(crate) cgb_mode: bool,
    pub(crate) boot_af: u16,
    pub(crate) checksum_zero_clears_carries: bool,
    pub(crate) boot_bc: u16,
    pub(crate) boot_de: u16,
    pub(crate) boot_hl: u16,
    pub(crate) monochrome_cart_de: u16,
    pub(crate) monochrome_cart_hl: u16,
    pub(crate) timer_counter: u16,
    pub(crate) serial_control: u8,
    pub(crate) serial_fast_clock: bool,
    pub(crate) dma_register: u8,
    pub(crate) sound: SoundQuirks,
}

const DMG_SPEC: ModelSpec = ModelSpec {
    cgb_mode: false,
    boot_af: 0x01B0,
    checksum_zero_clears_carries: true,
    boot_bc: 0x0013,
    boot_de: 0x00D8,
    boot_hl: 0x014D,
    monochrome_cart_de: 0x00D8,
    monochrome_cart_hl: 0x014D,
    timer_counter: 0xABCC,
    serial_control: 0x00,
    serial_fast_clock: false,
    dma_register: 0xFF,
    sound: SoundQuirks {
        length_follows_power: false,
        wave_access_window: true,
    },
};

#[cfg(feature = "cgb")]
const CGB_SPEC: ModelSpec = ModelSpec {
    cgb_mode: true,
    boot_af: 0x1180,
    checksum_zero_clears_carries: false,
    boot_bc: 0x0000,
    boot_de: 0xFF56,
    boot_hl: 0x000D,
    monochrome_cart_de: 0x0008,
    monochrome_cart_hl: 0x007C,
    timer_counter: 0x2674,
    serial_control: 0x03,
    serial_fast_clock: true,
    dma_register: 0x00,
    sound: SoundQuirks {
        length_follows_power: true,
        wave_access_window: false,
    },
};

impl Model {
    pub(crate) fn from_header(header: CartridgeHeader) -> Model {
        if header.supports_cgb() {
            CGB_CARTRIDGE_MODEL
        } else {
            Model::Dmg
        }
    }

    pub(crate) fn spec(self) -> &'static ModelSpec {
        match self {
            Model::Dmg => &DMG_SPEC,
            #[cfg(feature = "cgb")]
            Model::Cgb => &CGB_SPEC,
        }
    }

    pub(crate) fn is_cgb(self) -> bool {
        self.spec().cgb_mode
    }

    pub(crate) fn color_mode(self, header: CartridgeHeader) -> ColorMode {
        match (self.is_cgb(), header.supports_cgb()) {
            (false, _) => ColorMode::Monochrome,
            (true, false) => ColorMode::Compatibility,
            (true, true) => ColorMode::Color,
        }
    }
}
