/// Mouse variant, identified by byte 1 of the event report (ID 3).
///
/// The variants share the framing and the commands, but differ in the layout
/// of command `0x04` and in the polling encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// Code `0x30`, page MS_4, "M900 Pro 8K".
    Ms4,
    /// Code `0x3D`, page MS_15, "M900 Pro" (2.4G receiver `1d57:fa60`).
    Ms15,
    /// Code `0x3F`, page MS_16, "M900 Pro 8K".
    Ms16,
    /// Code `0x50`, page MS_21, "M900 Pro 8K".
    Ms21,
}

impl Family {
    /// Identifies the family from the model code. `None` for unknown codes:
    /// in that case the program must not write anything.
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0x30 => Some(Family::Ms4),
            0x3D => Some(Family::Ms15),
            0x3F => Some(Family::Ms16),
            0x50 => Some(Family::Ms21),
            _ => None,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Family::Ms4 => 0x30,
            Family::Ms15 => 0x3D,
            Family::Ms16 => 0x3F,
            Family::Ms21 => 0x50,
        }
    }

    /// `true` if someone confirmed this family's layout on real hardware.
    /// The others come only from reading the driver code: the CLI demands
    /// explicit confirmation before writing to them.
    pub fn verified(self) -> bool {
        matches!(self, Family::Ms4 | Family::Ms15)
    }

    /// Layout of command `0x04`: separate fields (`true`) or pairs of
    /// packed nibbles (`false`).
    pub(crate) fn split_sensor_bytes(self) -> bool {
        matches!(self, Family::Ms4 | Family::Ms16)
    }

    /// Constant byte at position 49 of command `0x04`.
    pub(crate) fn sensor_tail(self) -> u8 {
        match self {
            Family::Ms21 => 0x02,
            _ => 0x03,
        }
    }

    /// Polling as a one-hot code (MS_4 only) instead of packed nibbles.
    pub(crate) fn one_hot_polling(self) -> bool {
        matches!(self, Family::Ms4)
    }

    /// Largest key response time (debounce) value the official driver accepts.
    pub fn max_debounce(self) -> u8 {
        match self {
            Family::Ms4 => 25,
            _ => 50,
        }
    }

    /// Largest accepted sleep time, in minutes.
    pub fn max_sleep_minutes(self) -> u8 {
        match self {
            Family::Ms4 => 20,
            _ => 60,
        }
    }
}
