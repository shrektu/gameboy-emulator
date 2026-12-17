use std::sync::Arc;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};

use super::super::DebugSnapshot;
use super::decode::RgbaImage;

pub(super) struct TextureSlot {
    name: &'static str,
    texture: Option<TextureHandle>,
    snapshot: Option<Arc<DebugSnapshot>>,
    key: u8,
}

fn color_image(image: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.pixels)
}

impl TextureSlot {
    pub(super) fn new(name: &'static str) -> Self {
        Self {
            name,
            texture: None,
            snapshot: None,
            key: 0,
        }
    }

    fn is_current(&self, snapshot: &Arc<DebugSnapshot>, key: u8) -> bool {
        self.key == key
            && self
                .snapshot
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, snapshot))
    }

    pub(super) fn texture(
        &mut self,
        ctx: &Context,
        snapshot: &Arc<DebugSnapshot>,
        key: u8,
        build: impl FnOnce() -> RgbaImage,
    ) -> TextureHandle {
        if let Some(texture) = &self.texture
            && self.is_current(snapshot, key)
        {
            return texture.clone();
        }
        let pixels = color_image(&build());
        let texture = match self.texture.take() {
            Some(mut texture) => {
                texture.set(pixels, TextureOptions::NEAREST);
                texture
            }
            None => ctx.load_texture(self.name, pixels, TextureOptions::NEAREST),
        };
        self.texture = Some(texture.clone());
        self.snapshot = Some(Arc::clone(snapshot));
        self.key = key;
        texture
    }
}
