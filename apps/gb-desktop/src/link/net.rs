use std::fmt;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::protocol::{FRAME_LEN, FrameError, Message, PROTOCOL_VERSION};
use super::{LINK_TIMEOUT, LinkStatus, NetCommand, NetEvent, StatusCell};
use crate::session::lock;

const READ_POLL: Duration = Duration::from_millis(20);
const WRITER_POLL: Duration = Duration::from_millis(20);
const ACCEPT_POLL: Duration = Duration::from_millis(20);
const HELLO_TIMEOUT: Duration = Duration::from_secs(2);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

pub(super) struct Ends {
    pub(super) status: Arc<StatusCell>,
    pub(super) commands: Receiver<NetCommand>,
    pub(super) events: SyncSender<NetEvent>,
    pub(super) loopback: SyncSender<NetCommand>,
}

enum Exit {
    Closed,
    Lost,
}

#[derive(Debug)]
enum LinkError {
    Io(io::Error),
    Closed,
    Frame(FrameError),
    Version(u8),
    Unexpected,
    Timeout,
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Io(err) => write!(f, "{err}"),
            LinkError::Closed => write!(f, "the partner closed the connection"),
            LinkError::Frame(err) => write!(f, "the partner is not a link cable ({err:?})"),
            LinkError::Version(version) => {
                write!(
                    f,
                    "the partner speaks protocol {version}, not {PROTOCOL_VERSION}"
                )
            }
            LinkError::Unexpected => write!(f, "the partner did not say hello"),
            LinkError::Timeout => write!(f, "the partner did not answer"),
        }
    }
}

impl From<io::Error> for LinkError {
    fn from(err: io::Error) -> Self {
        LinkError::Io(err)
    }
}

struct Connection {
    stream: TcpStream,
    frame: [u8; FRAME_LEN],
    filled: usize,
}

impl Connection {
    fn open(stream: TcpStream) -> io::Result<Connection> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(READ_POLL))?;
        stream.set_write_timeout(Some(LINK_TIMEOUT))?;
        Ok(Connection {
            stream,
            frame: [0; FRAME_LEN],
            filled: 0,
        })
    }

    fn send(&mut self, message: Message) -> Result<(), LinkError> {
        self.stream.write_all(&message.encode())?;
        Ok(())
    }

    fn poll(&mut self) -> Result<Option<Message>, LinkError> {
        match self.stream.read(&mut self.frame[self.filled..]) {
            Ok(0) => Err(LinkError::Closed),
            Ok(read) => self.advance(read),
            Err(err) if is_idle(&err) => Ok(None),
            Err(err) => Err(LinkError::Io(err)),
        }
    }

    fn advance(&mut self, read: usize) -> Result<Option<Message>, LinkError> {
        self.filled += read;
        if self.filled < FRAME_LEN {
            return Ok(None);
        }
        self.filled = 0;
        Message::decode(self.frame)
            .map(Some)
            .map_err(LinkError::Frame)
    }

    fn handshake(&mut self) -> Result<(), LinkError> {
        self.send(Message::hello())?;
        let started = Instant::now();
        loop {
            match self.poll()? {
                Some(Message::Hello { version }) if version == PROTOCOL_VERSION => return Ok(()),
                Some(Message::Hello { version }) => return Err(LinkError::Version(version)),
                Some(_) => return Err(LinkError::Unexpected),
                None if started.elapsed() >= HELLO_TIMEOUT => return Err(LinkError::Timeout),
                None => {}
            }
        }
    }
}

fn is_idle(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

struct Pending {
    byte: u8,
    since: Instant,
}

#[derive(Default)]
struct Exchange {
    pending: Option<Pending>,
    owed: bool,
}

#[derive(Default)]
struct Shared {
    exchange: Mutex<Exchange>,
    closed_by_user: AtomicBool,
    finished: AtomicBool,
}

impl Shared {
    fn waited_too_long(&self) -> bool {
        lock(&self.exchange)
            .pending
            .as_ref()
            .is_some_and(|pending| pending.since.elapsed() >= LINK_TIMEOUT)
    }
}

struct Reader<'a> {
    conn: Connection,
    shared: &'a Shared,
    events: &'a SyncSender<NetEvent>,
    loopback: &'a SyncSender<NetCommand>,
}

impl Reader<'_> {
    fn run(&mut self) -> Exit {
        loop {
            match self.conn.poll() {
                Ok(Some(message)) => {
                    if let Some(exit) = self.handle(message) {
                        return exit;
                    }
                }
                Ok(None) => {}
                Err(_) => return self.after_failure(),
            }
            if self.shared.closed_by_user.load(Ordering::Acquire) {
                return Exit::Closed;
            }
            if self.shared.waited_too_long() {
                return Exit::Lost;
            }
        }
    }

    fn after_failure(&self) -> Exit {
        if self.shared.closed_by_user.load(Ordering::Acquire) {
            Exit::Closed
        } else {
            Exit::Lost
        }
    }

    fn emit(&self, event: NetEvent) -> Option<Exit> {
        match self.events.try_send(event) {
            Ok(()) => None,
            Err(TrySendError::Full(_)) => Some(Exit::Lost),
            Err(TrySendError::Disconnected(_)) => Some(Exit::Closed),
        }
    }

    fn handle(&self, message: Message) -> Option<Exit> {
        match message {
            Message::Hello { .. } => None,
            Message::Answer(byte) => self.handle_answer(byte),
            Message::Transfer { byte, time } => self.handle_transfer(byte, time),
        }
    }

    fn handle_answer(&self, byte: u8) -> Option<Exit> {
        let was_pending = lock(&self.shared.exchange).pending.take().is_some();
        was_pending
            .then(|| self.emit(NetEvent::Answer(byte)))
            .flatten()
    }

    fn handle_transfer(&self, byte: u8, time: u64) -> Option<Exit> {
        let mut exchange = lock(&self.shared.exchange);
        if let Some(own) = exchange.pending.as_ref() {
            let _ = self.loopback.try_send(NetCommand::Answer(own.byte));
            return None;
        }
        if exchange.owed {
            return Some(Exit::Lost);
        }
        exchange.owed = true;
        drop(exchange);
        self.emit(NetEvent::Transfer { byte, time })
    }
}

