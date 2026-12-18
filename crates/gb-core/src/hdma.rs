pub(crate) const REG_HDMA1: u16 = 0xFF51;
pub(crate) const REG_HDMA2: u16 = 0xFF52;
pub(crate) const REG_HDMA3: u16 = 0xFF53;
pub(crate) const REG_HDMA4: u16 = 0xFF54;
pub(crate) const REG_HDMA5: u16 = 0xFF55;

const OPEN_BUS: u8 = 0xFF;
const BLOCK_BYTES: u16 = 16;
const BLOCK_HANDSHAKE_M_CYCLES: u8 = 1;
const SOURCE_LOW_MASK: u8 = 0xF0;
const DESTINATION_HIGH_MASK: u8 = 0x1F;
const DESTINATION_LOW_MASK: u8 = 0xF0;
const DESTINATION_END: u16 = 0x2000;
const MODE_HBLANK_BIT: u8 = 0x80;
const LENGTH_MASK: u8 = 0x7F;
const FINISHED_LENGTH: u8 = 0x7F;
const INACTIVE_BIT: u8 = 0x80;
#[cfg(feature = "save-state")]
const MAX_TRANSFER_BYTES: u16 = 128 * BLOCK_BYTES;
const BYTE_SHIFT: u32 = 8;
const LOW_BYTE_MASK: u16 = 0x00FF;
const HIGH_BYTE_MASK: u16 = 0xFF00;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Transfer {
    pub(crate) source: u16,
    pub(crate) destination: u16,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Hdma {
    source: u16,
    destination: u16,
    length: u8,
    hblank_active: bool,
    block_pending: bool,
    bytes_left: u16,
    handshake_left: u8,
}

impl Hdma {
    pub(crate) fn new() -> Hdma {
        Hdma {
            source: 0,
            destination: 0,
            length: FINISHED_LENGTH,
            hblank_active: false,
            block_pending: false,
            bytes_left: 0,
            handshake_left: 0,
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self) -> bool {
        self.destination < DESTINATION_END
            && self.length <= FINISHED_LENGTH
            && self.bytes_left <= MAX_TRANSFER_BYTES
            && self.handshake_left <= BLOCK_HANDSHAKE_M_CYCLES
    }

    pub(crate) fn read(&self, address: u16) -> u8 {
        if address != REG_HDMA5 {
            return OPEN_BUS;
        }
        let status = if self.hblank_active || self.bytes_left > 0 {
            0
        } else {
            INACTIVE_BIT
        };
        status | self.length
    }

    pub(crate) fn write(&mut self, address: u16, value: u8, in_hblank: bool) {
        match address {
            REG_HDMA1 => self.source = replace_high(self.source, value),
            REG_HDMA2 => self.source = replace_low(self.source, value & SOURCE_LOW_MASK),
            REG_HDMA3 => {
                self.destination = replace_high(self.destination, value & DESTINATION_HIGH_MASK);
            }
            REG_HDMA4 => {
                self.destination = replace_low(self.destination, value & DESTINATION_LOW_MASK);
            }
            REG_HDMA5 => self.write_control(value, in_hblank),
            _ => {}
        }
    }

    pub(crate) fn hblank_started(&mut self) {
        self.block_pending |= self.hblank_active;
    }

    pub(crate) fn start_pending_block(&mut self) {
        if !self.block_pending || self.is_copying() {
            return;
        }
        self.block_pending = false;
        self.bytes_left = BLOCK_BYTES;
        self.handshake_left = BLOCK_HANDSHAKE_M_CYCLES;
        if self.length == 0 {
            self.length = FINISHED_LENGTH;
            self.hblank_active = false;
        } else {
            self.length -= 1;
        }
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.block_pending || self.is_copying()
    }

    fn is_copying(&self) -> bool {
        self.bytes_left > 0 || self.handshake_left > 0
    }

    pub(crate) fn consume_handshake(&mut self) -> bool {
        let waiting = self.handshake_left > 0;
        self.handshake_left = self.handshake_left.saturating_sub(1);
        waiting
    }

    pub(crate) fn next_transfer(&mut self) -> Option<Transfer> {
        if self.bytes_left == 0 {
            return None;
        }
        let copy = Transfer {
            source: self.source,
            destination: self.destination,
        };
        self.bytes_left -= 1;
        self.source = self.source.wrapping_add(1);
        self.destination = (self.destination + 1) % DESTINATION_END;
        if self.destination == 0 {
            self.abort();
        }
        Some(copy)
    }

    fn write_control(&mut self, value: u8, in_hblank: bool) {
        let hblank_mode = (value & MODE_HBLANK_BIT) != 0;
        self.length = value & LENGTH_MASK;
        if self.hblank_active && !hblank_mode {
            self.hblank_active = false;
            self.block_pending = false;
            return;
        }
        if hblank_mode {
            self.hblank_active = true;
            self.block_pending = in_hblank;
        } else {
            self.bytes_left = (u16::from(self.length) + 1) * BLOCK_BYTES;
            self.length = FINISHED_LENGTH;
        }
    }

    fn abort(&mut self) {
        self.bytes_left = 0;
        self.block_pending = false;
        self.hblank_active = false;
        self.length = FINISHED_LENGTH;
    }
}

fn replace_high(address: u16, value: u8) -> u16 {
    (address & LOW_BYTE_MASK) | (u16::from(value) << BYTE_SHIFT)
}

fn replace_low(address: u16, value: u8) -> u16 {
    (address & HIGH_BYTE_MASK) | u16::from(value)
}
