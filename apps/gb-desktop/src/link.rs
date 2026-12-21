use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui;

use crate::session::lock;

mod net;
mod protocol;
pub(crate) mod pump;
#[cfg(test)]
mod sessions;
#[cfg(test)]
mod support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod throughput;
pub(crate) mod ui;

pub(crate) const DEFAULT_PORT: u16 = 5757;
pub(crate) const LINK_TIMEOUT: Duration = Duration::from_secs(1);
const COMMAND_CAPACITY: usize = 16;
const EVENT_CAPACITY: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LinkStatus {
    Idle,
    Waiting { port: u16 },
    Connecting(String),
    Linked,
    Lost,
    Failed(String),
}

impl LinkStatus {
    pub(crate) fn is_active(&self) -> bool {
        matches!(
            self,
            LinkStatus::Waiting { .. } | LinkStatus::Connecting(_) | LinkStatus::Linked
        )
    }

    pub(crate) fn is_error(&self) -> bool {
        matches!(self, LinkStatus::Lost | LinkStatus::Failed(_))
    }

    pub(crate) fn text(&self) -> Option<String> {
        match self {
            LinkStatus::Idle => None,
            LinkStatus::Waiting { port } => Some(format!("Waiting for a partner on port {port}")),
            LinkStatus::Connecting(address) => Some(format!("Connecting to {address}")),
            LinkStatus::Linked => Some("Linked".to_owned()),
            LinkStatus::Lost => Some("Link lost".to_owned()),
            LinkStatus::Failed(reason) => Some(format!("Link failed: {reason}")),
        }
    }
}

pub(crate) struct StatusCell {
    status: Mutex<LinkStatus>,
    ctx: Option<egui::Context>,
}

impl StatusCell {
    fn new(ctx: Option<egui::Context>) -> Self {
        Self {
            status: Mutex::new(LinkStatus::Idle),
            ctx,
        }
    }

    fn set(&self, status: LinkStatus) {
        *lock(&self.status) = status;
        if let Some(ctx) = self.ctx.as_ref() {
            ctx.request_repaint();
        }
    }

    fn get(&self) -> LinkStatus {
        lock(&self.status).clone()
    }
}

pub(crate) enum NetCommand {
    Transfer { byte: u8, time: u64 },
    Reply(u8),
    Answer(u8),
    Close,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum NetEvent {
    Linked,
    Transfer { byte: u8, time: u64 },
    Answer(u8),
    Lost,
}

pub(crate) enum Polled {
    Event(NetEvent),
    Empty,
    Gone,
}

pub(crate) struct SessionLink {
    events: Receiver<NetEvent>,
    commands: SyncSender<NetCommand>,
}

impl SessionLink {
    pub(crate) fn poll(&self) -> Polled {
        match self.events.try_recv() {
            Ok(event) => Polled::Event(event),
            Err(TryRecvError::Empty) => Polled::Empty,
            Err(TryRecvError::Disconnected) => Polled::Gone,
        }
    }

    pub(crate) fn wait(&self, timeout: Duration) -> Polled {
        match self.events.recv_timeout(timeout) {
            Ok(event) => Polled::Event(event),
            Err(RecvTimeoutError::Timeout) => Polled::Empty,
            Err(RecvTimeoutError::Disconnected) => Polled::Gone,
        }
    }

    pub(crate) fn send_transfer(&self, byte: u8, time: u64) {
        let _ = self.commands.try_send(NetCommand::Transfer { byte, time });
    }

    pub(crate) fn send_reply(&self, byte: u8) {
        let _ = self.commands.try_send(NetCommand::Reply(byte));
    }
}

pub(crate) struct LinkHandle {
    status: Arc<StatusCell>,
    commands: SyncSender<NetCommand>,
    session: Option<SessionLink>,
    port: u16,
    join: Option<JoinHandle<()>>,
}

impl LinkHandle {
    pub(crate) fn host(port: u16, ctx: Option<egui::Context>) -> io::Result<LinkHandle> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let bound = listener.local_addr()?.port();
        let (mut handle, ends) = LinkHandle::create(bound, ctx);
        handle.join = Some(thread::spawn(move || net::run_host(listener, ends)));
        Ok(handle)
    }

    pub(crate) fn join(address: String, ctx: Option<egui::Context>) -> LinkHandle {
        let (mut handle, ends) = LinkHandle::create(0, ctx);
        handle.join = Some(thread::spawn(move || net::run_join(&address, ends)));
        handle
    }

    fn create(port: u16, ctx: Option<egui::Context>) -> (LinkHandle, net::Ends) {
        let status = Arc::new(StatusCell::new(ctx));
        let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_CAPACITY);
        let loopback = command_tx.clone();
        let (event_tx, event_rx) = mpsc::sync_channel(EVENT_CAPACITY);
        let handle = LinkHandle {
            status: Arc::clone(&status),
            commands: command_tx.clone(),
            session: Some(SessionLink {
                events: event_rx,
                commands: command_tx,
            }),
            port,
            join: None,
        };
        let ends = net::Ends {
            status,
            commands: command_rx,
            events: event_tx,
            loopback,
        };
        (handle, ends)
    }

    pub(crate) fn port(&self) -> u16 {
        self.port
    }

    pub(crate) fn status(&self) -> LinkStatus {
        self.status.get()
    }

    pub(crate) fn take_session_link(&mut self) -> Option<SessionLink> {
        self.session.take()
    }

    #[cfg(test)]
    pub(crate) fn close(mut self) {
        let _ = self.commands.try_send(NetCommand::Close);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for LinkHandle {
    fn drop(&mut self) {
        let _ = self.commands.try_send(NetCommand::Close);
    }
}
