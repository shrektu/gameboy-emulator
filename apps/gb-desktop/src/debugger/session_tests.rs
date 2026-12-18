use std::collections::BTreeSet;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use gb_core::{Buttons, CpuMode};
use gb_host::test_rom::{RAM_SIZE_NONE, TYPE_ROM_ONLY, build_rom};

use super::{DebugCommand, DebugSnapshot};
use crate::emulator::EmulatorHandle;
use crate::test_support::unique_temp_dir;

const ENTRY_POINT: usize = 0x0100;
const SUBROUTINE: usize = 0x0200;
const CALL: u8 = 0xCD;
const NOP: u8 = 0x00;
const RET: u8 = 0xC9;
const JR: u8 = 0x18;
const HALT: u8 = 0x76;
const LD_A_N: u8 = 0x3E;
const LDH_N_A: u8 = 0xE0;
const LDH_A_N: u8 = 0xF0;
const CB_PREFIX: u8 = 0xCB;
const BIT_0_A: u8 = 0x47;
const JR_NZ: u8 = 0x20;
const P1_REGISTER: u8 = 0x00;
const P1_SELECT_BUTTONS: u8 = 0x10;
const LOOP_BACK_OFFSET: u8 = 0xFA;
const SELF_LOOP_OFFSET: u8 = 0xFE;
const CALL_ADDR: u16 = 0x0100;
const RETURN_ADDR: u16 = 0x0103;
const SUBROUTINE_ADDR: u16 = 0x0200;
const AFTER_HALT_ADDR: u16 = 0x010B;
const POLL_INTERVAL: Duration = Duration::from_millis(2);
const WAIT_TIMEOUT: Duration = Duration::from_secs(10);
const FRAMES_TO_OBSERVE: usize = 3;

fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < WAIT_TIMEOUT,
            "timed out waiting for {what}"
        );
        thread::sleep(POLL_INTERVAL);
    }
}

fn start_with(code: &[u8], subroutine: &[u8]) -> EmulatorHandle {
    let mut rom = build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE);
    rom[ENTRY_POINT..ENTRY_POINT + code.len()].copy_from_slice(code);
    rom[SUBROUTINE..SUBROUTINE + subroutine.len()].copy_from_slice(subroutine);
    let dir = unique_temp_dir("debugger");
    let path = dir.join("debug.gb");
    std::fs::write(&path, rom).expect("write rom");
    EmulatorHandle::start(&path, None, false).expect("start emulator")
}

fn call_loop() -> EmulatorHandle {
    let call = SUBROUTINE_ADDR.to_le_bytes();
    let code = [CALL, call[0], call[1], NOP, JR, LOOP_BACK_OFFSET];
    start_with(&code, &[NOP, RET])
}

fn breakpoints(addrs: &[u16]) -> DebugCommand {
    DebugCommand::Attach(addrs.iter().copied().collect::<BTreeSet<u16>>())
}

fn snapshot(handle: &EmulatorHandle) -> Option<Arc<DebugSnapshot>> {
    handle.debug_snapshot()
}

fn wait_for_stop_at(handle: &EmulatorHandle, pc: u16) -> Arc<DebugSnapshot> {
    wait_until("a stop at the address", || {
        handle.is_paused() && snapshot(handle).is_some_and(|s| s.cpu.pc == pc)
    });
    snapshot(handle).expect("snapshot published")
}

fn wait_for_new_frames(
    handle: &EmulatorHandle,
    baseline: Option<Arc<DebugSnapshot>>,
    count: usize,
) {
    let mut seen = baseline;
    let mut fresh = 0;
    wait_until("new frames", || {
        let now = snapshot(handle);
        let changed = match (&seen, &now) {
            (Some(old), Some(new)) => !Arc::ptr_eq(old, new),
            (None, Some(_)) => true,
            _ => false,
        };
        if changed {
            seen = now;
            fresh += 1;
        }
        fresh >= count
    });
}

#[test]
fn breakpoint_step_and_step_over_follow_the_call_stack() {
    let mut handle = call_loop();
    handle.debug_command(breakpoints(&[CALL_ADDR]));
    let at_call = wait_for_stop_at(&handle, CALL_ADDR);

    handle.debug_command(DebugCommand::Step);
    wait_until("step into the subroutine", || {
        snapshot(&handle).is_some_and(|s| s.cpu.pc == SUBROUTINE_ADDR)
    });
    assert!(handle.is_paused());

    handle.set_paused(false);
    wait_for_stop_at(&handle, CALL_ADDR);

    handle.debug_command(DebugCommand::StepOver);
    let after = wait_for_stop_at(&handle, RETURN_ADDR);
    assert_eq!(after.cpu.sp, at_call.cpu.sp);

    handle.debug_command(DebugCommand::Detach);
    handle.set_paused(false);
    handle.debug_command(breakpoints(&[]));
    wait_for_new_frames(&handle, snapshot(&handle), FRAMES_TO_OBSERVE);
    assert!(!handle.is_paused());
    handle.stop();
}

fn halt_after_button_press() -> EmulatorHandle {
    let call = SUBROUTINE_ADDR.to_le_bytes();
    let code = [
        LD_A_N,
        P1_SELECT_BUTTONS,
        LDH_N_A,
        P1_REGISTER,
        LDH_A_N,
        P1_REGISTER,
        CB_PREFIX,
        BIT_0_A,
        JR_NZ,
        LOOP_BACK_OFFSET,
        HALT,
        CALL,
        call[0],
        call[1],
        JR,
        SELF_LOOP_OFFSET,
    ];
    start_with(&code, &[RET])
}

#[test]
fn breakpoint_after_halt_stops_once() {
    let mut handle = halt_after_button_press();
    handle.debug_command(breakpoints(&[AFTER_HALT_ADDR]));
    wait_until("the debugger to attach", || snapshot(&handle).is_some());
    handle.set_buttons(Buttons::A);
    let halted = wait_for_stop_at(&handle, AFTER_HALT_ADDR);
    assert_eq!(halted.cpu.mode, CpuMode::Halted);

    let before_step = snapshot(&handle);
    handle.debug_command(DebugCommand::StepOver);
    wait_for_new_frames(&handle, before_step, 1);
    assert!(handle.is_paused());
    assert_eq!(snapshot(&handle).expect("snapshot").cpu.pc, AFTER_HALT_ADDR);

    handle.set_paused(false);
    wait_for_new_frames(&handle, snapshot(&handle), FRAMES_TO_OBSERVE);
    assert!(!handle.is_paused());
    handle.stop();
}
