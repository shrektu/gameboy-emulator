use std::path::{Path, PathBuf};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Vec2};
use gb_core::video::{SCREEN_HEIGHT, SCREEN_WIDTH};

use gb_host::frame::FRAME_BYTE_LEN;

use crate::debugger::{DebugCommand, DebuggerWindow};
use crate::emulator::EmulatorHandle;
use crate::input::InputState;

pub const DEFAULT_SCALE: usize = 4;
const MIN_SCALE: usize = 1;
const MAX_SCALE: usize = 6;
const MENU_BAR_HEIGHT: f32 = 24.0;
const TEXTURE_NAME: &str = "gb-screen";
const ROM_FILTER_NAME: &str = "Game Boy ROMs";
const ROM_EXTENSIONS: &[&str] = &["gb", "gbc"];
const COLORIZE_LABEL: &str = "Monochrome games in colour";
const COLORIZE_HOVER: &str = "Applies to the next ROM you open; the running game is not restarted.";

pub fn window_size(scale: usize) -> Vec2 {
    screen_size(scale) + Vec2::new(0.0, MENU_BAR_HEIGHT)
}

fn screen_size(scale: usize) -> Vec2 {
    Vec2::new(
        (SCREEN_WIDTH * scale) as f32,
        (SCREEN_HEIGHT * scale) as f32,
    )
}

pub struct GbApp {
    emulator: Option<EmulatorHandle>,
    scale: usize,
    error_message: Option<String>,
    save_warning: Option<String>,
    frame_buffer: Vec<u8>,
    texture: Option<TextureHandle>,
    input: InputState,
    initial_rom: Option<PathBuf>,
    debugger: Option<DebuggerWindow>,
    colorize_monochrome: bool,
}

impl GbApp {
    pub fn new(initial_rom: Option<PathBuf>) -> Self {
        Self {
            emulator: None,
            scale: DEFAULT_SCALE,
            error_message: None,
            save_warning: None,
            frame_buffer: vec![0; FRAME_BYTE_LEN],
            texture: None,
            input: InputState::new(),
            initial_rom,
            debugger: None,
            colorize_monochrome: false,
        }
    }

    fn open_rom(&mut self, path: &Path, ctx: &egui::Context) {
        self.close_rom();
        match EmulatorHandle::start(path, Some(ctx.clone()), self.colorize_monochrome) {
            Ok(handle) => {
                self.save_warning = handle.save_warning();
                self.emulator = Some(handle);
                self.error_message = None;
                self.input.reset();
                if self.debugger.is_some() {
                    self.debugger = Some(DebuggerWindow::new());
                }
            }
            Err(err) => {
                self.error_message = Some(err.to_string());
            }
        }
    }

    fn close_rom(&mut self) {
        if let Some(mut emu) = self.emulator.take() {
            self.save_warning = emu.stop();
        }
    }

    fn toggle_debugger(&mut self) {
        if self.debugger.is_some() {
            self.close_debugger();
        } else {
            self.debugger = Some(DebuggerWindow::new());
        }
    }

    fn close_debugger(&mut self) {
        self.debugger = None;
        if let Some(emu) = self.emulator.as_ref() {
            emu.debug_command(DebugCommand::Detach);
        }
    }

    fn show_debugger(&mut self, ctx: &egui::Context) {
        let Some(emu) = self.emulator.as_ref() else {
            self.debugger = None;
            return;
        };
        let Some(window) = self.debugger.as_mut() else {
            return;
        };
        if !window.show(ctx, emu) {
            self.close_debugger();
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.first().cloned());
        if let Some(file) = dropped {
            self.open_rom(file.path(), ctx);
        }
    }

    fn update_texture(&mut self, ctx: &egui::Context) {
        let Some(emu) = self.emulator.as_ref() else {
            return;
        };
        emu.copy_frame(&mut self.frame_buffer);
        let image =
            ColorImage::from_rgba_unmultiplied([SCREEN_WIDTH, SCREEN_HEIGHT], &self.frame_buffer);
        match self.texture.as_mut() {
            Some(tex) => tex.set(image, TextureOptions::NEAREST),
            None => {
                self.texture = Some(ctx.load_texture(TEXTURE_NAME, image, TextureOptions::NEAREST));
            }
        }
    }

    fn draw_menu_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open ROM…").clicked() {
                        ui.close();
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(ROM_FILTER_NAME, ROM_EXTENSIONS)
                            .pick_file()
                        {
                            self.open_rom(&path, &ctx);
                        }
                    }
                    let has_rom = self.emulator.is_some();
                    if ui
                        .add_enabled(has_rom, egui::Button::new("Close ROM"))
                        .clicked()
                    {
                        self.close_rom();
                        ui.close();
                    }
                    if ui.button("Quit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        ui.close();
                    }
                });

                ui.menu_button("Emulation", |ui| {
                    let paused = self
                        .emulator
                        .as_ref()
                        .is_some_and(EmulatorHandle::is_paused);
                    let has_rom = self.emulator.is_some();
                    let label = if paused { "Resume" } else { "Pause" };
                    if ui.add_enabled(has_rom, egui::Button::new(label)).clicked() {
                        if let Some(emu) = self.emulator.as_ref() {
                            emu.set_paused(!paused);
                        }
                        ui.close();
                    }
                    ui.checkbox(&mut self.colorize_monochrome, COLORIZE_LABEL)
                        .on_hover_text(COLORIZE_HOVER);
                });

                ui.menu_button("Debug", |ui| {
                    let has_rom = self.emulator.is_some();
                    let open = self.debugger.is_some();
                    let button = egui::Button::new("Debugger").selected(open);
                    if ui.add_enabled(has_rom, button).clicked() {
                        self.toggle_debugger();
                        ui.close();
                    }
                });

                ui.menu_button("View", |ui| {
                    for s in MIN_SCALE..=MAX_SCALE {
                        if ui
                            .selectable_value(&mut self.scale, s, format!("{s}×"))
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(window_size(s)));
                            ui.close();
                        }
                    }
                });
            });
        });
    }
}

impl eframe::App for GbApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(path) = self.initial_rom.take() {
            self.open_rom(&path, &ctx);
        }

        self.handle_dropped_files(&ctx);

        if let Some(buttons) = self.input.poll(&ctx)
            && let Some(emu) = self.emulator.as_ref()
        {
            emu.set_buttons(buttons);
        }

        self.draw_menu_bar(ui);
        if let Some(emu) = self.emulator.as_ref() {
            self.save_warning = emu.save_warning();
        }
        if let Some(warning) = self.save_warning.as_deref() {
            egui::Panel::bottom("save_warning").show(ui, |ui| {
                ui.colored_label(egui::Color32::ORANGE, warning);
            });
        }
        self.update_texture(&ctx);

        self.show_debugger(&ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(0.0))
            .show(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    if let Some(err) = self.error_message.as_deref() {
                        ui.colored_label(egui::Color32::RED, err);
                    } else if self.emulator.is_some()
                        && let Some(tex) = self.texture.as_ref()
                    {
                        ui.image((tex.id(), screen_size(self.scale)));
                    } else {
                        ui.label("Drop a .gb or .gbc ROM here, or use File → Open ROM…");
                    }
                });
            });
    }

    fn on_exit(&mut self) {
        self.close_rom();
    }
}
