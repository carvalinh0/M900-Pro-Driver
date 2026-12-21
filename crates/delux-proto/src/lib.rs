//! HID protocol of the Delux M900 Pro mouse, without I/O.
//!
//! This crate only builds and parses bytes. It never opens devices, so it
//! runs and tests the same on Linux, macOS and Windows.
//!
//! The protocol was reverse engineered from the official driver by other
//! people (see the README) and rewritten here from scratch. Not everything
//! was confirmed on hardware: see [`Family::verified`].

mod buttons;
mod command;
mod event;
mod family;
mod frame;

pub use buttons::{ButtonFunction, ButtonMap, BUTTON_SLOTS};
pub use command::{
    encode_buttons, encode_light, encode_polling, encode_reset, encode_sensor, LightConfig, Lod,
    Polling, Rgb, SensorConfig, SensorMode, DPI_STAGES,
};
pub use event::{parse_event, Battery, ChargeState, Event};
pub use family::Family;
pub use frame::{checksum16, wrap_output_report, OUTPUT_REPORT_ID};

/// Validation errors when building a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// DPI outside 50..=26000 or not a multiple of 50.
    InvalidDpi(u16),
    /// No DPI stage enabled.
    NoDpiStage,
    /// Current stage (1..=8) invalid or disabled.
    InvalidCurrentStage(u8),
    /// Numeric field outside the range the official driver accepts.
    OutOfRange {
        field: &'static str,
        value: u32,
        min: u32,
        max: u32,
    },
    /// Invalid polling rate.
    InvalidPolling(u16),
    /// This mouse family does not accept the requested value.
    Unsupported(&'static str),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::InvalidDpi(v) => {
                write!(
                    f,
                    "invalid DPI {v} (use multiples of 50 between 50 and 26000)"
                )
            }
            Error::NoDpiStage => write!(f, "enable at least one DPI stage"),
            Error::InvalidCurrentStage(s) => {
                write!(f, "current stage {s} is invalid or disabled (1 to 8)")
            }
            Error::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "{field} = {value} is outside the range {min}..={max}")
            }
            Error::InvalidPolling(v) => write!(f, "invalid polling rate {v} Hz"),
            Error::Unsupported(what) => write!(f, "not supported by this family: {what}"),
        }
    }
}

impl std::error::Error for Error {}

pub(crate) fn check_range(
    field: &'static str,
    value: u32,
    min: u32,
    max: u32,
) -> Result<(), Error> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(Error::OutOfRange {
            field,
            value,
            min,
            max,
        })
    }
}
