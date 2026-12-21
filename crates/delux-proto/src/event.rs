/// Charge state reported by the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeState {
    Discharging,
    /// Fully charged (the official driver shows 100 %).
    Full,
    /// Charging: the percentage stays frozen while charging.
    Charging,
    Unknown(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub state: ChargeState,
    pub percent: u8,
}

/// Input report ID 3, which the mouse sends on its own (there is no query).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The active DPI stage changed (1..=8).
    DpiStage(u8),
    /// Polling changed; the byte is the raw code (family dependent).
    PollingCode(u8),
    Battery(Battery),
    /// Acknowledgement of a command; `report` is the acknowledged report ID.
    Ack {
        ok: bool,
        report: u8,
    },
    /// Index of the current light mode.
    LightMode(u8),
    /// Event with no known meaning yet.
    Other {
        kind: u8,
        v0: u8,
        v1: u8,
    },
}

/// Parses an input report. Returns `(model code, event)`, or `None` if it is
/// not a complete report ID 3.
///
/// Format: `03 <model> <kind> <v0> <v1>`.
pub fn parse_event(report: &[u8]) -> Option<(u8, Event)> {
    let [id, model, kind, v0, v1, ..] = *report else {
        return None;
    };
    if id != 0x03 {
        return None;
    }
    let event = match kind {
        0x10 => Event::DpiStage(v0),
        0x20 => Event::PollingCode(v0),
        0x40 => Event::Battery(Battery {
            state: match v0 {
                1 => ChargeState::Discharging,
                2 => ChargeState::Full,
                3 => ChargeState::Charging,
                n => ChargeState::Unknown(n),
            },
            percent: v1,
        }),
        0x50 => Event::Ack {
            ok: v0 == 0,
            report: v1,
        },
        0x70 => Event::LightMode(v0),
        _ => Event::Other { kind, v0, v1 },
    };
    Some((model, event))
}
