//! Thread that looks after the mouse: opens the receiver, reads events and
//! sends commands. The interface never blocks waiting for the hardware.

use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use delux_proto::{Event, Family};
use eframe::egui;

/// Which part of the configuration a packet carries (so the interface can translate it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Preamble,
    Dpi,
    SensorOptions,
    Polling,
    Power,
    Buttons,
}

/// Requests from the interface to the worker.
pub enum ToWorker {
    /// Packets, sent in order.
    Send(Vec<(Section, Vec<u8>)>),
}

/// Replies from the worker to the interface.
pub enum FromWorker {
    /// No receiver or no mouse: the text is the technical detail, for the log.
    Searching(String),
    Connected {
        model: u8,
        family: Option<Family>,
    },
    /// The mouse stopped sending events (`false`) or came back (`true`).
    MouseOnline(bool),
    Event(Event),
    Sent(Section),
    Failed(String),
    Log(String),
}

/// The official driver waits 500 ms after every command.
const COMMAND_GAP: Duration = Duration::from_millis(500);
const RETRY: Duration = Duration::from_secs(2);
/// The official driver marks the mouse offline after 6 s without events.
const OFFLINE_AFTER: Duration = Duration::from_secs(6);

pub fn spawn(ctx: egui::Context, rx: Receiver<ToWorker>, tx: Sender<FromWorker>) {
    thread::spawn(move || run(&ctx, &rx, &tx));
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The interface closed, so nobody listens to the worker anymore.
struct Closed;

/// Sends replies to the interface and wakes it up to show them.
struct Bus<'a> {
    ctx: &'a egui::Context,
    tx: &'a Sender<FromWorker>,
}

impl Bus<'_> {
    fn say(&self, m: FromWorker) -> Result<(), Closed> {
        let sent = self.tx.send(m).is_ok();
        self.ctx.request_repaint();
        if sent {
            Ok(())
        } else {
            Err(Closed)
        }
    }
}

/// Decides when the mouse counts as offline, mirroring the official driver.
struct Presence {
    last_event: Instant,
    online: bool,
}

impl Presence {
    fn new(now: Instant) -> Self {
        Presence {
            last_event: now,
            online: true,
        }
    }

    /// `Some(true)` when an event arrives from a mouse that was offline.
    fn heard(&mut self, now: Instant) -> Option<bool> {
        self.last_event = now;
        let back = !self.online;
        self.online = true;
        back.then_some(true)
    }

    /// `Some(false)` the first time the silence outlasts the timeout.
    fn silent(&mut self, now: Instant) -> Option<bool> {
        let gone = self.online && now.duration_since(self.last_event) > OFFLINE_AFTER;
        if gone {
            self.online = false;
        }
        gone.then_some(false)
    }
}

fn run(ctx: &egui::Context, rx: &Receiver<ToWorker>, tx: &Sender<FromWorker>) {
    let bus = Bus { ctx, tx };
    while session(&bus, rx).is_ok() {}
}

fn open_receiver() -> Result<(delux_core::Receiver, u8, Option<Family>), String> {
    let receiver = delux_core::Receiver::open()?;
    let (model, family) = receiver.detect_family()?;
    Ok((receiver, model, family))
}

/// One connection: returns `Ok` when it should reconnect, `Err` when to stop.
fn session(bus: &Bus, rx: &Receiver<ToWorker>) -> Result<(), Closed> {
    let (receiver, model, family) = match open_receiver() {
        Ok(opened) => opened,
        Err(e) => {
            bus.say(FromWorker::Searching(e))?;
            thread::sleep(RETRY);
            return Ok(());
        }
    };
    bus.say(FromWorker::Connected { model, family })?;
    serve(bus, rx, &receiver)
}

fn serve(
    bus: &Bus,
    rx: &Receiver<ToWorker>,
    receiver: &delux_core::Receiver,
) -> Result<(), Closed> {
    let mut presence = Presence::new(Instant::now());
    loop {
        while let Ok(ToWorker::Send(packets)) = rx.try_recv() {
            send_packets(bus, receiver, packets)?;
        }
        match receiver.next_event(Duration::from_millis(200)) {
            Ok(Some((_, ev))) => relay_event(bus, &mut presence, ev)?,
            Ok(None) => {
                if let Some(online) = presence.silent(Instant::now()) {
                    bus.say(FromWorker::MouseOnline(online))?;
                }
            }
            Err(e) => return bus.say(FromWorker::Searching(e)),
        }
    }
}

fn relay_event(bus: &Bus, presence: &mut Presence, ev: Event) -> Result<(), Closed> {
    if let Some(online) = presence.heard(Instant::now()) {
        bus.say(FromWorker::MouseOnline(online))?;
    }
    bus.say(FromWorker::Log(format!("event: {ev:?}")))?;
    bus.say(FromWorker::Event(ev))
}

/// Sends the packets in order; a failed write abandons the rest of the batch.
fn send_packets(
    bus: &Bus,
    receiver: &delux_core::Receiver,
    packets: Vec<(Section, Vec<u8>)>,
) -> Result<(), Closed> {
    for (section, bytes) in packets {
        bus.say(FromWorker::Log(format!(
            "sending {section:?}: {}",
            hex(&bytes)
        )))?;
        match receiver.send(&bytes) {
            Ok(confirmed) => {
                let log = format!("{section:?}: write accepted (acknowledged: {confirmed})");
                bus.say(FromWorker::Log(log))?;
                bus.say(FromWorker::Sent(section))?;
            }
            Err(e) => return bus.say(FromWorker::Failed(format!("{section:?}: {e}"))),
        }
        thread::sleep(COMMAND_GAP);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_mouse_goes_offline_only_after_the_timeout() {
        let t0 = Instant::now();
        let mut presence = Presence::new(t0);
        assert_eq!(presence.silent(t0 + OFFLINE_AFTER), None);
        assert_eq!(
            presence.silent(t0 + OFFLINE_AFTER + Duration::from_millis(1)),
            Some(false)
        );
    }

    #[test]
    fn going_offline_is_reported_once() {
        let t0 = Instant::now();
        let mut presence = Presence::new(t0);
        let late = t0 + OFFLINE_AFTER * 2;
        assert_eq!(presence.silent(late), Some(false));
        assert_eq!(presence.silent(late), None);
    }

    #[test]
    fn an_event_brings_an_offline_mouse_back_once() {
        let t0 = Instant::now();
        let mut presence = Presence::new(t0);
        presence.silent(t0 + OFFLINE_AFTER * 2);
        assert_eq!(presence.heard(t0 + OFFLINE_AFTER * 3), Some(true));
        assert_eq!(presence.heard(t0 + OFFLINE_AFTER * 3), None);
    }

    #[test]
    fn an_event_restarts_the_silence_clock() {
        let t0 = Instant::now();
        let mut presence = Presence::new(t0);
        presence.heard(t0 + OFFLINE_AFTER);
        let later = t0 + OFFLINE_AFTER + Duration::from_secs(1);
        assert_eq!(presence.silent(later), None);
    }
}
