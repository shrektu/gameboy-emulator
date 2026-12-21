use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};

use gb_host::test_rom::{RAM_SIZE_NONE, TYPE_ROM_ONLY, build_rom};

use super::protocol::{FRAME_LEN, Message};
use super::pump::{Pump, PumpState};
use super::{LINK_TIMEOUT, LinkHandle, LinkStatus, NetEvent, SessionLink};
use crate::session::Machine;

const LOCAL_PORT: u16 = 0;
const SAMPLE_RATE: u32 = 48_000;
const ENTRY_POINT: usize = 0x0100;
const RESULT_ADDR: u16 = 0xC000;
const NO_RESULT: u8 = 0x00;
const MASTER_BYTE: u8 = 0x11;
const SLAVE_BYTE: u8 = 0x22;
const DISCONNECTED: u8 = 0xFF;
const NO_TIME: u64 = 0;
const WAIT: Duration = Duration::from_secs(5);
const STEPS_PER_PUMP: u32 = 64;

struct Pair {
    host: LinkHandle,
    joiner: LinkHandle,
    host_link: SessionLink,
    joiner_link: SessionLink,
}

fn connect() -> Pair {
    let mut host = LinkHandle::host(LOCAL_PORT, None).expect("listen on an ephemeral port");
    let mut joiner = LinkHandle::join(format!("127.0.0.1:{}", host.port()), None);
    let host_link = host.take_session_link().expect("host session link");
    let joiner_link = joiner.take_session_link().expect("joiner session link");
    wait_until_linked(&host);
    wait_until_linked(&joiner);
    Pair {
        host,
        joiner,
        host_link,
        joiner_link,
    }
}

fn wait_until_linked(handle: &LinkHandle) {
    let started = Instant::now();
    while handle.status() != LinkStatus::Linked {
        assert!(started.elapsed() < WAIT, "the link never came up");
        thread::sleep(Duration::from_millis(1));
    }
}

fn transfer(byte: u8) -> NetEvent {
    NetEvent::Transfer {
        byte,
        time: NO_TIME,
    }
}

fn expect(link: &SessionLink, wanted: NetEvent) {
    let started = Instant::now();
    loop {
        let left = WAIT.saturating_sub(started.elapsed());
        match link.wait(left) {
            super::Polled::Event(event) if event == wanted => return,
            super::Polled::Event(_) => {}
            super::Polled::Empty | super::Polled::Gone => panic!("never saw {wanted:?}"),
        }
    }
}

fn program(sb: u8, sc: u8) -> Vec<u8> {
    vec![
        0x3E, sb, 0xEA, 0x01, 0xFF, 0x3E, sc, 0xEA, 0x02, 0xFF, 0xFA, 0x02, 0xFF, 0xCB, 0x7F, 0x20,
        0xF9, 0xFA, 0x01, 0xFF, 0xEA, 0x00, 0xC0, 0x18, 0xFE,
    ]
}

fn machine(program: &[u8], pump: &mut Pump) -> Machine {
    let mut rom = build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE);
    rom[ENTRY_POINT..ENTRY_POINT + program.len()].copy_from_slice(program);
    let mut gb = Machine::new(rom, Vec::new(), SAMPLE_RATE).expect("build machine");
    assert_eq!(pump.pump(&mut gb), PumpState::Active);
    gb
}

fn run_linked(gb: &mut Machine, pump: &mut Pump) -> PumpState {
    for _ in 0..STEPS_PER_PUMP {
        gb.step();
    }
    pump.pump(gb)
}

fn finished(gb: &Machine) -> bool {
    gb.peek(RESULT_ADDR) != NO_RESULT
}

#[test]
fn partners_exchange_a_byte_both_ways_over_tcp() {
    let pair = connect();

    pair.host_link.send_transfer(MASTER_BYTE, NO_TIME);
    expect(&pair.joiner_link, transfer(MASTER_BYTE));
    pair.joiner_link.send_reply(SLAVE_BYTE);
    expect(&pair.host_link, NetEvent::Answer(SLAVE_BYTE));

    pair.joiner_link.send_transfer(MASTER_BYTE, NO_TIME);
    expect(&pair.host_link, transfer(MASTER_BYTE));
    pair.host_link.send_reply(SLAVE_BYTE);
    expect(&pair.joiner_link, NetEvent::Answer(SLAVE_BYTE));

    pair.host.close();
    expect(&pair.joiner_link, NetEvent::Lost);
    assert_eq!(pair.joiner.status(), LinkStatus::Lost);
    pair.joiner.close();
}

