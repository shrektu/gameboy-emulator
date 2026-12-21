use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use eframe::egui;

use super::{DEFAULT_PORT, LinkHandle, LinkStatus};
use crate::emulator::EmulatorHandle;
use crate::slots::Notice;

const ROUTE_PROBE_ADDR: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);
const ROUTE_PROBE_PORT: u16 = 9;
const UNKNOWN_ADDRESS: &str = "<this computer's address>";
const TEXT_FIELD_WIDTH: f32 = 220.0;
const PORT_ERROR: &str = "Enter a port from 1 to 65535.";
const ADDRESS_ERROR: &str = "Enter the address of the host.";

struct FormSpec {
    title: &'static str,
    label: &'static str,
    hint: &'static str,
    submit: &'static str,
}

const HOST_FORM: FormSpec = FormSpec {
    title: "Host a link",
    label: "Port",
    hint: "5757",
    submit: "Start",
};

const JOIN_FORM: FormSpec = FormSpec {
    title: "Join a link",
    label: "Host and port",
    hint: "192.168.1.20:5757",
    submit: "Connect",
};

enum Dialog {
    Closed,
    Host(String),
    Join(String),
    Hosting(String),
}

struct Extras<'a> {
    error: Option<&'a str>,
    focus: bool,
}

enum Outcome {
    Keep,
    Cancel,
    Submit,
}

pub(crate) struct LinkUi {
    handle: Option<LinkHandle>,
    dialog: Dialog,
    error: Option<String>,
    focus_pending: bool,
}

impl LinkUi {
    pub(crate) fn new() -> Self {
        Self {
            handle: None,
            dialog: Dialog::Closed,
            error: None,
            focus_pending: false,
        }
    }

    fn status(&self) -> LinkStatus {
        self.handle
            .as_ref()
            .map_or(LinkStatus::Idle, LinkHandle::status)
    }

    pub(crate) fn status_notice(&self) -> Option<Notice> {
        let status = self.status();
        let text = status.text()?;
        Some(if status.is_error() {
            Notice::failure(text)
        } else {
            Notice::done(text)
        })
    }

    pub(crate) fn disconnect(&mut self, emu: Option<&EmulatorHandle>) {
        if self.handle.take().is_some()
            && let Some(emu) = emu
        {
            emu.detach_link();
        }
        self.dialog = Dialog::Closed;
    }

    pub(crate) fn draw_menu(&mut self, ui: &mut egui::Ui, emu: Option<&EmulatorHandle>) {
        ui.menu_button("Link cable", |ui| {
            let can_start = emu.is_some() && !self.status().is_active();
            if ui
                .add_enabled(can_start, egui::Button::new("Host…"))
                .clicked()
            {
                self.open(Dialog::Host(DEFAULT_PORT.to_string()));
                ui.close();
            }
            if ui
                .add_enabled(can_start, egui::Button::new("Join…"))
                .clicked()
            {
                self.open(Dialog::Join(String::new()));
                ui.close();
            }
            let connected = self.handle.is_some();
            if ui
                .add_enabled(connected, egui::Button::new("Disconnect"))
                .clicked()
            {
                self.disconnect(emu);
                ui.close();
            }
        });
    }

    fn open(&mut self, dialog: Dialog) {
        self.error = None;
        self.focus_pending = !matches!(dialog, Dialog::Closed | Dialog::Hosting(_));
        self.dialog = dialog;
    }

    pub(crate) fn show_dialog(&mut self, ctx: &egui::Context, emu: Option<&EmulatorHandle>) {
        let Some(emu) = emu else {
            self.dialog = Dialog::Closed;
            return;
        };
        if matches!(self.dialog, Dialog::Hosting(_))
            && !matches!(self.status(), LinkStatus::Waiting { .. })
        {
            self.dialog = Dialog::Closed;
        }
        let error = self.error.as_deref();
        let focus = std::mem::take(&mut self.focus_pending);
        let outcome = match &mut self.dialog {
            Dialog::Closed => return,
            Dialog::Host(text) => form(ctx, &HOST_FORM, text, Extras { error, focus }),
            Dialog::Join(text) => form(ctx, &JOIN_FORM, text, Extras { error, focus }),
            Dialog::Hosting(address) => hosting(ctx, address),
        };
        match outcome {
            Outcome::Keep => {}
            Outcome::Cancel => self.cancel(emu),
            Outcome::Submit => self.submit(ctx, emu),
        }
    }

