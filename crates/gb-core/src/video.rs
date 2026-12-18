pub type Pixel = u16;

pub const SCREEN_WIDTH: usize = 160;
pub const SCREEN_HEIGHT: usize = 144;

const CHANNEL_MASK: Pixel = 0x1F;
const GREEN_SHIFT: u32 = 5;
const BLUE_SHIFT: u32 = 10;
const RGB565_RED_SHIFT: u32 = 11;
const RGB565_GREEN_SHIFT: u32 = 5;
const ALPHA_OPAQUE: u8 = 255;

pub(crate) const fn rgb555(r: u16, g: u16, b: u16) -> Pixel {
    r | (g << GREEN_SHIFT) | (b << BLUE_SHIFT)
}

pub const DMG_SHADES: [Pixel; 4] = [
    rgb555(31, 31, 31),
    rgb555(21, 21, 21),
    rgb555(10, 10, 10),
    rgb555(0, 0, 0),
];

fn channel(pixel: Pixel, shift: u32) -> u16 {
    (pixel >> shift) & CHANNEL_MASK
}

fn expand_channel_to_8_bits(value: u16) -> u8 {
    u8::try_from((value << 3) | (value >> 2)).unwrap_or(u8::MAX)
}

pub fn to_rgba8888(pixel: Pixel) -> [u8; 4] {
    [
        expand_channel_to_8_bits(channel(pixel, 0)),
        expand_channel_to_8_bits(channel(pixel, GREEN_SHIFT)),
        expand_channel_to_8_bits(channel(pixel, BLUE_SHIFT)),
        ALPHA_OPAQUE,
    ]
}

pub fn to_rgb565(pixel: Pixel) -> u16 {
    let g = channel(pixel, GREEN_SHIFT);
    let g6 = (g << 1) | (g >> 4);
    (channel(pixel, 0) << RGB565_RED_SHIFT)
        | (g6 << RGB565_GREEN_SHIFT)
        | channel(pixel, BLUE_SHIFT)
}

pub trait VideoSink {
    fn line(&mut self, y: u8, pixels: &[Pixel; SCREEN_WIDTH]);
}
