use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use eframe::egui;
use gb_core::{Buttons, CartridgeError, CartridgeHeader, GameBoy, Model};
use gb_host::clock::restore_rtc;
use gb_host::frame::FRAME_BYTE_LEN;
use gb_host::slot::{SLOT_COUNT, Slot};

use crate::audio::AudioOutput;
use crate::battery::{self, LoadedSave};
use crate::debugger::{DebugCommand, DebugSnapshot, SharedSnapshot};
use crate::link::SessionLink;
use crate::link::pump::Pump;
use crate::session::{AudioState, BatteryState, Command, SaveFiles, Session, UiLink, lock};
use crate::slots::{Notice, SharedNotice, SlotFiles};

const DEFAULT_SAMPLE_RATE: u32 = 48_000;

#[derive(Debug)]
pub enum StartError {
    Io(std::io::Error),
    Cartridge(CartridgeError),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Io(err) => write!(f, "failed to read ROM: {err}"),
            StartError::Cartridge(err) => write!(f, "invalid ROM: {err:?}"),
        }
    }
}

fn build_machine(
    rom: Vec<u8>,
    ram: Vec<u8>,
    sample_rate: u32,
    colorize_monochrome: bool,
) -> Result<GameBoy<Vec<u8>, Vec<u8>>, CartridgeError> {
    if colorize_monochrome {
        GameBoy::with_model(rom, ram, sample_rate, Model::Cgb)
    } else {
        GameBoy::new(rom, ram, sample_rate)
    }
}

pub struct EmulatorHandle {
    tx: Sender<Command>,
    frame: Arc<Mutex<Vec<u8>>>,
    save_warning: Arc<Mutex<Option<String>>>,
    notice: SharedNotice,
    slots: SlotFiles,
    paused: Arc<AtomicBool>,
    debug: SharedSnapshot,
    _audio: Option<AudioOutput>,
    join: Option<JoinHandle<()>>,
}

impl EmulatorHandle {
    pub fn start(
        rom_path: &Path,
        ctx: Option<egui::Context>,
        colorize_monochrome: bool,
    ) -> Result<Self, StartError> {
        let rom = std::fs::read(rom_path).map_err(StartError::Io)?;
        let header = CartridgeHeader::parse(&rom).map_err(StartError::Cartridge)?;
        let ram_size = header.ram_size();
        let save_path = battery::save_path(rom_path);
        let LoadedSave {
            data: ram,
            rtc: loaded_rtc,
            can_save,
            warning: initial_warning,
            resolved_path,
        } = if header.has_battery() && (ram_size > 0 || header.has_rtc()) {
            battery::load(&save_path, ram_size, header.has_rtc())
        } else {
            LoadedSave {
                data: vec![0; ram_size],
                rtc: None,
                can_save: false,
                warning: None,
                resolved_path: save_path,
            }
        };
        let last_saved = ram.clone();
        let (audio_output, audio_state, sample_rate) = match AudioOutput::open() {
            Ok((output, producer)) => {
                let rate = output.sample_rate();
                let state = AudioState::new(producer, output.flags(), rate);
                (Some(output), Some(state), rate)
            }
            Err(err) => {
                eprintln!("failed to open audio output: {err}");
                (None, None, DEFAULT_SAMPLE_RATE)
            }
        };
        let mut gb = build_machine(rom, ram, sample_rate, colorize_monochrome)
            .map_err(StartError::Cartridge)?;
        if let Some(rtc) = loaded_rtc {
            restore_rtc(&mut gb, rtc, battery::unix_timestamp_now());
        }

        let frame = Arc::new(Mutex::new(vec![0; FRAME_BYTE_LEN]));
        let save_warning = Arc::new(Mutex::new(initial_warning));
        let (tx, rx) = mpsc::channel();
        let battery = can_save
            .then(|| BatteryState::new(resolved_path, &last_saved, Arc::clone(&save_warning)));

        let paused = Arc::new(AtomicBool::new(false));
        let debug = SharedSnapshot::default();
        let notice = SharedNotice::default();
        let slots = SlotFiles::new(rom_path);
        let ui = UiLink::new(
            Arc::clone(&frame),
            Arc::clone(&paused),
            Arc::clone(&debug),
            Arc::clone(&notice),
            ctx,
        );
        let files = SaveFiles {
            battery,
            slots: slots.clone(),
        };
        let join = thread::spawn(move || Session::new(gb, rx, ui, files, audio_state).run());

        Ok(Self {
            tx,
            frame,
            save_warning,
            notice,
            slots,
            paused,
            debug,
            _audio: audio_output,
            join: Some(join),
        })
    }

