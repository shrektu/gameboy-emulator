mod app;
mod audio;
mod battery;
mod debugger;
mod emulator;
mod input;
mod link;
mod session;
mod slots;
#[cfg(test)]
mod test_support;

use std::path::PathBuf;

use eframe::egui;

use crate::app::{DEFAULT_SCALE, GbApp, window_size};

const APP_TITLE: &str = "gb-desktop";

fn main() -> eframe::Result {
    let initial_rom = std::env::args_os().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(window_size(DEFAULT_SCALE)),
        ..Default::default()
    };
    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(move |_cc| Ok(Box::new(GbApp::new(initial_rom)))),
    )
}
