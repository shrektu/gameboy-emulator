use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

use super::registers::{Flags, Registers};
use super::{Bus, Cpu, CpuState};

#[derive(Deserialize)]
struct CpuStateVector {
    pc: u16,
    sp: u16,
    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    f: u8,
    h: u8,
    l: u8,
    ime: u8,
    ram: Vec<(u16, u8)>,
}

#[derive(Deserialize)]
struct TestCase {
    name: String,
    initial: CpuStateVector,
    #[serde(rename = "final")]
    expected: CpuStateVector,
    cycles: Vec<(Option<u16>, Option<u8>, String)>,
}

#[derive(Debug, PartialEq, Eq)]
enum RecordedCycle {
    Read(u16, u8),
    Write(u16, u8),
    Idle,
}

struct TestBus {
    memory: [u8; 65536],
    cycles: Vec<RecordedCycle>,
}

impl TestBus {
    fn new(ram: &[(u16, u8)]) -> Self {
        let mut memory = [0u8; 65536];
        for &(addr, val) in ram {
            memory[usize::from(addr)] = val;
        }
        Self {
            memory,
            cycles: Vec::new(),
        }
    }
}

impl Bus for TestBus {
    fn read(&mut self, address: u16) -> u8 {
        let value = self.memory[usize::from(address)];
        self.cycles.push(RecordedCycle::Read(address, value));
        value
    }

    fn write(&mut self, address: u16, value: u8) {
        self.memory[usize::from(address)] = value;
        self.cycles.push(RecordedCycle::Write(address, value));
    }

    fn idle(&mut self) {
        self.cycles.push(RecordedCycle::Idle);
    }

    fn pending_interrupts(&self) -> u8 {
        0
    }

    fn acknowledge_interrupt(&mut self, _mask: u8) {}
}

fn registers_from(state: &CpuStateVector) -> Registers {
    Registers {
        a: state.a,
        f: Flags::from_bits_truncate(state.f),
        b: state.b,
        c: state.c,
        d: state.d,
        e: state.e,
        h: state.h,
        l: state.l,
        sp: state.sp,
        pc: state.pc,
    }
}

fn check_case(case: &TestCase) -> Option<String> {
    let mut cpu = Cpu {
        registers: registers_from(&case.initial),
        ime: case.initial.ime != 0,
        state: CpuState::Running,
        ime_delay: 0,
        halt_bug: false,
    };
    let mut bus = TestBus::new(&case.initial.ram);
    cpu.step(&mut bus);

    let expected_registers = registers_from(&case.expected);
    if cpu.registers != expected_registers || cpu.registers.f.bits() != case.expected.f {
        return Some(format!(
            "{}: registers got {:X?} expected {:X?} (F 0x{:02X})",
            case.name, cpu.registers, expected_registers, case.expected.f
        ));
    }
    let expected_ime = case.expected.ime != 0;
    if cpu.ime != expected_ime {
        return Some(format!(
            "{}: IME got {} expected {}",
            case.name, cpu.ime, expected_ime
        ));
    }

    for &(addr, val) in &case.expected.ram {
        let got = bus.memory[usize::from(addr)];
        if got != val {
            return Some(format!(
                "{}: RAM[0x{:04X}] got 0x{:02X} expected 0x{:02X}",
                case.name, addr, got, val
            ));
        }
    }

    let expected_cycles: Vec<RecordedCycle> = case
        .cycles
        .iter()
        .map(|(addr, val, kind)| match kind.as_str() {
            "r-m" => RecordedCycle::Read(addr.unwrap_or(0), val.unwrap_or(0)),
            "-wm" => RecordedCycle::Write(addr.unwrap_or(0), val.unwrap_or(0)),
            _ => RecordedCycle::Idle,
        })
        .collect();

    if bus.cycles != expected_cycles {
        return Some(format!(
            "{}: cycles got {:?} expected {:?}",
            case.name, bus.cycles, expected_cycles
        ));
    }

    None
}

#[test]
fn sm83_single_step_tests() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("test-roms")
        .join("sm83")
        .join("v1");

    assert!(
        dir.is_dir(),
        "missing SingleStepTests directory at {}; run scripts/fetch-test-roms.sh",
        dir.display()
    );

    let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("read sm83/v1 directory")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    entries.sort();

    let mut files_run = 0usize;
    let mut total = 0usize;
    let mut failures = Vec::new();

    for path in entries {
        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if file_name == "10.json" || file_name == "76.json" {
            continue;
        }
        files_run += 1;
        let data = fs::read_to_string(&path).expect("read vector json");
        let cases: Vec<TestCase> = serde_json::from_str(&data).expect("parse vector json");
        for case in &cases {
            total += 1;
            if let Some(msg) = check_case(case) {
                failures.push(msg);
            }
        }
    }

    if !failures.is_empty() {
        eprintln!(
            "sm83_single_step_tests: {} / {} failed",
            failures.len(),
            total
        );
        for msg in failures.iter().take(20) {
            eprintln!("  {msg}");
        }
    }
    assert_eq!(files_run, 498, "expected 498 sm83 vector files");
    assert_eq!(total, 498_000, "expected 498 000 sm83 vector cases");
    assert!(
        failures.is_empty(),
        "{} of {} sm83 vector cases failed",
        failures.len(),
        total
    );
    eprintln!("sm83_single_step_tests: {total} cases passed");
}