    pub fn save_warning(&self) -> Option<String> {
        lock(&self.save_warning).clone()
    }

    pub(crate) fn take_notice(&self) -> Option<Notice> {
        lock(&self.notice).take()
    }

    pub(crate) fn slot_times(&self) -> [Option<u64>; SLOT_COUNT] {
        self.slots.saved_times()
    }

    pub(crate) fn save_state(&self, slot: Slot) {
        let _ = self.tx.send(Command::SaveState(slot));
    }

    pub(crate) fn load_state(&self, slot: Slot) {
        let _ = self.tx.send(Command::LoadState(slot));
    }

    pub(crate) fn attach_link(&self, link: SessionLink) {
        let _ = self.tx.send(Command::AttachLink(Pump::new(link)));
    }

    pub(crate) fn detach_link(&self) {
        let _ = self.tx.send(Command::DetachLink);
    }

    pub fn set_buttons(&self, buttons: Buttons) {
        let _ = self.tx.send(Command::SetButtons(buttons));
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
        let _ = self.tx.send(Command::SetPaused(paused));
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub(crate) fn debug_command(&self, command: DebugCommand) {
        let _ = self.tx.send(Command::Debug(command));
    }

    pub(crate) fn debug_snapshot(&self) -> Option<Arc<DebugSnapshot>> {
        lock(&self.debug).clone()
    }

    pub fn copy_frame(&self, out: &mut Vec<u8>) {
        out.clone_from(&lock(&self.frame));
    }

    pub fn stop(&mut self) -> Option<String> {
        let _ = self.tx.send(Command::Stop);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        self.save_warning()
    }
}

impl Drop for EmulatorHandle {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use gb_core::{RTC_REGISTER_COUNT, RtcState};

    use super::*;
    use crate::test_support::unique_temp_dir;

    const ROM_LEN: usize = 32 * 1024;
    const ENTRY_POINT: usize = 0x0100;
    const CARTRIDGE_TYPE_ADDR: usize = 0x0147;
    const ROM_SIZE_ADDR: usize = 0x0148;
    const RAM_SIZE_ADDR: usize = 0x0149;
    const CHECKSUM_START: usize = 0x0134;
    const CHECKSUM_END: usize = 0x014C;
    const HEADER_CHECKSUM_ADDR: usize = 0x014D;
    const TYPE_MBC1_RAM_BATTERY: u8 = 0x03;
    const TYPE_MBC3_TIMER_RAM_BATTERY: u8 = 0x10;
    const ROM_SIZE_32_KIB: u8 = 0x00;
    const RAM_SIZE_8_KIB: u8 = 0x02;
    const RAM_LEN: usize = 8 * 1024;
    const FIRST_RAM_BYTE: u8 = 0x42;
    const SECOND_RAM_BYTE: u8 = 0xBE;
    const LD_A_IMM: u8 = 0x3E;
    const LD_ADDR_A: u8 = 0xEA;
    const JR: u8 = 0x18;
    const JR_SELF_OFFSET: u8 = 0xFE;
    const RAM_ENABLE_VALUE: u8 = 0x0A;
    const RAM_ENABLE_ADDR: u16 = 0x0000;
    const EXTERNAL_RAM_START: u16 = 0xA000;
    const SECONDS_PER_MINUTE: u64 = 60;
    const SECONDS_PER_HOUR: u64 = 3_600;
    const SECONDS_PER_DAY: u64 = 86_400;
    const BUTTON_POLL: [u8; 10] = [
        LD_A_IMM,
        SELECT_BUTTONS,
        LDH_ADDR_A,
        P1_ADDR,
        LDH_A_ADDR,
        P1_ADDR,
        BIT_0_A_PREFIX,
        BIT_0_A,
        JR_NZ,
        JR_NZ_BACK_TO_POLL,
    ];
    const SELECT_BUTTONS: u8 = 0x10;
    const P1_ADDR: u8 = 0x00;
    const LDH_ADDR_A: u8 = 0xE0;
    const LDH_A_ADDR: u8 = 0xF0;
    const BIT_0_A_PREFIX: u8 = 0xCB;
    const BIT_0_A: u8 = 0x47;
    const JR_NZ: u8 = 0x20;
    const JR_NZ_BACK_TO_POLL: u8 = 0xF6;
    const SYNC_SLOT: Slot = Slot::ALL[3];
    const DAMAGED_STATE_SLOT_FILE: &[u8] = b"GBSL\0\0\0\0\0\0\0\0GBST not really a state";
    const GARBAGE_SLOT_FILE: &[u8] = b"this is not a save state";
    const POLL_INTERVAL: Duration = Duration::from_millis(5);
    const WAIT_TIMEOUT: Duration = Duration::from_secs(2);

