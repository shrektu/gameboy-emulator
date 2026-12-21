const SC_TRANSFER_BIT: u8 = 0x80;
const SC_INTERNAL_CLOCK_BIT: u8 = 0x01;
const SC_START_INTERNAL_MASK: u8 = SC_TRANSFER_BIT | SC_INTERNAL_CLOCK_BIT;
const SC_FAST_CLOCK_BIT: u8 = 0x02;
const SC_UNUSED_BITS: u8 = 0x7E;
const TRANSFER_CYCLES: u16 = 4096;
const FAST_TRANSFER_CYCLES: u16 = 128;
const DISCONNECTED_BYTE: u8 = 0xFF;
const SC_EXTERNAL_START: u8 = SC_TRANSFER_BIT;
const MIN_CYCLES_LEFT: u16 = 1;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
struct LinkPort {
    attached: bool,
    waiting: bool,
    outgoing: Option<u8>,
    answer: Option<u8>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Received {
    pub(crate) reply: u8,
    pub(crate) interrupt: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Serial {
    sb: u8,
    sc: u8,
    cycles_left: u16,
    output: Option<u8>,
    fast_clock: bool,
    #[cfg_attr(feature = "save-state", serde(skip))]
    link: LinkPort,
}

impl Serial {
    pub(crate) fn new(control: u8, fast_clock: bool) -> Serial {
        Serial {
            sb: 0,
            sc: control,
            cycles_left: 0,
            output: None,
            fast_clock,
            link: LinkPort::default(),
        }
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn restore(&mut self, mut saved: Serial) {
        saved.link = LinkPort {
            attached: self.link.attached,
            ..LinkPort::default()
        };
        if saved.sc & SC_START_INTERNAL_MASK == SC_START_INTERNAL_MASK {
            saved.cycles_left = saved.cycles_left.max(MIN_CYCLES_LEFT);
        }
        *self = saved;
    }

    #[cfg(feature = "save-state")]
    pub(crate) fn is_valid(&self, live: &Serial) -> bool {
        let started = self.sc & SC_START_INTERNAL_MASK == SC_START_INTERNAL_MASK;
        self.fast_clock == live.fast_clock
            && self.cycles_left <= TRANSFER_CYCLES
            && (started || self.cycles_left == 0)
    }

    pub(crate) fn tick(&mut self, t_cycles: u8) -> bool {
        if self.cycles_left > 0 {
            self.cycles_left = self.cycles_left.saturating_sub(u16::from(t_cycles));
            if self.cycles_left > 0 {
                return false;
            }
        } else if !self.link.waiting {
            return false;
        }
        self.finish_transfer()
    }

    fn finish_transfer(&mut self) -> bool {
        let byte = if self.link.waiting {
            let Some(answer) = self.link.answer.take() else {
                return false;
            };
            self.link.waiting = false;
            answer
        } else {
            DISCONNECTED_BYTE
        };
        self.sb = byte;
        self.sc &= !SC_TRANSFER_BIT;
        true
    }

    pub(crate) fn set_link_attached(&mut self, attached: bool) {
        self.link = LinkPort {
            attached,
            waiting: self.link.waiting,
            outgoing: None,
            answer: None,
        };
        if !attached && self.link.waiting {
            self.link.waiting = false;
            self.cycles_left = self.cycles_left.max(MIN_CYCLES_LEFT);
        }
    }

    pub(crate) fn take_link_transfer(&mut self) -> Option<u8> {
        self.link.outgoing.take()
    }

    pub(crate) fn receive_link_transfer(&mut self, byte: u8) -> Received {
        let ready = self.link.attached && self.sc & SC_START_INTERNAL_MASK == SC_EXTERNAL_START;
        if !ready {
            return Received {
                reply: DISCONNECTED_BYTE,
                interrupt: false,
            };
        }
        let reply = self.sb;
        self.sb = byte;
        self.sc &= !SC_TRANSFER_BIT;
        Received {
            reply,
            interrupt: true,
        }
    }

    pub(crate) fn receive_link_answer(&mut self, byte: u8) {
        if self.link.waiting {
            self.link.answer = Some(byte);
        }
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
        self.link.answer = None;
        self.link.outgoing = None;
        self.link.waiting = false;
        self.cycles_left = 0;
        if (value & SC_START_INTERNAL_MASK) == SC_START_INTERNAL_MASK {
            self.output = Some(self.sb);
            self.cycles_left = self.transfer_cycles();
            self.link.waiting = self.link.attached;
            self.link.outgoing = self.link.waiting.then_some(self.sb);
        }
    }

    pub(crate) fn take_output(&mut self) -> Option<u8> {
        self.output.take()
    }
}

#[cfg(all(test, feature = "save-state"))]
mod tests {
    use super::*;

    const SB_VALUE: u8 = 0x12;
    const CYCLES_VARINT: [u8; 2] = [0x80, 0x20];
    const SAVED_LAYOUT: [u8; 7] = [
        SB_VALUE,
        SC_START_INTERNAL_MASK,
        CYCLES_VARINT[0],
        CYCLES_VARINT[1],
        0x01,
        SB_VALUE,
        0x00,
    ];

    #[test]
    fn saved_layout_has_no_link_fields() {
        let mut serial = Serial::new(0x00, false);
        serial.write_sb(SB_VALUE);
        serial.write_sc(SC_START_INTERNAL_MASK);
        let mut buffer = [0u8; 16];

        let written = postcard::to_slice(&serial, &mut buffer).expect("serialize");

        assert_eq!(written, SAVED_LAYOUT);
    }

    #[test]
    fn started_transfer_without_cycles_ends_after_a_restore() {
        let mut live = Serial::new(0x00, false);
        let mut saved = Serial::new(0x00, false);
        saved.write_sc(SC_START_INTERNAL_MASK);
        saved.cycles_left = 0;
        assert!(saved.is_valid(&live));

        live.restore(saved);

        assert!(live.tick(4));
        assert_eq!(live.read_sb(), DISCONNECTED_BYTE);
    }
}
