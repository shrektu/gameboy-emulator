use std::sync::Arc;

use eframe::egui::{self, Ui};

use super::super::DebugSnapshot;
use super::decode::{Layer, Registers};
use super::layer_view;
use super::paint::Frame;
use super::sprites_view;
use super::texture::TextureSlot;
use super::tiles_view::{self, PaletteChoice};

const DEFAULT_ZOOM: u32 = 2;
const MAX_ZOOM: u32 = 6;
const SNAPSHOT_NOTE: &str = "Registers are read at the moment of the snapshot; effects changed in the middle of a frame (as dmg-acid2 does) are not visible here.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum SubView {
    Tiles,
    Background,
    Window,
    Sprites,
}

const SUB_VIEWS: [(SubView, &str); 4] = [
    (SubView::Tiles, "Tiles"),
    (SubView::Background, "Background"),
    (SubView::Window, "Window"),
    (SubView::Sprites, "Sprites"),
];

pub(in crate::debugger) struct GraphicsView {
    sub_view: SubView,
    palette: PaletteChoice,
    zoom: u32,
    tiles: TextureSlot,
    background: TextureSlot,
    window: TextureSlot,
    sprites: TextureSlot,
}

impl GraphicsView {
    pub(in crate::debugger) fn new() -> Self {
        Self {
            sub_view: SubView::Tiles,
            palette: PaletteChoice::Plain,
            zoom: DEFAULT_ZOOM,
            tiles: TextureSlot::new("debugger_tiles"),
            background: TextureSlot::new("debugger_background"),
            window: TextureSlot::new("debugger_window"),
            sprites: TextureSlot::new("debugger_sprites"),
        }
    }

    pub(in crate::debugger) fn show(&mut self, ui: &mut Ui, snapshot: &Arc<DebugSnapshot>) {
        self.selectors(ui);
        ui.weak(SNAPSHOT_NOTE);
        let frame = Frame {
            snapshot,
            regs: Registers::read(&snapshot.memory).with_color(snapshot.video.is_color()),
            zoom: self.zoom as f32,
        };
        match self.sub_view {
            SubView::Tiles => tiles_view::show(ui, &frame, &mut self.tiles, &mut self.palette),
            SubView::Background => {
                layer_view::show(ui, &frame, &mut self.background, Layer::Background);
            }
            SubView::Window => layer_view::show(ui, &frame, &mut self.window, Layer::Window),
            SubView::Sprites => sprites_view::show(ui, &frame, &mut self.sprites),
        }
    }

    fn selectors(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (value, label) in SUB_VIEWS {
                ui.selectable_value(&mut self.sub_view, value, label);
            }
            if self.sub_view != SubView::Sprites {
                ui.separator();
                ui.add(egui::Slider::new(&mut self.zoom, 1..=MAX_ZOOM).text("Zoom"));
            }
        });
    }
}
