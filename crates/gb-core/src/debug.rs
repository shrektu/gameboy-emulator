#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CpuMode {
    Running,
    Halted,
    Locked,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CpuSnapshot {
    pub af: u16,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub sp: u16,
    pub pc: u16,
    pub ime: bool,
    pub mode: CpuMode,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RunOutcome {
    pub cycles: u32,
    pub frame_finished: bool,
    pub stopped: bool,
}
