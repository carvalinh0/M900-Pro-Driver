//! HID transport of the Delux receiver, shared by the CLI and the GUI.
//!
//! Works without administrator privileges: on Linux the udev rule in `udev/`
//! is enough, on Windows and macOS no setup is needed.

use std::time::{Duration, Instant};

use delux_proto::{parse_event, wrap_output_report, Event, Family};
use hidapi::{DeviceInfo, HidApi, HidDevice};

pub const VID: u16 = 0x1D57;
/// Plain 2.4G receiver: commands are feature reports.
pub const PID_DONGLE: u16 = 0xFA60;
/// 8K receiver: commands are output reports with ID 4 and an envelope.
pub const PID_DONGLE_8K: u16 = 0xFA65;

const USAGE_PAGE_EVENTS: u16 = 0x000A;
const USAGE_PAGE_FEATURE: u16 = 0x000B;
const USAGE_PAGE_VENDOR: u16 = 0xFF00;
/// Receiver interface that holds both the events and the feature reports (a
/// single hidraw node on Linux, where hidapi only reports the first collection).
const COMBINED_INTERFACE: i32 = 2;
/// Total size of the 8K receiver's output report. The official driver uses
/// 65; hidapi accepted 64 on Windows and polling was confirmed with it.
const OUTPUT_REPORT_LEN: usize = 64;

pub type Result<T> = std::result::Result<T, String>;

fn receivers(api: &HidApi) -> Vec<&DeviceInfo> {
    api.device_list()
        .filter(|d| d.vendor_id() == VID && matches!(d.product_id(), PID_DONGLE | PID_DONGLE_8K))
        .collect()
}

/// One line per HID interface of the receiver, for diagnostics.
pub fn describe_devices() -> Result<Vec<String>> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    Ok(receivers(&api)
        .into_iter()
        .map(|d| {
            format!(
                "{:04x}:{:04x} interface {} usage_page 0x{:04X} usage {} {}",
                d.vendor_id(),
                d.product_id(),
                d.interface_number(),
                d.usage_page(),
                d.usage(),
                d.path().to_string_lossy()
            )
        })
        .collect())
}

/// Devices already opened for a receiver.
pub struct Receiver {
    pid: u16,
    /// Collection that delivers the event reports (ID 3).
    events: HidDevice,
    /// Collection that receives commands (may be the same node as `events`).
    commands: Option<HidDevice>,
}

impl Receiver {
    /// Opens the first Delux receiver found.
    pub fn open() -> Result<Receiver> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let found = receivers(&api);
        let first = found
            .first()
            .ok_or("no Delux receiver found (see `delux list`)")?;
        let pid = first.product_id();
        let same_pid = || found.iter().copied().filter(move |d| d.product_id() == pid);

        let events_info = same_pid()
            .find(|d| d.usage_page() == USAGE_PAGE_EVENTS)
            .or_else(|| same_pid().find(|d| d.interface_number() == COMBINED_INTERFACE))
            .ok_or("event collection not found")?;
        let cmd_page = if pid == PID_DONGLE {
            USAGE_PAGE_FEATURE
        } else {
            USAGE_PAGE_VENDOR
        };
        let commands_info = same_pid()
            .find(|d| d.usage_page() == cmd_page)
            .or_else(|| same_pid().find(|d| d.interface_number() == COMBINED_INTERFACE));

        let open = |d: &DeviceInfo| {
            api.open_path(d.path()).map_err(|e| {
                format!(
                    "could not open {}: {e}\n(on Linux, install the udev rule from udev/ and replug the receiver)",
                    d.path().to_string_lossy()
                )
            })
        };
        let events = open(events_info)?;
        let commands = match commands_info {
            Some(info) if info.path() == events_info.path() => None,
            Some(info) => Some(open(info)?),
            None => None,
        };
        Ok(Receiver {
            pid,
            events,
            commands,
        })
    }

    pub fn pid(&self) -> u16 {
        self.pid
    }

    /// Waits up to `timeout` for an event report.
    pub fn next_event(&self, timeout: Duration) -> Result<Option<(u8, Event)>> {
        let mut buf = [0u8; 64];
        let n = self
            .events
            .read_timeout(&mut buf, timeout.as_millis() as i32)
            .map_err(|e| e.to_string())?;
        Ok(parse_event(&buf[..n]))
    }

    /// Detects the paired mouse model: the receiver emits an event about every
    /// 2 s carrying the model code.
    pub fn detect_family(&self) -> Result<(u8, Option<Family>)> {
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            if let Some((model, _)) = self.next_event(Duration::from_millis(500))? {
                return Ok((model, Family::from_code(model)));
            }
        }
        Err("no mouse event in 6 s (it may be asleep: move the mouse)".into())
    }

    /// Sends an inner command packet.
    ///
    /// The `fa60` receiver acknowledges every command with an event; the 8K
    /// (`fa65`) never does, so all we can know is that the system accepted the
    /// write, not that the mouse applied it. Returns `true` if it was acknowledged.
    pub fn send(&self, inner: &[u8]) -> Result<bool> {
        let dev = self.commands.as_ref().unwrap_or(&self.events);
        if self.pid == PID_DONGLE {
            dev.send_feature_report(inner).map_err(|e| e.to_string())?;
        } else {
            dev.write(&wrap_output_report(inner, OUTPUT_REPORT_LEN))
                .map_err(|e| e.to_string())?;
            return Ok(false);
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Some((_, Event::Ack { ok, report })) =
                self.next_event(Duration::from_millis(300))?
            {
                if report == inner[0] {
                    return if ok {
                        Ok(true)
                    } else {
                        Err("the mouse rejected the command".into())
                    };
                }
            }
        }
        Err(
            "no acknowledgement from the mouse in 3 s (it may be asleep: move the mouse and retry)"
                .into(),
        )
    }
}
