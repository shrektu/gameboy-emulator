use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use gb_host::test_rom::{RAM_SIZE_NONE, TYPE_ROM_ONLY, build_rom};

use super::pump::Pump;
use super::support::{Console, Patch};
use super::{LinkHandle, LinkStatus, NetCommand, NetEvent, SessionLink};
use crate::session::{Command, Machine};

const ENTRY_POINT: usize = 0x0100;
const PROGRAM_START: usize = 0x0150;
const SERIAL_VECTOR: usize = 0x0058;
const HANDLER_START: usize = 0x0200;
const LOG_ADDR: usize = 0xC000;
const DONE_ADDR: usize = 0xC300;
const DONE_VALUE: u8 = 0xAA;
const TRANSFERS: usize = 500;
const FIRST_SLAVE_REPLY: u8 = 0x40;
const REPLY_MASK: usize = 0x3F;
const BYTE_PERIOD: usize = 250;
const WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(5);
const SETTLE: Duration = Duration::from_millis(200);
const JP: u8 = 0xC3;
const SAMPLE_RATE: u32 = 48_000;
const FAR_AHEAD: u64 = 10 * 2 * 70_224;
const TRANSFER_SPACING: u64 = 9_000;
const WARM_UP_STEPS: u32 = 500;
const CHANNEL_DEPTH: usize = 16;
const NO_ANSWER: u8 = 0xFF;
const FOLLOW_UP_TRANSFERS: u8 = 20;
const PAUSE_TRAFFIC: Duration = Duration::from_millis(300);

const ENTRY: [u8; 3] = [JP, 0x50, 0x01];
const VECTOR: [u8; 3] = [JP, 0x00, 0x02];
const MASTER: [u8; 43] = [
    0x21, 0x00, 0xC0, 0x11, 0xF4, 0x01, 0x06, 0x01, 0x78, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02, 0xF0,
    0x02, 0xCB, 0x7F, 0x20, 0xFA, 0xF0, 0x01, 0x22, 0x04, 0x78, 0xFE, 0xFB, 0x20, 0x02, 0x06, 0x01,
    0x0E, 0x00, 0x0D, 0x20, 0xFD, 0x1B, 0x7A, 0xB3, 0x20, 0xDE, 0x3E,
];
const MASTER_END: [u8; 6] = [0xAA, 0xEA, 0x00, 0xC3, 0x18, 0xFE];
const SLAVE: [u8; 17] = [
    0x21, 0x00, 0xC0, 0x3E, 0x40, 0xE0, 0x01, 0x3E, 0x80, 0xE0, 0x02, 0x3E, 0x08, 0xE0, 0xFF, 0xFB,
    0x76,
];
const SLAVE_LOOP: [u8; 2] = [0x18, 0xFD];
const HANDLER: [u8; 17] = [
    0xF5, 0xF0, 0x01, 0x22, 0x7D, 0xE6, 0x3F, 0xF6, 0x40, 0xE0, 0x01, 0x3E, 0x80, 0xE0, 0x02, 0xF1,
    0xD9,
];

fn master_code() -> Vec<u8> {
    [MASTER.as_slice(), MASTER_END.as_slice()].concat()
}

fn slave_code() -> Vec<u8> {
    [SLAVE.as_slice(), SLAVE_LOOP.as_slice()].concat()
}

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        thread::sleep(POLL);
    }
}

#[test]
fn two_sessions_exchange_every_byte_in_order_without_substitutes() {
    let mut host = LinkHandle::host(0, None).expect("host");
    let mut joiner = LinkHandle::join(format!("127.0.0.1:{}", host.port()), None);
    let host_link = host.take_session_link().expect("link");
    let joiner_link = joiner.take_session_link().expect("link");
    wait_for("the link", || {
        host.status() == LinkStatus::Linked && joiner.status() == LinkStatus::Linked
    });
    let master_program = master_code();
    let slave_program = slave_code();
    let master = Console::start(
        &[
            Patch {
                address: ENTRY_POINT,
                bytes: &ENTRY,
            },
            Patch {
                address: PROGRAM_START,
                bytes: &master_program,
            },
        ],
        host_link,
    );
    let slave = Console::start(
        &[
            Patch {
                address: ENTRY_POINT,
                bytes: &ENTRY,
            },
            Patch {
                address: SERIAL_VECTOR,
                bytes: &VECTOR,
            },
            Patch {
                address: PROGRAM_START,
                bytes: &slave_program,
            },
            Patch {
                address: HANDLER_START,
                bytes: &HANDLER,
            },
        ],
        joiner_link,
    );

    wait_for("the master to finish", || {
        master.byte(DONE_ADDR) == Some(DONE_VALUE)
    });
    thread::sleep(SETTLE);

    let sent: Vec<u8> = (0..TRANSFERS)
        .map(|index| u8::try_from(1 + index % BYTE_PERIOD).expect("byte"))
        .collect();
    let replies: Vec<u8> = (0..TRANSFERS)
        .map(|index| FIRST_SLAVE_REPLY + u8::try_from(index & REPLY_MASK).expect("reply"))
        .collect();
    assert_eq!(slave.range(LOG_ADDR, TRANSFERS).expect("slave log"), sent);
    assert_eq!(
        master.range(LOG_ADDR, TRANSFERS).expect("master log"),
        replies
    );
    master.stop();
    slave.stop();
    host.close();
    joiner.close();
}