    fn store_byte(value: u8, addr: u16) -> [u8; 5] {
        let [low, high] = addr.to_le_bytes();
        [LD_A_IMM, value, LD_ADDR_A, low, high]
    }

    fn build_battery_rom(cartridge_type: u8) -> Vec<u8> {
        let code = [
            store_byte(RAM_ENABLE_VALUE, RAM_ENABLE_ADDR),
            store_byte(FIRST_RAM_BYTE, EXTERNAL_RAM_START),
            store_byte(SECOND_RAM_BYTE, EXTERNAL_RAM_START + 1),
        ]
        .concat();
        finish_rom(&[code, vec![JR, JR_SELF_OFFSET]].concat(), cartridge_type)
    }

    fn build_button_rom(cartridge_type: u8) -> Vec<u8> {
        let code = [
            store_byte(RAM_ENABLE_VALUE, RAM_ENABLE_ADDR).to_vec(),
            store_byte(FIRST_RAM_BYTE, EXTERNAL_RAM_START).to_vec(),
            BUTTON_POLL.to_vec(),
            store_byte(SECOND_RAM_BYTE, EXTERNAL_RAM_START).to_vec(),
            vec![JR, JR_SELF_OFFSET],
        ]
        .concat();
        finish_rom(&code, cartridge_type)
    }

    fn finish_rom(code: &[u8], cartridge_type: u8) -> Vec<u8> {
        let mut rom = vec![0; ROM_LEN];
        rom[ENTRY_POINT..ENTRY_POINT + code.len()].copy_from_slice(code);
        rom[CARTRIDGE_TYPE_ADDR] = cartridge_type;
        rom[ROM_SIZE_ADDR] = ROM_SIZE_32_KIB;
        rom[RAM_SIZE_ADDR] = RAM_SIZE_8_KIB;
        let mut checksum: u8 = 0;
        for &byte in &rom[CHECKSUM_START..=CHECKSUM_END] {
            checksum = checksum.wrapping_sub(byte).wrapping_sub(1);
        }
        rom[HEADER_CHECKSUM_ADDR] = checksum;
        rom
    }

    fn wait_for_first_frame(handle: &EmulatorHandle) {
        let start = Instant::now();
        let mut frame_buf = Vec::new();
        loop {
            handle.copy_frame(&mut frame_buf);
            if frame_buf.iter().any(|&b| b != 0) {
                break;
            }
            assert!(
                start.elapsed() < WAIT_TIMEOUT,
                "timed out waiting for first frame"
            );
            thread::sleep(POLL_INTERVAL);
        }
    }

    #[test]
    fn emulator_thread_writes_battery_save_on_stop() {
        let dir = unique_temp_dir("emu_test");
        let rom_path = dir.join("test.gb");
        std::fs::write(&rom_path, build_battery_rom(TYPE_MBC1_RAM_BATTERY)).expect("write rom");

        let mut handle = EmulatorHandle::start(&rom_path, None, false).expect("start emulator");
        wait_for_first_frame(&handle);
        handle.stop();

        let sav = std::fs::read(battery::save_path(&rom_path)).expect("read sav");
        assert_eq!(sav.len(), RAM_LEN);
        assert_eq!(sav[0], FIRST_RAM_BYTE);
        assert_eq!(sav[1], SECOND_RAM_BYTE);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn expect_notice(handle: &EmulatorHandle) -> Notice {
        let start = Instant::now();
        loop {
            if let Some(notice) = handle.take_notice() {
                return notice;
            }
            assert!(
                start.elapsed() < WAIT_TIMEOUT,
                "timed out waiting for a notice"
            );
            thread::sleep(POLL_INTERVAL);
        }
    }

    fn battery_byte(path: &Path) -> Option<u8> {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| bytes.first().copied())
    }

    fn wait_until_battery_byte(handle: &EmulatorHandle, path: &Path, expected: u8) {
        let start = Instant::now();
        loop {
            handle.set_paused(true);
            handle.save_state(SYNC_SLOT);
            assert!(!expect_notice(handle).failed);
            if battery_byte(path) == Some(expected) {
                return;
            }
            assert!(
                start.elapsed() < WAIT_TIMEOUT,
                "timed out waiting for the battery save"
            );
            handle.set_paused(false);
            thread::sleep(POLL_INTERVAL);
        }
    }

