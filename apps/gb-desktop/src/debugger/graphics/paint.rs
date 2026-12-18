use std::sync::Arc;

use eframe::egui::{Color32, Rect, Response, Sense, TextureHandle, Ui, pos2, vec2};

use super::super::{DebugSnapshot, VideoSnapshot};
use super::decode::{Flip, Region, Registers};

const FULL_UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

pub(super) struct Frame<'a> {
    pub(super) snapshot: &'a Arc<DebugSnapshot>,
    pub(super) regs: Registers,
    pub(super) zoom: f32,
}

impl Frame<'_> {
    pub(super) fn memory(&self) -> &[u8] {
        &self.snapshot.memory
    }

    pub(super) fn video(&self) -> &VideoSnapshot {
        &self.snapshot.video
    }

    pub(super) fn is_color(&self) -> bool {
        self.snapshot.video.is_color()
    }
}

pub(super) fn show_texture(ui: &mut Ui, texture: &TextureHandle, zoom: f32) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(texture.resolution_vec2() * zoom, Sense::hover());
    ui.painter()
        .image(texture.id(), rect, FULL_UV, Color32::WHITE);
    (rect, response)
}

pub(super) fn hovered_pixel(rect: Rect, response: &Response, zoom: f32) -> Option<(usize, usize)> {
    let offset = response.hover_pos()? - rect.min;
    let size = rect.size();
    if offset.x < 0.0 || offset.y < 0.0 || offset.x >= size.x || offset.y >= size.y {
        return None;
    }
    let scaled = offset / zoom;
    Some((scaled.x as usize, scaled.y as usize))
}

pub(super) fn scaled_rect(origin: Rect, region: &Region, zoom: f32) -> Rect {
    let min = origin.min + vec2(region.x as f32, region.y as f32) * zoom;
    Rect::from_min_size(min, vec2(region.width as f32, region.height as f32) * zoom)
}

pub(super) fn flip_text(flip: Flip) -> &'static str {
    match (flip.x, flip.y) {
        (true, true) => "flip X Y",
        (true, false) => "flip X",
        (false, true) => "flip Y",
        (false, false) => "no flip",
    }
}