fn slave_machine() -> Machine {
    let mut rom = build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE);
    let program = slave_code();
    rom[ENTRY_POINT..ENTRY_POINT + ENTRY.len()].copy_from_slice(&ENTRY);
    rom[SERIAL_VECTOR..SERIAL_VECTOR + VECTOR.len()].copy_from_slice(&VECTOR);
    rom[PROGRAM_START..PROGRAM_START + program.len()].copy_from_slice(&program);
    rom[HANDLER_START..HANDLER_START + HANDLER.len()].copy_from_slice(&HANDLER);
    Machine::new(rom, Vec::new(), SAMPLE_RATE).expect("machine")
}

#[test]
fn far_behind_slave_recovers_after_one_late_transfer() {
    let (event_tx, events) = mpsc::sync_channel(CHANNEL_DEPTH);
    let (commands, command_rx) = mpsc::sync_channel(CHANNEL_DEPTH);
    let mut pump = Pump::new(SessionLink { events, commands });
    let mut gb = slave_machine();
    event_tx.send(NetEvent::Linked).expect("linked");
    pump.pump(&mut gb);
    for _ in 0..WARM_UP_STEPS {
        gb.step();
    }

    let mut replies = Vec::new();
    for index in 0..=FOLLOW_UP_TRANSFERS {
        let time = FAR_AHEAD + u64::from(index) * TRANSFER_SPACING;
        event_tx
            .send(NetEvent::Transfer {
                byte: index + 1,
                time,
            })
            .expect("transfer");
        pump.pump(&mut gb);
        while let Ok(command) = command_rx.try_recv() {
            if let NetCommand::Reply(byte) = command {
                replies.push(byte);
            }
        }
    }

    assert_eq!(pump.late_transfers(), 1);
    assert_eq!(replies.len(), usize::from(FOLLOW_UP_TRANSFERS) + 1);
    assert!(!replies.contains(&NO_ANSWER));
    let logged: Vec<u8> = (0..FOLLOW_UP_TRANSFERS)
        .map(|index| gb.peek(LOG_ADDR as u16 + u16::from(index)))
        .collect();
    let expected: Vec<u8> = (1..=FOLLOW_UP_TRANSFERS).collect();
    assert_eq!(logged, expected);
}

#[test]
fn paused_session_does_not_advance_while_link_traffic_arrives() {
    let mut host = LinkHandle::host(0, None).expect("host");
    let mut joiner = LinkHandle::join(format!("127.0.0.1:{}", host.port()), None);
    let host_link = host.take_session_link().expect("link");
    let joiner_link = joiner.take_session_link().expect("link");
    wait_for("the link", || {
        host.status() == LinkStatus::Linked && joiner.status() == LinkStatus::Linked
    });
    let master_program = master_code();
    let slave_program = slave_code();
    let master = Console::start(
        &[
            Patch {
                address: ENTRY_POINT,
                bytes: &ENTRY,
            },
            Patch {
                address: PROGRAM_START,
                bytes: &master_program,
            },
        ],
        host_link,
    );
    let slave = Console::start(
        &[
            Patch {
                address: ENTRY_POINT,
                bytes: &ENTRY,
            },
            Patch {
                address: SERIAL_VECTOR,
                bytes: &VECTOR,
            },
            Patch {
                address: PROGRAM_START,
                bytes: &slave_program,
            },
            Patch {
                address: HANDLER_START,
                bytes: &HANDLER,
            },
        ],
        joiner_link,
    );
    wait_for("the slave to log a byte", || {
        slave.byte(LOG_ADDR).is_some_and(|byte| byte != 0)
    });

    slave
        .commands
        .send(Command::SetPaused(true))
        .expect("pause");
    let at_pause = slave.refreshed_snapshot();
    let started = Instant::now();
    while started.elapsed() < PAUSE_TRAFFIC {
        slave
            .commands
            .send(Command::SetButtons(gb_core::Buttons::empty()))
            .expect("buttons");
        thread::sleep(POLL);
    }
    let later = slave.refreshed_snapshot();

    assert_eq!(later.cpu, at_pause.cpu);
    assert_eq!(later.memory, at_pause.memory);
    master.stop();
    slave.stop();
    host.close();
    joiner.close();
}
