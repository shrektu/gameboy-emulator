#[allow(dead_code)]
mod common;

use gb_core::GameBoy;

type Machine = GameBoy<Vec<u8>, Vec<u8>>;

const ROM_SIZE: usize = 32 * 1024;
const ENTRY_POINT: usize = 0x0100;
const PROGRAM_START: usize = 0x0150;
const JP_NN: u8 = 0xC3;
const RESULT_ADDR: u16 = 0xC000;
const MASTER_BYTE: u8 = 0x11;
const SLAVE_BYTE: u8 = 0x22;
const NO_RESULT: u8 = 0x00;
const DISCONNECTED: u8 = 0xFF;
const TRANSFER_T_CYCLES: u64 = 4096;
const MAX_T_CYCLES: u64 = 200_000;

fn program(sb: u8, sc: u8) -> Vec<u8> {
    vec![
        0x3E, sb, 0xEA, 0x01, 0xFF, 0x3E, sc, 0xEA, 0x02, 0xFF, 0xFA, 0x02, 0xFF, 0xCB, 0x7F, 0x20,
        0xF9, 0xFA, 0x01, 0xFF, 0xEA, 0x00, 0xC0, 0x18, 0xFE,
    ]
}

fn machine(program: &[u8]) -> Machine {
    let mut rom = vec![0u8; ROM_SIZE];
    let [lo, hi] = u16::try_from(PROGRAM_START).unwrap().to_le_bytes();
    rom[ENTRY_POINT..ENTRY_POINT + 3].copy_from_slice(&[JP_NN, lo, hi]);
    rom[PROGRAM_START..PROGRAM_START + program.len()].copy_from_slice(program);
    common::write_header_checksum(&mut rom);
    let mut gb = common::game_boy(rom);
    gb.set_link_attached(true);
    gb
}

fn master() -> Machine {
    machine(&program(MASTER_BYTE, 0x81))
}

fn slave() -> Machine {
    machine(&program(SLAVE_BYTE, 0x80))
}

fn relay(from: &mut Machine, to: &mut Machine) {
    if let Some(byte) = from.take_link_transfer() {
        let reply = to.receive_link_transfer(byte);
        from.receive_link_answer(reply);
    }
}

fn finished(gb: &Machine) -> bool {
    gb.peek(RESULT_ADDR) != NO_RESULT
}

fn run_pair(first: &mut Machine, second: &mut Machine) -> u64 {
    let mut elapsed = 0;
    while elapsed < MAX_T_CYCLES && !(finished(first) && finished(second)) {
        elapsed += u64::from(first.step());
        second.step();
        relay(first, second);
        relay(second, first);
    }
    elapsed
}

#[test]
fn master_and_slave_exchange_bytes() {
    let (mut a, mut b) = (master(), slave());

    let elapsed = run_pair(&mut a, &mut b);

    assert_eq!(a.peek(RESULT_ADDR), SLAVE_BYTE);
    assert_eq!(b.peek(RESULT_ADDR), MASTER_BYTE);
    assert!(elapsed >= TRANSFER_T_CYCLES);
}

#[test]
fn roles_can_be_swapped() {
    let (mut a, mut b) = (slave(), master());

    run_pair(&mut a, &mut b);

    assert_eq!(a.peek(RESULT_ADDR), MASTER_BYTE);
    assert_eq!(b.peek(RESULT_ADDR), SLAVE_BYTE);
}

#[test]
fn slave_that_is_not_ready_answers_with_disconnected_byte() {
    let (mut a, mut idle) = (master(), machine(&[0x18, 0xFE]));

    let mut elapsed = 0;
    while elapsed < MAX_T_CYCLES && !finished(&a) {
        elapsed += u64::from(a.step());
        relay(&mut a, &mut idle);
    }

    assert_eq!(a.peek(RESULT_ADDR), DISCONNECTED);
}

#[test]
fn detaching_releases_a_waiting_master() {
    let mut a = master();
    let mut elapsed = 0;
    while elapsed < MAX_T_CYCLES && a.take_link_transfer().is_none() {
        elapsed += u64::from(a.step());
    }
    for _ in 0..TRANSFER_T_CYCLES {
        a.step();
    }
    assert!(!finished(&a));

    a.set_link_attached(false);
    while elapsed < MAX_T_CYCLES && !finished(&a) {
        elapsed += u64::from(a.step());
    }

    assert_eq!(a.peek(RESULT_ADDR), DISCONNECTED);
}

#[test]
fn transfer_without_link_is_unchanged() {
    let mut gb = master();
    gb.set_link_attached(false);

    let output = common::run_serial(&mut gb, MAX_T_CYCLES, |out| !out.is_empty());

    assert_eq!(output, [MASTER_BYTE]);
    assert!(gb.take_link_transfer().is_none());
    while !finished(&gb) {
        gb.step();
    }
    assert_eq!(gb.peek(RESULT_ADDR), DISCONNECTED);
}

#[cfg(feature = "save-state")]
#[test]
fn loading_a_state_with_a_waiting_master_does_not_hang() {
    let mut gb = master();
    while gb.take_link_transfer().is_none() {
        gb.step();
    }
    let mut state = vec![0u8; gb_core::MAX_STATE_BYTES];
    for _ in 0..TRANSFER_T_CYCLES {
        gb.step();
    }
    let len = gb.save_state(&mut state).expect("save state");
    for _ in 0..TRANSFER_T_CYCLES {
        gb.step();
    }

    gb.load_state(&state[..len]).expect("load state");
    let mut elapsed = 0;
    while elapsed < MAX_T_CYCLES && !finished(&gb) {
        elapsed += u64::from(gb.step());
    }

    assert_eq!(gb.peek(RESULT_ADDR), DISCONNECTED);
}