fn write_loop(mut stream: TcpStream, commands: Receiver<NetCommand>, shared: &Shared) {
    while !shared.finished.load(Ordering::Acquire) {
        let command = match commands.recv_timeout(WRITER_POLL) {
            Ok(command) => command,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let Some(message) = outgoing(command, shared) else {
            continue;
        };
        if stream.write_all(&message.encode()).is_err() {
            break;
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
}

fn outgoing(command: NetCommand, shared: &Shared) -> Option<Message> {
    let mut exchange = lock(&shared.exchange);
    match command {
        NetCommand::Transfer { byte, time } if exchange.pending.is_none() => {
            exchange.pending = Some(Pending {
                byte,
                since: Instant::now(),
            });
            Some(Message::Transfer { byte, time })
        }
        NetCommand::Reply(byte) if exchange.owed => {
            exchange.owed = false;
            Some(Message::Answer(byte))
        }
        NetCommand::Answer(byte) => Some(Message::Answer(byte)),
        NetCommand::Close => {
            shared.closed_by_user.store(true, Ordering::Release);
            shared.finished.store(true, Ordering::Release);
            None
        }
        NetCommand::Transfer { .. } | NetCommand::Reply(_) => None,
    }
}

fn serve(conn: Connection, ends: Ends) {
    let Ends {
        status,
        commands,
        events,
        loopback,
    } = ends;
    status.set(LinkStatus::Linked);
    if events.try_send(NetEvent::Linked).is_err() {
        status.set(LinkStatus::Idle);
        return;
    }
    let Ok(write_half) = conn.stream.try_clone() else {
        status.set(LinkStatus::Failed("the socket cannot be shared".to_owned()));
        return;
    };
    let shared = Shared::default();
    let shared_ref = &shared;
    let exit = thread::scope(|scope| {
        scope.spawn(move || write_loop(write_half, commands, shared_ref));
        let mut reader = Reader {
            conn,
            shared: shared_ref,
            events: &events,
            loopback: &loopback,
        };
        let exit = reader.run();
        shared_ref.finished.store(true, Ordering::Release);
        let _ = reader.conn.stream.shutdown(Shutdown::Both);
        exit
    });
    match exit {
        Exit::Closed => status.set(LinkStatus::Idle),
        Exit::Lost => {
            status.set(LinkStatus::Lost);
            let _ = events.try_send(NetEvent::Lost);
        }
    }
}

fn closing(ends: &Ends) -> bool {
    matches!(
        ends.commands.try_recv(),
        Ok(NetCommand::Close) | Err(TryRecvError::Disconnected)
    )
}

fn accept(listener: TcpListener, ends: &Ends) -> Result<Option<Connection>, LinkError> {
    listener.set_nonblocking(true)?;
    loop {
        if closing(ends) {
            return Ok(None);
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(conn) = greet(stream) {
                    return Ok(Some(conn));
                }
            }
            Err(err) if is_idle(&err) => thread::sleep(ACCEPT_POLL),
            Err(err) => return Err(LinkError::Io(err)),
        }
    }
}

fn greet(stream: TcpStream) -> Option<Connection> {
    let mut conn = Connection::open(stream).ok()?;
    conn.handshake().ok()?;
    Some(conn)
}

pub(super) fn run_host(listener: TcpListener, ends: Ends) {
    let port = listener.local_addr().map_or(0, |addr| addr.port());
    ends.status.set(LinkStatus::Waiting { port });
    match accept(listener, &ends) {
        Ok(Some(conn)) => serve(conn, ends),
        Ok(None) => ends.status.set(LinkStatus::Idle),
        Err(err) => ends.status.set(LinkStatus::Failed(err.to_string())),
    }
}

fn connect(address: &str) -> Result<Connection, LinkError> {
    let mut last = LinkError::Timeout;
    for addr in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(stream) => {
                let mut conn = Connection::open(stream)?;
                conn.handshake()?;
                return Ok(conn);
            }
            Err(err) => last = LinkError::Io(err),
        }
    }
    Err(last)
}

pub(super) fn run_join(address: &str, ends: Ends) {
    ends.status.set(LinkStatus::Connecting(address.to_owned()));
    match connect(address) {
        Ok(conn) => serve(conn, ends),
        Err(err) => ends.status.set(LinkStatus::Failed(err.to_string())),
    }
}
