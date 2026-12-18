const SC_TRANSFER_BIT: u8 = 0x80;
const SC_INTERNAL_CLOCK_BIT: u8 = 0x01;
const SC_START_INTERNAL_MASK: u8 = SC_TRANSFER_BIT | SC_INTERNAL_CLOCK_BIT;
const SC_FAST_CLOCK_BIT: u8 = 0x02;
const SC_UNUSED_BITS: u8 = 0x7E;
const TRANSFER_CYCLES: u16 = 4096;
const FAST_TRANSFER_CYCLES: u16 = 128;
const DISCONNECTED_BYTE: u8 = 0xFF;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Serial {
    sb: u8,
    sc: u8,
    cycles_left: u16,
    output: Option<u8>,
    fast_clock: bool,
}

impl Serial {
    pub(crate) fn new(control: u8, fast_clock: bool) -> Serial {
        Serial {
            sb: 0,
            sc: control,
            cycles_left: 0,
            output: None,
            fast_clock,
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self, live: &Serial) -> bool {
        self.fast_clock == live.fast_clock && self.cycles_left <= TRANSFER_CYCLES
    }

    pub(crate) fn tick(&mut self, t_cycles: u8) -> bool {
        if self.cycles_left == 0 {
            return false;
        }
        self.cycles_left = self.cycles_left.saturating_sub(u16::from(t_cycles));
        if self.cycles_left == 0 {
            self.sb = DISCONNECTED_BYTE;
            self.sc &= !SC_TRANSFER_BIT;
            return true;
        }
        false
    }

    pub(crate) fn read_sb(&self) -> u8 {
        self.sb
    }

    pub(crate) fn write_sb(&mut self, value: u8) {
        self.sb = value;
    }

    pub(crate) fn read_sc(&self) -> u8 {
        self.sc | self.unused_bits()
    }

    fn unused_bits(&self) -> u8 {
        if self.fast_clock {
            SC_UNUSED_BITS & !SC_FAST_CLOCK_BIT
        } else {
            SC_UNUSED_BITS
        }
    }

    fn transfer_cycles(&self) -> u16 {
        if self.fast_clock && (self.sc & SC_FAST_CLOCK_BIT) != 0 {
            FAST_TRANSFER_CYCLES
        } else {
            TRANSFER_CYCLES
        }
    }

    pub(crate) fn write_sc(&mut self, value: u8) {
        self.sc = value;
        if (value & SC_START_INTERNAL_MASK) == SC_START_INTERNAL_MASK {
            self.output = Some(self.sb);
            self.cycles_left = self.transfer_cycles();
        } else {
            self.cycles_left = 0;
        }
    }

    pub(crate) fn take_output(&mut self) -> Option<u8> {
        self.output.take()
    }
}
