use super::palette::COLORS_PER_PALETTE;
use crate::video::{Pixel, rgb555};

pub(super) struct CompatPalettes {
    pub(super) background: [Pixel; COLORS_PER_PALETTE],
    pub(super) object0: [Pixel; COLORS_PER_PALETTE],
    pub(super) object1: [Pixel; COLORS_PER_PALETTE],
}

pub(super) const DEFAULT_COMPAT_PALETTES: CompatPalettes = CompatPalettes {
    background: [
        rgb555(31, 31, 31),
        rgb555(15, 31, 6),
        rgb555(0, 12, 24),
        rgb555(0, 0, 0),
    ],
    object0: OBJECT_DEFAULT,
    object1: OBJECT_DEFAULT,
};

const OBJECT_DEFAULT: [Pixel; COLORS_PER_PALETTE] = [
    rgb555(31, 31, 31),
    rgb555(31, 16, 16),
    rgb555(18, 7, 7),
    rgb555(0, 0, 0),
];
