pub(crate) const PROTOCOL_VERSION: u8 = 2;
pub(crate) const FRAME_LEN: usize = 12;

const MAGIC: [u8; 2] = *b"GB";
const KIND_AT: usize = MAGIC.len();
const VALUE_AT: usize = KIND_AT + 1;
const TIME_AT: usize = VALUE_AT + 1;
const KIND_HELLO: u8 = 1;
const KIND_TRANSFER: u8 = 2;
const KIND_ANSWER: u8 = 3;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Message {
    Hello { version: u8 },
    Transfer { byte: u8, time: u64 },
    Answer(u8),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum FrameError {
    BadMagic,
    UnknownKind(u8),
}

impl Message {
    pub(crate) fn hello() -> Message {
        Message::Hello {
            version: PROTOCOL_VERSION,
        }
    }

    pub(crate) fn encode(self) -> [u8; FRAME_LEN] {
        let (kind, value, time) = match self {
            Message::Hello { version } => (KIND_HELLO, version, 0),
            Message::Transfer { byte, time } => (KIND_TRANSFER, byte, time),
            Message::Answer(byte) => (KIND_ANSWER, byte, 0),
        };
        let mut frame = [0; FRAME_LEN];
        frame[..MAGIC.len()].copy_from_slice(&MAGIC);
        frame[KIND_AT] = kind;
        frame[VALUE_AT] = value;
        frame[TIME_AT..].copy_from_slice(&time.to_le_bytes());
        frame
    }

    pub(crate) fn decode(frame: [u8; FRAME_LEN]) -> Result<Message, FrameError> {
        if frame[..MAGIC.len()] != MAGIC {
            return Err(FrameError::BadMagic);
        }
        let value = frame[VALUE_AT];
        let mut time_bytes = [0; FRAME_LEN - TIME_AT];
        time_bytes.copy_from_slice(&frame[TIME_AT..]);
        let time = u64::from_le_bytes(time_bytes);
        match frame[KIND_AT] {
            KIND_HELLO => Ok(Message::Hello { version: value }),
            KIND_TRANSFER => Ok(Message::Transfer { byte: value, time }),
            KIND_ANSWER => Ok(Message::Answer(value)),
            other => Err(FrameError::UnknownKind(other)),
        }
    }
}
