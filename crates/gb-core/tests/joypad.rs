#[allow(dead_code)]
mod common;

use gb_core::Buttons;

const ROM_SIZE: usize = 32 * 1024;
const JOYPAD_VECTOR: u16 = 0x0060;
const ENTRY_POINT: u16 = 0x0100;
const HEADER_CHECKSUM_START: usize = 0x0134;
const HEADER_CHECKSUM: usize = 0x014D;
const PROGRAM_START: u16 = 0x0150;
const SEND_ADDR: u16 = 0x0200;
const SEND_LO: u8 = SEND_ADDR.to_le_bytes()[0];
const SEND_HI: u8 = SEND_ADDR.to_le_bytes()[1];
const JP_NN: u8 = 0xC3;
const P1_SELECT_BUTTONS: u8 = 0x10;
const P1_SELECT_NONE: u8 = 0x30;
const MAX_T_CYCLES: u64 = common::T_CYCLES_PER_SECOND / 100;

const SEND_SUBROUTINE: [u8; 16] = [
    0xEA, 0x01, 0xFF, 0x3E, 0x81, 0xEA, 0x02, 0xFF, 0xFA, 0x02, 0xFF, 0xCB, 0x7F, 0x20, 0xF9, 0xC9,
];
const JOYPAD_HANDLER: [u8; 6] = [0x3E, 0x60, 0xCD, SEND_LO, SEND_HI, 0xD9];

fn place(rom: &mut [u8], address: u16, bytes: &[u8]) {
    let start = usize::from(address);
    rom[start..start + bytes.len()].copy_from_slice(bytes);
}

fn build_rom(program: &[u8], joypad_handler: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; ROM_SIZE];
    let [program_lo, program_hi] = PROGRAM_START.to_le_bytes();
    place(&mut rom, JOYPAD_VECTOR, joypad_handler);
    place(&mut rom, ENTRY_POINT, &[JP_NN, program_lo, program_hi]);
    place(&mut rom, PROGRAM_START, program);
    place(&mut rom, SEND_ADDR, &SEND_SUBROUTINE);

    let mut checksum: u8 = 0;
    for &byte in &rom[HEADER_CHECKSUM_START..HEADER_CHECKSUM] {
        checksum = checksum.wrapping_sub(byte).wrapping_sub(1);
    }
    rom[HEADER_CHECKSUM] = checksum;
    rom
}

#[test]
fn p1_selects_dpad_and_buttons() {
    let program = [
        0x3E, 0x20, 0xEA, 0x00, 0xFF, 0xFA, 0x00, 0xFF, 0xCD, SEND_LO, SEND_HI, 0x3E, 0x10, 0xEA,
        0x00, 0xFF, 0xFA, 0x00, 0xFF, 0xCD, SEND_LO, SEND_HI, 0x76,
    ];
    let mut gb = common::game_boy(build_rom(&program, &[]));
    gb.set_buttons(Buttons::LEFT | Buttons::A);

    let output = common::run_serial(&mut gb, MAX_T_CYCLES, |out| out.len() == 2);

    assert_eq!(output, [0xED, 0xDE]);
}

fn serial_after_start_press(p1_select: u8) -> Vec<u8> {
    let program = [
        0x3E, p1_select, 0xEA, 0x00, 0xFF, 0x3E, 0x10, 0xEA, 0xFF, 0xFF, 0xAF, 0xEA, 0x0F, 0xFF,
        0xFB, 0x76, 0x18, 0xFE,
    ];
    let mut gb = common::game_boy(build_rom(&program, &JOYPAD_HANDLER));

    let before_press = common::run_serial(&mut gb, MAX_T_CYCLES, |_| false);
    assert!(before_press.is_empty());

    gb.set_buttons(Buttons::START);
    common::run_serial(&mut gb, MAX_T_CYCLES, |_| false)
}

#[test]
fn pressing_button_requests_joypad_interrupt() {
    assert_eq!(serial_after_start_press(P1_SELECT_BUTTONS), [0x60]);
}

#[test]
fn pressing_button_with_no_group_selected_requests_no_interrupt() {
    assert!(serial_after_start_press(P1_SELECT_NONE).is_empty());
}