    #[test]
    fn state_slots_restore_the_machine_and_keep_the_battery_backup() {
        let dir = unique_temp_dir("emu_slot_test");
        let rom_path = dir.join("slots.gb");
        std::fs::write(&rom_path, build_button_rom(TYPE_MBC1_RAM_BATTERY)).expect("write rom");
        let sav_path = battery::save_path(&rom_path);
        let backup_path = battery::before_load_path(&sav_path, 1);
        let slots = SlotFiles::new(&rom_path);
        let saved_slot = Slot::new(1).expect("slot 1");
        let broken_slot = Slot::new(3).expect("slot 3");
        let damaged_slot = Slot::new(2).expect("slot 2");

        let mut handle = EmulatorHandle::start(&rom_path, None, false).expect("start emulator");
        wait_for_first_frame(&handle);
        handle.set_paused(true);
        handle.save_state(saved_slot);
        assert!(!expect_notice(&handle).failed);
        assert!(slots.saved_times()[saved_slot.index()].is_some());

        handle.set_buttons(Buttons::A);
        handle.set_paused(false);
        wait_until_battery_byte(&handle, &sav_path, SECOND_RAM_BYTE);

        std::fs::write(slots.path(broken_slot), GARBAGE_SLOT_FILE).expect("write broken slot");
        handle.load_state(broken_slot);
        assert!(expect_notice(&handle).failed);
        assert!(!backup_path.exists());

        std::fs::write(slots.path(damaged_slot), DAMAGED_STATE_SLOT_FILE).expect("write damaged");
        handle.load_state(damaged_slot);
        assert!(expect_notice(&handle).failed);
        assert!(!backup_path.exists());

        handle.load_state(saved_slot);
        assert!(!expect_notice(&handle).failed);
        assert_eq!(battery_byte(&backup_path), Some(SECOND_RAM_BYTE));
        handle.load_state(saved_slot);
        assert!(!expect_notice(&handle).failed);
        handle.stop();

        assert_eq!(battery_byte(&backup_path), Some(SECOND_RAM_BYTE));
        assert!(!battery::before_load_path(&sav_path, 2).exists());
        assert_eq!(battery_byte(&sav_path), Some(FIRST_RAM_BYTE));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn colorize_option_runs_a_monochrome_rom_in_compatibility_mode() {
        let machine = |colorize| {
            build_machine(
                build_battery_rom(TYPE_MBC1_RAM_BATTERY),
                vec![0; RAM_LEN],
                DEFAULT_SAMPLE_RATE,
                colorize,
            )
            .expect("build machine")
        };

        assert_eq!(machine(false).model(), Model::Dmg);
        assert!(!machine(false).is_compatibility_mode());
        assert_eq!(machine(true).model(), Model::Cgb);
        assert!(machine(true).is_compatibility_mode());
    }

    fn rtc_total_seconds(rtc: RtcState) -> u64 {
        u64::from(rtc.days) * SECONDS_PER_DAY
            + u64::from(rtc.hours) * SECONDS_PER_HOUR
            + u64::from(rtc.minutes) * SECONDS_PER_MINUTE
            + u64::from(rtc.seconds)
    }

    #[test]
    fn mbc3_rtc_save_roundtrip_advances_elapsed_time() {
        const PAST_SECONDS: u64 = 3_605;
        const TOLERANCE_SECONDS: u64 = 30;
        const INITIAL_RTC: RtcState = RtcState {
            seconds: 10,
            minutes: 20,
            hours: 4,
            days: 12,
            halted: false,
            day_carry: false,
            latched: [0; RTC_REGISTER_COUNT],
            sub_second: 0,
        };
        let dir = unique_temp_dir("emu_rtc_test");
        let rom_path = dir.join("rtc.gb");
        std::fs::write(&rom_path, build_battery_rom(TYPE_MBC3_TIMER_RAM_BATTERY))
            .expect("write rom");

        let sav_path = battery::save_path(&rom_path);
        let past_ts = battery::unix_timestamp_now().saturating_sub(PAST_SECONDS);
        battery::store_with_rtc(&sav_path, &vec![0u8; RAM_LEN], Some(INITIAL_RTC), past_ts)
            .expect("write initial rtc save");

        let mut handle = EmulatorHandle::start(&rom_path, None, false).expect("start emulator");
        wait_for_first_frame(&handle);
        handle.stop();

        let loaded = battery::load(&sav_path, RAM_LEN, true);
        let saved_rtc = loaded.rtc.expect("rtc footer present").state;
        let expected_min = rtc_total_seconds(INITIAL_RTC) + PAST_SECONDS;
        let actual = rtc_total_seconds(saved_rtc);
        assert!(
            (expected_min..=expected_min + TOLERANCE_SECONDS).contains(&actual),
            "expected RTC seconds in {expected_min}..={}, got {actual}",
            expected_min + TOLERANCE_SECONDS
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
