const REG_KEY1: u16 = 0xFF4D;
const REG_RP: u16 = 0xFF56;
const REG_SVBK: u16 = 0xFF70;
const REG_UNDOCUMENTED_72: u16 = 0xFF72;
const REG_UNDOCUMENTED_73: u16 = 0xFF73;
const REG_UNDOCUMENTED_74: u16 = 0xFF74;
const REG_UNDOCUMENTED_75: u16 = 0xFF75;

const OPEN_BUS: u8 = 0xFF;
const KEY1_ARMED_BIT: u8 = 0x01;
const KEY1_DOUBLE_SPEED_BIT: u8 = 0x80;
const KEY1_UNUSED_BITS: u8 = 0x7E;
const RP_WRITABLE_MASK: u8 = 0xC1;
const RP_UNUSED_BITS: u8 = 0x3E;
const SVBK_MASK: u8 = 0x07;
const SVBK_UNUSED_BITS: u8 = 0xF8;
const UNDOCUMENTED_75_MASK: u8 = 0x70;
const UNDOCUMENTED_75_UNUSED_BITS: u8 = 0x8F;

const NORMAL_UNITS_PER_M_CYCLE: u8 = 4;
const DOUBLE_UNITS_PER_M_CYCLE: u8 = 2;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct CgbRegisters {
    locked: bool,
    double_speed: bool,
    switch_armed: bool,
    wram_bank: u8,
    rp: u8,
    undocumented_72: u8,
    undocumented_73: u8,
    undocumented_74: u8,
    undocumented_75: u8,
}

impl CgbRegisters {
    pub(crate) fn new(locked: bool) -> CgbRegisters {
        CgbRegisters {
            locked,
            ..CgbRegisters::default()
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self, locked: bool) -> bool {
        self.locked == locked
            && self.wram_bank <= SVBK_MASK
            && !(locked && (self.double_speed || self.switch_armed))
    }

    fn is_locked(&self, address: u16) -> bool {
        self.locked && matches!(address, REG_KEY1 | REG_RP | REG_SVBK | REG_UNDOCUMENTED_74)
    }

    pub(crate) fn is_double_speed(&self) -> bool {
        self.double_speed
    }

    pub(crate) fn units_per_m_cycle(&self) -> u8 {
        if self.double_speed {
            DOUBLE_UNITS_PER_M_CYCLE
        } else {
            NORMAL_UNITS_PER_M_CYCLE
        }
    }

    pub(crate) fn wram_bank(&self) -> u8 {
        self.wram_bank
    }

    pub(crate) fn is_switch_armed(&self) -> bool {
        self.switch_armed
    }

    pub(crate) fn complete_speed_switch(&mut self) {
        self.switch_armed = false;
        self.double_speed = !self.double_speed;
    }

    pub(crate) fn read(&self, address: u16) -> u8 {
        if self.is_locked(address) {
            return OPEN_BUS;
        }
        match address {
            REG_KEY1 => self.read_key1(),
            REG_RP => self.rp | RP_UNUSED_BITS,
            REG_SVBK => self.wram_bank | SVBK_UNUSED_BITS,
            REG_UNDOCUMENTED_72 => self.undocumented_72,
            REG_UNDOCUMENTED_73 => self.undocumented_73,
            REG_UNDOCUMENTED_74 => self.undocumented_74,
            REG_UNDOCUMENTED_75 => self.undocumented_75 | UNDOCUMENTED_75_UNUSED_BITS,
            _ => OPEN_BUS,
        }
    }

    pub(crate) fn write(&mut self, address: u16, value: u8) {
        if self.is_locked(address) {
            return;
        }
        match address {
            REG_KEY1 => self.switch_armed = (value & KEY1_ARMED_BIT) != 0,
            REG_RP => self.rp = value & RP_WRITABLE_MASK,
            REG_SVBK => self.wram_bank = value & SVBK_MASK,
            REG_UNDOCUMENTED_72 => self.undocumented_72 = value,
            REG_UNDOCUMENTED_73 => self.undocumented_73 = value,
            REG_UNDOCUMENTED_74 => self.undocumented_74 = value,
            REG_UNDOCUMENTED_75 => self.undocumented_75 = value & UNDOCUMENTED_75_MASK,
            _ => {}
        }
    }

    fn read_key1(&self) -> u8 {
        let speed = if self.double_speed {
            KEY1_DOUBLE_SPEED_BIT
        } else {
            0
        };
        let armed = if self.switch_armed { KEY1_ARMED_BIT } else { 0 };
        KEY1_UNUSED_BITS | speed | armed
    }
}
