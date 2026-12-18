use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use eframe::egui;
use gb_core::{Buttons, CartridgeError, CartridgeHeader, GameBoy, Model};
use gb_host::clock::restore_rtc;
use gb_host::frame::FRAME_BYTE_LEN;

use crate::audio::AudioOutput;
use crate::battery::{self, LoadedSave};
use crate::debugger::{DebugCommand, DebugSnapshot, SharedSnapshot};
use crate::session::{AudioState, BatteryState, Command, Session, UiLink, lock};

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
        let ui = UiLink::new(
            Arc::clone(&frame),
            Arc::clone(&paused),
            Arc::clone(&debug),
            ctx,
        );
        let join = thread::spawn(move || Session::new(gb, rx, ui, battery, audio_state).run());

        Ok(Self {
            tx,
            frame,
            save_warning,
            paused,
            debug,
            _audio: audio_output,
            join: Some(join),
        })
    }

    pub fn save_warning(&self) -> Option<String> {
        lock(&self.save_warning).clone()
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
    const POLL_INTERVAL: Duration = Duration::from_millis(5);
    const WAIT_TIMEOUT: Duration = Duration::from_secs(2);

    fn store_byte(value: u8, addr: u16) -> [u8; 5] {
        let [low, high] = addr.to_le_bytes();
        [LD_A_IMM, value, LD_ADDR_A, low, high]
    }

    fn build_battery_rom(cartridge_type: u8) -> Vec<u8> {
        let mut rom = vec![0; ROM_LEN];
        let mut code = [
            store_byte(RAM_ENABLE_VALUE, RAM_ENABLE_ADDR),
            store_byte(FIRST_RAM_BYTE, EXTERNAL_RAM_START),
            store_byte(SECOND_RAM_BYTE, EXTERNAL_RAM_START + 1),
        ]
        .concat();
        code.extend([JR, JR_SELF_OFFSET]);
        rom[ENTRY_POINT..ENTRY_POINT + code.len()].copy_from_slice(&code);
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
