use eframe::egui;
use gb_core::CpuSnapshot;

const FLAG_Z: u16 = 0x80;
const FLAG_N: u16 = 0x40;
const FLAG_H: u16 = 0x20;
const FLAG_C: u16 = 0x10;
const REGISTERS_GRID: &str = "debugger_registers";

fn flag(af: u16, mask: u16) -> u8 {
    u8::from(af & mask != 0)
}

pub(crate) fn show(ui: &mut egui::Ui, cpu: &CpuSnapshot) {
    let registers = [
        ("AF", cpu.af),
        ("BC", cpu.bc),
        ("DE", cpu.de),
        ("HL", cpu.hl),
        ("SP", cpu.sp),
        ("PC", cpu.pc),
    ];
    egui::Grid::new(REGISTERS_GRID).show(ui, |ui| {
        for (name, value) in registers {
            ui.monospace(name);
            ui.monospace(format!("{value:04X}"));
            ui.end_row();
        }
    });
    ui.monospace(format!(
        "Z:{} N:{} H:{} C:{}",
        flag(cpu.af, FLAG_Z),
        flag(cpu.af, FLAG_N),
        flag(cpu.af, FLAG_H),
        flag(cpu.af, FLAG_C),
    ));
    ui.monospace(format!("IME:{}", u8::from(cpu.ime)));
    ui.monospace(format!("CPU:{:?}", cpu.mode));
}