#[test]
fn crossed_transfers_swap_bytes() {
    let pair = connect();

    pair.host_link.send_transfer(MASTER_BYTE, NO_TIME);
    expect(&pair.joiner_link, transfer(MASTER_BYTE));
    pair.joiner_link.send_transfer(SLAVE_BYTE, NO_TIME);
    pair.joiner_link.send_reply(SLAVE_BYTE);

    expect(&pair.joiner_link, NetEvent::Answer(MASTER_BYTE));
    expect(&pair.host_link, NetEvent::Answer(SLAVE_BYTE));
    pair.host.close();
    pair.joiner.close();
}

#[test]
fn two_consoles_exchange_data_through_the_link() {
    let pair = connect();
    let (mut host_pump, mut joiner_pump) = (Pump::new(pair.host_link), Pump::new(pair.joiner_link));
    let mut master = machine(&program(MASTER_BYTE, 0x81), &mut host_pump);
    let mut slave = machine(&program(SLAVE_BYTE, 0x80), &mut joiner_pump);
    let started = Instant::now();

    while !(finished(&master) && finished(&slave)) {
        assert!(started.elapsed() < WAIT, "the consoles never finished");
        run_linked(&mut master, &mut host_pump);
        run_linked(&mut slave, &mut joiner_pump);
    }

    assert_eq!(master.peek(RESULT_ADDR), SLAVE_BYTE);
    assert_eq!(slave.peek(RESULT_ADDR), MASTER_BYTE);
    pair.host.close();
    pair.joiner.close();
}

#[test]
fn dropped_partner_completes_a_waiting_master_with_ff() {
    let pair = connect();
    let mut host_pump = Pump::new(pair.host_link);
    let mut master = machine(&program(MASTER_BYTE, 0x81), &mut host_pump);
    pair.joiner.close();
    let started = Instant::now();

    while !finished(&master) {
        assert!(started.elapsed() < LINK_TIMEOUT * 2, "the master hung");
        run_linked(&mut master, &mut host_pump);
    }

    assert_eq!(master.peek(RESULT_ADDR), DISCONNECTED);
    pair.host.close();
}

#[test]
fn silent_partner_times_out_a_waiting_master() {
    let pair = connect();
    let mut host_pump = Pump::new(pair.host_link);
    let mut master = machine(&program(MASTER_BYTE, 0x81), &mut host_pump);
    let started = Instant::now();

    while !finished(&master) {
        assert!(started.elapsed() < LINK_TIMEOUT * 3, "the master hung");
        run_linked(&mut master, &mut host_pump);
        thread::sleep(Duration::from_millis(1));
    }

    assert!(started.elapsed() >= LINK_TIMEOUT);
    assert_eq!(master.peek(RESULT_ADDR), DISCONNECTED);
    assert_eq!(pair.host.status(), LinkStatus::Lost);
    pair.host.close();
    pair.joiner.close();
}

#[test]
fn a_second_transfer_before_an_answer_ends_the_link() {
    let mut host = LinkHandle::host(LOCAL_PORT, None).expect("listen");
    let link = host.take_session_link().expect("session link");
    let mut peer = TcpStream::connect(("127.0.0.1", host.port())).expect("connect");
    peer.write_all(&Message::hello().encode()).expect("hello");
    let mut reply = [0u8; FRAME_LEN];
    peer.read_exact(&mut reply).expect("hello back");
    wait_until_linked(&host);

    peer.write_all(
        &Message::Transfer {
            byte: MASTER_BYTE,
            time: NO_TIME,
        }
        .encode(),
    )
    .expect("first transfer");
    peer.write_all(
        &Message::Transfer {
            byte: SLAVE_BYTE,
            time: NO_TIME,
        }
        .encode(),
    )
    .expect("second transfer");

    expect(&link, NetEvent::Lost);
    assert_eq!(host.status(), LinkStatus::Lost);
    host.close();
}