    fn cancel(&mut self, emu: &EmulatorHandle) {
        if matches!(self.dialog, Dialog::Hosting(_)) {
            self.disconnect(Some(emu));
        }
        self.dialog = Dialog::Closed;
    }

    fn submit(&mut self, ctx: &egui::Context, emu: &EmulatorHandle) {
        let result = match &self.dialog {
            Dialog::Host(text) => parse_port(text).and_then(|port| self.start_host(port, ctx, emu)),
            Dialog::Join(text) => {
                with_default_port(text).map(|address| self.start_join(address, ctx, emu))
            }
            Dialog::Closed | Dialog::Hosting(_) => Ok(()),
        };
        self.error = result.err();
    }

    fn start_host(
        &mut self,
        port: u16,
        ctx: &egui::Context,
        emu: &EmulatorHandle,
    ) -> Result<(), String> {
        self.disconnect(Some(emu));
        let handle = LinkHandle::host(port, Some(ctx.clone()))
            .map_err(|err| format!("Could not listen on port {port}: {err}"))?;
        let address = share_address(handle.port());
        self.adopt(handle, emu);
        self.dialog = Dialog::Hosting(address);
        Ok(())
    }

    fn start_join(&mut self, address: String, ctx: &egui::Context, emu: &EmulatorHandle) {
        self.disconnect(Some(emu));
        let handle = LinkHandle::join(address, Some(ctx.clone()));
        self.adopt(handle, emu);
        self.dialog = Dialog::Closed;
    }

    fn adopt(&mut self, mut handle: LinkHandle, emu: &EmulatorHandle) {
        if let Some(link) = handle.take_session_link() {
            emu.attach_link(link);
        }
        self.handle = Some(handle);
    }
}

fn parse_port(text: &str) -> Result<u16, String> {
    match text.trim().parse::<u16>() {
        Ok(port) if port > 0 => Ok(port),
        _ => Err(PORT_ERROR.to_owned()),
    }
}

fn with_default_port(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        Err(ADDRESS_ERROR.to_owned())
    } else if text.contains(':') {
        Ok(text.to_owned())
    } else {
        Ok(format!("{text}:{DEFAULT_PORT}"))
    }
}

fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((ROUTE_PROBE_ADDR, ROUTE_PROBE_PORT)).ok()?;
    socket.local_addr().ok().map(|addr| addr.ip())
}

fn share_address(port: u16) -> String {
    let host = lan_address().map_or_else(|| UNKNOWN_ADDRESS.to_owned(), |ip| ip.to_string());
    format!("{host}:{port}")
}

fn dialog_window(title: &str) -> egui::Window<'_> {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
}

fn outcome_of(shown: Option<egui::InnerResponse<Option<Outcome>>>) -> Outcome {
    shown
        .and_then(|response| response.inner)
        .unwrap_or(Outcome::Keep)
}

fn form(ctx: &egui::Context, spec: &FormSpec, text: &mut String, extras: Extras) -> Outcome {
    let Extras { error, focus } = extras;
    let shown = dialog_window(spec.title).show(ctx, |ui| {
        ui.label(spec.label);
        let field = ui.add(
            egui::TextEdit::singleline(text)
                .hint_text(spec.hint)
                .desired_width(TEXT_FIELD_WIDTH),
        );
        if focus {
            field.request_focus();
        }
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if let Some(error) = error {
            ui.colored_label(egui::Color32::RED, error);
        }
        let clicked = ui
            .horizontal(|ui| {
                if ui.button(spec.submit).clicked() {
                    return Outcome::Submit;
                }
                if ui.button("Cancel").clicked() {
                    return Outcome::Cancel;
                }
                Outcome::Keep
            })
            .inner;
        match clicked {
            Outcome::Keep if entered => Outcome::Submit,
            other => other,
        }
    });
    outcome_of(shown)
}

fn hosting(ctx: &egui::Context, address: &str) -> Outcome {
    let shown = dialog_window(HOST_FORM.title).show(ctx, |ui| {
        ui.label("Give this address to the other player:");
        ui.monospace(address);
        ui.label("The link starts when they choose Link cable, Join.");
        if ui.button("Stop waiting").clicked() {
            return Outcome::Cancel;
        }
        Outcome::Keep
    });
    outcome_of(shown)
}
