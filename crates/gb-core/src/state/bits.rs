use bitflags::Flags;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const INVALID_BITS: &str = "bits outside the flag set";

pub(crate) fn serialize<T: Flags<Bits = u8>, S: Serializer>(
    flags: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    flags.bits().serialize(serializer)
}

pub(crate) fn deserialize<'de, T: Flags<Bits = u8>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    let bits = u8::deserialize(deserializer)?;
    T::from_bits(bits).ok_or_else(|| D::Error::custom(INVALID_BITS))
}
