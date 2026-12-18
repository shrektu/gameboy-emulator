use core::fmt;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StateError {
    BufferTooSmall { required: usize, provided: usize },
    NotASaveState,
    UnsupportedVersion(u16),
    OtherModel,
    OtherBuild,
    OtherGame,
    WrongRamSize { expected: usize, found: usize },
    Damaged,
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateError::BufferTooSmall { required, provided } => {
                write!(
                    f,
                    "save state buffer too small: required {required} bytes, provided {provided}"
                )
            }
            StateError::NotASaveState => write!(f, "not a save state"),
            StateError::UnsupportedVersion(version) => {
                write!(f, "unsupported save state format version: {version}")
            }
            StateError::OtherModel => {
                write!(f, "save state was made on another console model or mode")
            }
            StateError::OtherBuild => {
                write!(f, "save state was made by a build with other memory sizes")
            }
            StateError::OtherGame => write!(f, "save state belongs to another game"),
            StateError::WrongRamSize { expected, found } => {
                write!(
                    f,
                    "save state has {found} bytes of cartridge RAM, expected {expected}"
                )
            }
            StateError::Damaged => write!(f, "save state is damaged"),
        }
    }
}
