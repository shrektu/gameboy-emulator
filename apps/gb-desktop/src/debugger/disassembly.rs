use gb_disass_rs::{
    MemoryBus, Mnemonic, Operand, Operation, Preferences, decode, next_offset, render,
};

const LAST_ADDRESS: u16 = 0xFFFF;
const MAX_INSTRUCTION_LEN: usize = 3;
const STOP_LEN: u16 = 2;
const DATA_LEN: u16 = 1;
const BACK_SCAN: u16 = 8;
const OPEN_BUS: u8 = 0xFF;

pub(crate) struct Instruction {
    pub(crate) addr: u16,
    pub(crate) len: u16,
    pub(crate) text: String,
    pub(crate) is_call: bool,
    bytes: [u8; MAX_INSTRUCTION_LEN],
}

impl Instruction {
    fn new<F: Fn(u16) -> u8>(read: &F, addr: u16, len: u16, text: String, is_call: bool) -> Self {
        let mut bytes = [0; MAX_INSTRUCTION_LEN];
        for (offset, byte) in (0..len).zip(bytes.iter_mut()) {
            *byte = read(addr.wrapping_add(offset));
        }
        Self {
            addr,
            len,
            text,
            is_call,
            bytes,
        }
    }

    pub(crate) fn bytes_text(&self) -> String {
        let shown = usize::from(self.len).min(MAX_INSTRUCTION_LEN);
        self.bytes[..shown]
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub(crate) fn next_addr(&self) -> u16 {
        self.addr.wrapping_add(self.len)
    }
}

struct ByteBus<F>(F);

impl<F: Fn(u16) -> u8> MemoryBus for ByteBus<F> {
    fn read_byte(&self, addr: u16) -> Option<u8> {
        Some((self.0)(addr))
    }

    fn read_word(&self, addr: u16) -> Option<u16> {
        let bytes = [(self.0)(addr), (self.0)(addr.wrapping_add(1))];
        Some(u16::from_le_bytes(bytes))
    }
}

fn byte_at(memory: &[u8], addr: u16) -> u8 {
    memory.get(usize::from(addr)).copied().unwrap_or(OPEN_BUS)
}

fn operation_len(operation: &Operation) -> u16 {
    match operation.mnemonic {
        Mnemonic::STOP => STOP_LEN,
        _ => next_offset(operation),
    }
}

fn with_absolute_target(operation: Operation, addr: u16, len: u16) -> Operation {
    if operation.mnemonic != Mnemonic::JR {
        return operation;
    }
    let after = addr.wrapping_add(len);
    let operands = operation
        .operands
        .iter()
        .map(|operand| match *operand {
            Operand::I8(offset) => Operand::N16(after.wrapping_add_signed(i16::from(offset))),
            other => other,
        })
        .collect();
    Operation::new(operation.mnemonic, operands)
}

fn describe<F: Fn(u16) -> u8>(
    bus: &ByteBus<F>,
    addr: u16,
    operation: Operation,
) -> Option<Instruction> {
    let len = operation_len(&operation);
    let operation = with_absolute_target(operation, addr, len);
    let is_call = matches!(operation.mnemonic, Mnemonic::CALL | Mnemonic::RST);
    let text = render(&operation, &Preferences::new()).ok()?;
    Some(Instruction::new(&bus.0, addr, len, text, is_call))
}

fn data_byte<F: Fn(u16) -> u8>(bus: &ByteBus<F>, addr: u16) -> Instruction {
    let text = format!("db ${:02x}", (bus.0)(addr));
    Instruction::new(&bus.0, addr, DATA_LEN, text, false)
}

pub(crate) fn decode_with<F: Fn(u16) -> u8>(read: F, addr: u16) -> Instruction {
    let bus = ByteBus(read);
    let operation = if addr == LAST_ADDRESS {
        None
    } else {
        decode(&bus, addr).ok()
    };
    operation
        .and_then(|operation| describe(&bus, addr, operation))
        .unwrap_or_else(|| data_byte(&bus, addr))
}

pub(crate) fn decode_at(memory: &[u8], addr: u16) -> Instruction {
    decode_with(|a| byte_at(memory, a), addr)
}

pub(crate) fn listing(memory: &[u8], start: u16, count: usize) -> Vec<Instruction> {
    let mut addr = start;
    (0..count)
        .map(|_| {
            let instruction = decode_at(memory, addr);
            addr = instruction.next_addr();
            instruction
        })
        .collect()
}

fn last_before(memory: &[u8], start: u16, top: u16) -> Option<u16> {
    let distance = top.wrapping_sub(start);
    let mut walked: u16 = 0;
    let mut current = start;
    let mut last = start;
    while walked < distance {
        let instruction = decode_at(memory, current);
        last = current;
        walked = walked.saturating_add(instruction.len);
        current = instruction.next_addr();
    }
    (walked == distance).then_some(last)
}

pub(crate) fn previous_start(memory: &[u8], top: u16) -> u16 {
    (1..=BACK_SCAN)
        .rev()
        .find_map(|back| last_before(memory, top.wrapping_sub(back), top))
        .unwrap_or_else(|| top.wrapping_sub(1))
}

#[cfg(test)]
mod tests {
    use gb_core::audio::NullAudio;
    use gb_core::{CpuMode, GameBoy};
    use gb_host::frame::RgbaVideoSink;
    use gb_host::test_rom::{RAM_SIZE_NONE, TYPE_ROM_ONLY, build_rom};

    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const ENTRY_POINT: u16 = 0x0100;
    const CB_PREFIX: u8 = 0xCB;
    const JUMPING_OPCODES: [u8; 30] = [
        0x18, 0x20, 0x28, 0x30, 0x38, 0xC0, 0xC2, 0xC3, 0xC4, 0xC7, 0xC8, 0xC9, 0xCA, 0xCC, 0xCD,
        0xCF, 0xD0, 0xD2, 0xD4, 0xD7, 0xD8, 0xD9, 0xDA, 0xDC, 0xDF, 0xE7, 0xE9, 0xEF, 0xF7, 0xFF,
    ];
    const ILLEGAL_OPCODES: [u8; 11] = [
        0xD3, 0xDB, 0xDD, 0xE3, 0xE4, 0xEB, 0xEC, 0xED, 0xF4, 0xFC, 0xFD,
    ];

    fn memory_with(addr: u16, code: &[u8]) -> Vec<u8> {
        let mut memory = vec![0; 0x1_0000];
        let start = usize::from(addr);
        memory[start..start + code.len()].copy_from_slice(code);
        memory
    }

    fn pc_after_one_step(code: &[u8]) -> u16 {
        let mut rom = build_rom(TYPE_ROM_ONLY, RAM_SIZE_NONE);
        let start = usize::from(ENTRY_POINT);
        rom[start..start + code.len()].copy_from_slice(code);
        let mut gb = GameBoy::new(rom, Vec::new(), SAMPLE_RATE).expect("create gameboy");
        let outcome = RgbaVideoSink::new().render_until(&mut gb, &mut NullAudio, |_| true);
        assert!(outcome.stopped);
        assert_ne!(gb.cpu_state().mode, CpuMode::Locked);
        gb.cpu_state().pc
    }

    #[test]
    fn length_matches_cpu_for_every_straight_line_opcode() {
        for opcode in 0..=u8::MAX {
            let skipped = opcode == CB_PREFIX
                || JUMPING_OPCODES.contains(&opcode)
                || ILLEGAL_OPCODES.contains(&opcode);
            if skipped {
                continue;
            }
            let code = [opcode, 0x00, 0x00];
            let memory = memory_with(ENTRY_POINT, &code);
            let moved = pc_after_one_step(&code).wrapping_sub(ENTRY_POINT);
            assert_eq!(
                decode_at(&memory, ENTRY_POINT).len,
                moved,
                "opcode {opcode:02x}"
            );
        }
        for cb_opcode in 0..=u8::MAX {
            let code = [CB_PREFIX, cb_opcode, 0x00];
            let moved = pc_after_one_step(&code).wrapping_sub(ENTRY_POINT);
            let memory = memory_with(ENTRY_POINT, &code);
            assert_eq!(
                decode_at(&memory, ENTRY_POINT).len,
                moved,
                "cb {cb_opcode:02x}"
            );
        }
    }

    #[test]
    fn renders_known_instructions() {
        let memory = memory_with(0x0150, &[0xCA, 0x34, 0x12, 0x18, 0xFC, 0xE0, 0x44, 0xE0]);
        let jp = decode_at(&memory, 0x0150);
        assert_eq!((jp.text.as_str(), jp.len), ("jp z, $1234", 3));
        let jr = decode_at(&memory, 0x0153);
        assert_eq!((jr.text.as_str(), jr.len), ("jr $0151", 2));
        let ldh = decode_at(&memory, 0x0155);
        assert_eq!((ldh.text.as_str(), ldh.len), ("ldh [$ff44], a", 2));
        let illegal = decode_at(&memory_with(0x0150, &[0xD3]), 0x0150);
        assert_eq!((illegal.text.as_str(), illegal.len), ("db $d3", 1));
        let stop = decode_at(&memory_with(0x0150, &[0x10, 0x00]), 0x0150);
        assert_eq!((stop.text.as_str(), stop.len), ("stop", 2));
        let last = decode_at(&memory_with(0xFFFF, &[0x3E]), LAST_ADDRESS);
        assert_eq!((last.text.as_str(), last.len), ("db $3e", 1));
        let wrapped = decode_at(&memory_with(0xFFFE, &[0x01, 0x34]), 0xFFFE);
        assert_eq!(wrapped.text, "ld bc, $0034");
    }
}
