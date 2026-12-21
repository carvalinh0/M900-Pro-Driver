//! Graphical interface of the Delux M900 Pro mouse.
//!
//! Each function is added and validated on hardware one at a time. What is
//! not here yet lives in the CLI (`delux`).

// Without this Windows runs the program as a console application and opens a
// terminal next to the window. Debug builds keep the console for development,
// and so do the tests, which would otherwise lose their output.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app_icon;
mod apply;
mod autostart;
mod buttons;
mod dpi;
mod i18n;
mod profile_store;
mod sensor_options;
mod single_instance;
mod tray;
mod worker;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use apply::{profile_batch, profile_from_screen, screen_from_profile, Screen};
use autostart::StartMode;
use buttons::{buttons_packet, function_label, ButtonsState, CHOICES};
use delux_profile::{Power, Profile, Sensor};
use delux_proto::{
    encode_light, encode_polling, encode_reset, encode_sensor, Battery, ChargeState, Event, Family,
    Lod, Polling, SensorConfig,
};
use dpi::{DpiState, DPI_STEP, MAX_DPI, MIN_DPI};
use eframe::egui;
use i18n::{fill, Lang, Msg};
use profile_store::{is_valid_name, ProfileStore};
use sensor_options::SensorOptions;
use single_instance::{InstanceGuard, Start};
use tray::{Tray, TrayCommand, TrayLabels};
use worker::{FromWorker, Section, ToWorker};

const POLLING_RATES: [Polling; 7] = [
    Polling::Hz125,
    Polling::Hz250,
    Polling::Hz500,
    Polling::Hz1000,
    Polling::Hz2000,
    Polling::Hz4000,
    Polling::Hz8000,
];

const LOG_LINES: usize = 200;

enum Link {
    Searching,
    Connected { model: u8, family: Option<Family> },
}

struct App {
    to_worker: Sender<ToWorker>,
    from_worker: Receiver<FromWorker>,
    lang: Lang,
    link: Link,
    mouse_online: bool,
    battery: Option<Battery>,
    /// Last applied configuration, stored on disk.
    profile: Profile,
    /// Sensor options besides the DPI (not editable on screen yet).
    sensor: SensorConfig,
    /// Sensor options on screen; `sensor` holds the last applied ones.
    options: SensorOptions,
    /// What is on screen (may hold edits that were not applied yet).
    dpi: DpiState,
    /// What was last sent to the mouse.
    applied_dpi: DpiState,
    polling: Polling,
    /// Power settings on screen; `profile.power` holds the last applied ones.
    power: Power,
    buttons: ButtonsState,
    start_mode: StartMode,
    store: Option<ProfileStore>,
    /// The profile last loaded or saved: the one Save writes to and the one that
    /// remembers the stage selected on the mouse.
    active_profile: Option<String>,
    tray: Option<Tray>,
    tray_commands: Option<Receiver<TrayCommand>>,
    /// What the tray menu was last built from, to rebuild it only when it changes.
    tray_menu_key: (Lang, Vec<String>),
    /// Set when the user chose Quit, so the close request is not turned into a hide.
    quitting: bool,
    profile_names: Vec<String>,
    selected_profile: Option<String>,
    new_profile_name: String,
    /// The viewport builder cannot start minimized, so the first frame does it.
    minimize_on_start: bool,
    /// Keeps this copy the only one, and tells when a later copy wants the window.
    instance: Option<InstanceGuard>,
    status: String,
    log: VecDeque<String>,
}

fn config_dir() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|h| h.join(".config")))
    };
    base.map(|b| b.join("delux"))
}

fn load_language() -> Lang {
    config_dir()
        .and_then(|d| std::fs::read_to_string(d.join("language")).ok())
        .and_then(|c| Lang::from_code(&c))
        .unwrap_or_else(|| Lang::from_locale(&sys_locale::get_locale().unwrap_or_default()))
}

/// CI stamps the workspace version with the commit count before building, so
/// the number shown here identifies the exact build.
fn version_label() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

fn save_language(lang: Lang) {
    if let Some(dir) = config_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("language"), lang.code());
    }
}

/// The saved profile, or the default. The second value is the read error, if any.
fn load_profile() -> (Profile, Option<String>) {
    let Some(path) = config_dir().map(|d| d.join("profile.toml")) else {
        return (Profile::default(), None);
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => match Profile::from_toml(&text) {
            Ok(p) => (p, None),
            Err(e) => (Profile::default(), Some(e.to_string())),
        },
        Err(_) => (Profile::default(), None),
    }
}

impl App {
    fn new(ctx: egui::Context, minimize_on_start: bool, instance: Option<InstanceGuard>) -> Self {
        let (to_worker, worker_rx) = channel();
        let (worker_tx, from_worker) = channel();
        worker::spawn(ctx.clone(), worker_rx, worker_tx);

        let lang = load_language();
        let (profile, warning) = load_profile();
        let sensor = profile.sensor_config().unwrap_or_default();
        let polling = profile.polling().unwrap_or(Polling::Hz1000);
        let dpi = DpiState::from_config(&sensor);
        let mut app = App {
            to_worker,
            from_worker,
            lang,
            link: Link::Searching,
            mouse_online: true,
            battery: None,
            applied_dpi: dpi.clone(),
            dpi,
            options: SensorOptions::from_config(&sensor),
            sensor,
            polling,
            power: profile.power.clone(),
            buttons: ButtonsState::from_profile(&profile).unwrap_or_else(|_| {
                ButtonsState::from_profile(&Profile::default()).expect("factory buttons")
            }),
            start_mode: autostart::read(),
            minimize_on_start,
            instance,
            store: config_dir().map(|d| ProfileStore::new(d.join("profiles"))),
            tray: None,
            tray_commands: None,
            tray_menu_key: (lang, Vec::new()),
            quitting: false,
            active_profile: None,
            profile_names: Vec::new(),
            selected_profile: None,
            new_profile_name: String::new(),
            profile,
            status: warning
                .map(|w| fill(Msg::StatusBadProfile.tr(lang), &[&w]))
                .unwrap_or_default(),
            log: VecDeque::new(),
        };
        app.refresh_profiles();
        app.start_tray(ctx);
        app
    }

    fn tray_labels(&self) -> TrayLabels<'static> {
        TrayLabels {
            tooltip: "Delux M900 Pro",
            show: self.t(Msg::TrayShow),
            profiles: self.t(Msg::TrayProfiles),
            no_profiles: self.t(Msg::NoProfile),
            quit: self.t(Msg::TrayQuit),
        }
    }

    /// Without a tray the window keeps closing normally, so it can never get lost.
    fn start_tray(&mut self, ctx: egui::Context) {
        match Tray::new(ctx, &self.tray_labels(), &self.profile_names) {
            Ok((tray, commands)) => {
                self.tray = Some(tray);
                self.tray_commands = Some(commands);
                self.tray_menu_key = (self.lang, self.profile_names.clone());
            }
            Err(e) => self.log(format!("no tray icon: {e}")),
        }
    }

    fn sync_tray_menu(&mut self) {
        let key = (self.lang, self.profile_names.clone());
        let Some(tray) = &self.tray else { return };
        if key == self.tray_menu_key {
            return;
        }
        let result = tray.update_menu(&self.tray_labels(), &self.profile_names);
        self.tray_menu_key = key;
        if let Err(e) = result {
            self.log(format!("tray menu: {e}"));
        }
    }

    fn pump_tray(&mut self, ctx: &egui::Context, family: Option<Family>) {
        while let Some(command) = self.tray_commands.as_ref().and_then(|c| c.try_recv().ok()) {
            match command {
                TrayCommand::Show => show_window(ctx),
                TrayCommand::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                TrayCommand::ApplyProfile(name) => self.apply_named_profile(&name, family),
            }
        }
    }

    /// Hides to the tray instead of closing, unless the user chose Quit.
    fn hide_on_close(&self, ctx: &egui::Context) {
        let wants_close = ctx.input(|i| i.viewport().close_requested());
        if wants_close && self.tray.is_some() && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    /// The mouse cannot be read back, so a profile that is only on screen would
    /// leave the mouse out of step with it. Loading therefore sends it too; with
    /// no writable mouse it stays on screen and the status says so.
    fn apply_named_profile(&mut self, name: &str, family: Option<Family>) {
        self.load_profile_on_screen(name);
        if let Some(f) = family {
            self.apply_screen(f);
        }
    }

    fn refresh_profiles(&mut self) {
        self.profile_names = self
            .store
            .as_ref()
            .and_then(|s| s.names().ok())
            .unwrap_or_default();
        let still_there = |n: &String| self.profile_names.contains(n);
        if !self.selected_profile.as_ref().is_some_and(still_there) {
            self.selected_profile = self.profile_names.first().cloned();
        }
    }

    fn screen(&self) -> Screen {
        Screen {
            dpi: self.dpi.clone(),
            options: self.options,
            polling: self.polling,
            power: self.power.clone(),
            buttons: self.buttons.clone(),
        }
    }

    fn set_status(&mut self, msg: Msg, arg: &str) {
        self.status = fill(self.t(msg), &[arg]);
    }

    fn report_error(&mut self, e: &str) {
        self.status = fill(self.t(Msg::StatusError), &[e]);
    }

    /// Puts the profile on screen. The mouse is not touched.
    fn load_profile_on_screen(&mut self, name: &str) {
        let loaded = match &self.store {
            Some(store) => store.load(name),
            None => Err(self.t(Msg::StatusNoConfigDir).to_owned()),
        };
        match loaded.and_then(|p| screen_from_profile(&p)) {
            Ok(screen) => {
                self.dpi = screen.dpi;
                self.options = screen.options;
                self.polling = screen.polling;
                self.power = screen.power;
                self.buttons = screen.buttons;
                self.active_profile = Some(name.to_owned());
                self.set_status(Msg::StatusProfileLoaded, name);
            }
            Err(e) => self.report_error(&e),
        }
    }

    /// Sends everything on screen to the mouse, in the official driver's order.
    fn apply_screen(&mut self, family: Family) {
        let profile = profile_from_screen(&self.profile, &self.screen());
        match profile_batch(family, &profile) {
            Ok(batch) => {
                self.sensor = profile.sensor_config().unwrap_or_default();
                self.applied_dpi = self.dpi.clone();
                self.profile = profile;
                self.send_batch(batch);
            }
            Err(e) => self.report_error(&e),
        }
    }

    fn save_screen_as(&mut self) {
        let name = self.new_profile_name.trim().to_owned();
        if self.save_screen_to(&name) {
            self.new_profile_name.clear();
        }
    }

    /// Writes what is on screen into the profile `name` and makes it the active one.
    fn save_screen_to(&mut self, name: &str) -> bool {
        if !is_valid_name(name) {
            self.status = self.t(Msg::StatusBadProfileName).to_owned();
            return false;
        }
        let profile = profile_from_screen(&self.profile, &self.screen());
        let saved = match &self.store {
            Some(store) => store.save(name, &profile),
            None => Err(self.t(Msg::StatusNoConfigDir).to_owned()),
        };
        match saved {
            Ok(()) => {
                self.set_status(Msg::StatusProfileSaved, name);
                self.active_profile = Some(name.to_owned());
                self.selected_profile = Some(name.to_owned());
                self.refresh_profiles();
                true
            }
            Err(e) => {
                self.report_error(&e);
                false
            }
        }
    }

    /// The stage selected on the mouse is the one setting that changes without
    /// the user pressing Save, so the active profile keeps it by itself.
    fn remember_stage(&mut self, stage: u8) {
        let (Some(store), Some(name)) = (&self.store, &self.active_profile) else {
            return;
        };
        if let Err(e) = store.set_current_stage(name, stage) {
            self.report_error(&e);
        }
    }

    fn delete_profile(&mut self, name: &str) {
        let deleted = self.store.as_ref().map_or(Ok(()), |s| s.delete(name));
        match deleted {
            Ok(()) => {
                self.set_status(Msg::StatusProfileDeleted, name);
                if self.active_profile.as_deref() == Some(name) {
                    self.active_profile = None;
                }
                self.refresh_profiles();
            }
            Err(e) => self.report_error(&e),
        }
    }

    fn profiles_panel(&mut self, ui: &mut egui::Ui, family: Option<Family>) {
        ui.horizontal(|ui| {
            ui.heading(self.t(Msg::ProfilesTitle));
            self.help(ui, Msg::HelpProfiles);
        });
        let none = self.t(Msg::NoProfile).to_owned();
        let selected = self.selected_profile.clone();
        let active = self.active_profile.clone();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("profile")
                .selected_text(selected.clone().unwrap_or(none))
                .show_ui(ui, |ui| {
                    for name in &self.profile_names {
                        ui.selectable_value(&mut self.selected_profile, Some(name.clone()), name);
                    }
                });
            ui.add_enabled_ui(selected.is_some(), |ui| {
                if ui.button(self.t(Msg::LoadProfile)).clicked() {
                    if let Some(name) = &selected {
                        self.apply_named_profile(name, family);
                    }
                }
                if ui.button(self.t(Msg::DeleteProfile)).clicked() {
                    if let Some(name) = &selected {
                        self.delete_profile(name);
                    }
                }
            });
            let save_label = fill(self.t(Msg::SaveProfile), &[active.as_deref().unwrap_or("")]);
            if ui
                .add_enabled(active.is_some(), egui::Button::new(save_label))
                .clicked()
            {
                if let Some(name) = &active {
                    self.save_screen_to(name);
                }
            }
            let apply = ui.add_enabled(
                family.is_some(),
                egui::Button::new(self.t(Msg::ApplyProfile)),
            );
            if let (true, Some(f)) = (apply.clicked(), family) {
                self.apply_screen(f);
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_profile_name).desired_width(160.0));
            let can_save = !self.new_profile_name.trim().is_empty();
            if ui
                .add_enabled(can_save, egui::Button::new(self.t(Msg::SaveProfileAs)))
                .clicked()
            {
                self.save_screen_as();
            }
        });
    }

    fn t(&self, m: Msg) -> &'static str {
        m.tr(self.lang)
    }

    fn log(&mut self, line: impl Into<String>) {
        if self.log.len() >= LOG_LINES {
            self.log.pop_front();
        }
        let now = chrono::Local::now().time();
        self.log.push_back(format_log_line(now, &line.into()));
    }

    fn section_name(&self, s: Section) -> &'static str {
        match s {
            Section::Dpi => self.t(Msg::NameDpi),
            Section::Polling => self.t(Msg::NamePolling),
            Section::Power => self.t(Msg::NamePower),
            Section::Buttons => self.t(Msg::NameButtons),
            Section::Preamble => self.t(Msg::NamePreamble),
            Section::SensorOptions => self.t(Msg::NameSensorOptions),
        }
    }

    fn save_profile(&mut self) {
        self.profile.sensor = Sensor::from_config(&self.sensor);
        self.profile.polling_hz = self.polling.hz();
        let Some(dir) = config_dir() else { return };
        let path = dir.join("profile.toml");
        let result = std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&path, self.profile.to_toml()));
        if let Err(e) = result {
            self.status = format!("{}: {e}", path.display());
        }
    }

    fn pump(&mut self) {
        while let Ok(msg) = self.from_worker.try_recv() {
            match msg {
                FromWorker::Searching(why) => {
                    self.log(format!("no receiver/mouse: {why}"));
                    self.link = Link::Searching;
                    self.battery = None;
                }
                FromWorker::Connected { model, family } => {
                    self.log(format!("connected: model 0x{model:02X} ({family:?})"));
                    self.link = Link::Connected { model, family };
                    self.mouse_online = true;
                    self.status.clear();
                }
                FromWorker::MouseOnline(online) => {
                    self.mouse_online = online;
                    if !online {
                        self.battery = None;
                    }
                }
                FromWorker::Event(Event::Battery(b)) => self.battery = Some(b),
                FromWorker::Event(Event::DpiStage(n)) if (1..=8).contains(&n) => {
                    // The mouse's DPI button changed the stage.
                    let i = usize::from(n) - 1;
                    if self.dpi.enabled[i] && i < self.dpi.shown {
                        self.dpi.current = i;
                    }
                    if self.applied_dpi.enabled[i] {
                        self.applied_dpi.current = i;
                        self.sensor.current_stage = n;
                        self.save_profile();
                        self.remember_stage(n);
                    }
                }
                FromWorker::Event(_) => {}
                FromWorker::Sent(section) => {
                    let name = self.section_name(section);
                    self.status = fill(self.t(Msg::StatusSent), &[name]);
                    self.save_profile();
                }
                FromWorker::Failed(e) => {
                    self.log(format!("failure: {e}"));
                    self.status = fill(self.t(Msg::StatusError), &[&e]);
                }
                FromWorker::Log(line) => self.log(line),
            }
        }
    }

    /// `Some(family)` if the mouse is on and its layout was confirmed.
    fn writable_family(&self) -> Option<Family> {
        match self.link {
            Link::Connected {
                family: Some(f), ..
            } if f.verified() => Some(f),
            _ => None,
        }
    }

    fn send(&mut self, section: Section, bytes: Vec<u8>) {
        self.send_batch(vec![(section, bytes)]);
    }

    fn send_batch(&mut self, packets: Vec<(Section, Vec<u8>)>) {
        if self.to_worker.send(ToWorker::Send(packets)).is_err() {
            self.status = fill(
                self.t(Msg::StatusError),
                &[self.t(Msg::StatusWorkerStopped)],
            );
        }
    }

    /// Sends the sensor with the DPI from `state`; `true` if it was sent.
    fn send_dpi(&mut self, family: Family, state: &DpiState) -> bool {
        let mut cfg = self.sensor.clone();
        state.apply_to(&mut cfg);
        match encode_sensor(family, &cfg) {
            Ok(bytes) => {
                self.sensor = cfg;
                self.applied_dpi = state.clone();
                self.send(Section::Dpi, bytes.to_vec());
                true
            }
            Err(e) => {
                self.status = fill(self.t(Msg::StatusError), &[&e.to_string()]);
                false
            }
        }
    }

    /// Sends the sensor packet with the on-screen options and the DPI stages
    /// that were already applied, so unapplied DPI edits are not sent by accident.
    fn apply_options(&mut self, family: Family) {
        let mut cfg = self.sensor.clone();
        self.applied_dpi.apply_to(&mut cfg);
        self.options.apply_to(&mut cfg);
        match encode_sensor(family, &cfg) {
            Ok(bytes) => {
                self.sensor = cfg;
                self.send(Section::SensorOptions, bytes.to_vec());
            }
            Err(e) => self.status = fill(self.t(Msg::StatusError), &[&e.to_string()]),
        }
    }

    fn apply_dpi(&mut self, family: Family) {
        let state = self.dpi.clone();
        self.send_dpi(family, &state);
    }

    /// Sends the power section. Its packet also carries the light bytes, which
    /// stay at the factory values because the M900 Pro has no lighting.
    fn apply_power(&mut self, family: Family) {
        match power_batch(family, &self.profile, &self.power) {
            Ok(batch) => {
                self.profile.power = self.power.clone();
                self.send_batch(batch);
            }
            Err(e) => self.status = fill(self.t(Msg::StatusError), &[&e]),
        }
    }

    /// Sends the button map. Only the five buttons on screen differ from the
    /// factory map; the packet still carries all 18 slots.
    fn apply_buttons(&mut self, family: Family) {
        let mut profile = self.profile.clone();
        self.buttons.write_to(&mut profile);
        match buttons_packet(family, &profile) {
            Ok(bytes) => {
                self.profile = profile;
                self.send(Section::Buttons, bytes);
            }
            Err(e) => self.report_error(&e),
        }
    }

    fn buttons_panel(&mut self, ui: &mut egui::Ui, family: Option<Family>) {
        ui.horizontal(|ui| {
            ui.heading(self.t(Msg::ButtonsTitle));
            self.help(ui, Msg::HelpButtons);
        });
        let lang = self.lang;
        let slots = [
            Msg::SlotLeft,
            Msg::SlotRight,
            Msg::SlotWheel,
            Msg::SlotForward,
            Msg::SlotBackward,
        ];
        egui::Grid::new("buttons_grid").show(ui, |ui| {
            for (i, slot) in slots.into_iter().enumerate() {
                ui.label(slot.tr(lang));
                let current = self.buttons.functions[i];
                egui::ComboBox::from_id_salt(("button", i))
                    .selected_text(function_label(&current, lang))
                    .show_ui(ui, |ui| {
                        for choice in CHOICES {
                            let label = function_label(&choice, lang);
                            ui.selectable_value(&mut self.buttons.functions[i], choice, label);
                        }
                    });
                ui.end_row();
            }
        });
        self.buttons_apply_row(ui, family);
    }

    fn buttons_apply_row(&mut self, ui: &mut egui::Ui, family: Option<Family>) {
        let has_left = self.buttons.has_left();
        if !has_left {
            ui.colored_label(ui.visuals().warn_fg_color, self.t(Msg::NeedLeftClick));
        }
        let pro8k = family == Some(Family::Ms4);
        if family.is_some() && !pro8k {
            ui.weak(self.t(Msg::ButtonsOnlyPro8k));
        }
        ui.add_space(6.0);
        let apply = ui.add_enabled(
            pro8k && has_left,
            egui::Button::new(self.t(Msg::ApplyButtons)),
        );
        if let (true, Some(f)) = (apply.clicked(), family) {
            self.apply_buttons(f);
        }
    }

    fn change_startup(&mut self, previous: StartMode) {
        match autostart::write(self.start_mode) {
            Ok(()) => self.status = self.t(Msg::StatusStartSaved).to_owned(),
            Err(e) => {
                self.start_mode = previous;
                self.status = fill(self.t(Msg::StatusError), &[&e.to_string()]);
            }
        }
    }

    /// Changes only the current stage, without sending edits not yet applied.
    fn select_stage(&mut self, i: usize, family: Option<Family>) {
        if !self.dpi.set_current(i) {
            return;
        }
        if let Some(f) = family {
            let mut state = self.applied_dpi.clone();
            if state.set_current(i) && self.send_dpi(f, &state) {
                self.remember_stage(i as u8 + 1);
            }
        }
    }

    fn help(&self, ui: &mut egui::Ui, msg: Msg) {
        ui.weak("(?)").on_hover_text(self.t(msg));
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Delux M900 Pro");
            ui.separator();
            match &self.link {
                Link::Connected { model, family } if self.mouse_online => {
                    let name = match family {
                        Some(Family::Ms4) => "M900 Pro 8K",
                        Some(_) => "M900 Pro",
                        None => self.t(Msg::UnknownModel),
                    };
                    ui.colored_label(egui::Color32::LIGHT_GREEN, "●");
                    ui.label(format!(
                        "{} · {name} (0x{model:02X})",
                        self.t(Msg::Connected)
                    ));
                }
                Link::Connected { .. } => {
                    ui.colored_label(egui::Color32::YELLOW, "●");
                    ui.label(self.t(Msg::MouseAsleep));
                }
                Link::Searching => {
                    ui.colored_label(egui::Color32::GRAY, "●");
                    ui.label(format!(
                        "{} · {}",
                        self.t(Msg::NoConnection),
                        self.t(Msg::Searching)
                    ));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut lang = self.lang;
                egui::ComboBox::from_id_salt("lang")
                    .selected_text(lang.native_name())
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut lang, l, l.native_name());
                        }
                    });
                if lang != self.lang {
                    self.lang = lang;
                    save_language(lang);
                }
                ui.label(self.t(Msg::Language));
                ui.separator();
                match self.battery {
                    Some(b) => {
                        let state = match b.state {
                            ChargeState::Discharging => self.t(Msg::Discharging),
                            ChargeState::Charging => self.t(Msg::Charging),
                            ChargeState::Full => self.t(Msg::Full),
                            ChargeState::Unknown(_) => "",
                        };
                        ui.label(state);
                        let pct = if b.state == ChargeState::Full {
                            100
                        } else {
                            b.percent.min(100)
                        };
                        ui.add(
                            egui::ProgressBar::new(f32::from(pct) / 100.0)
                                .desired_width(110.0)
                                .text(format!("{pct} %")),
                        )
                        .on_hover_text(self.t(Msg::HelpBattery));
                    }
                    None => {
                        ui.label(self.t(Msg::BatteryWaiting));
                    }
                }
                ui.separator();
                ui.weak(version_label());
            });
        });
    }

    fn dpi_panel(&mut self, ui: &mut egui::Ui, family: Option<Family>) {
        ui.horizontal(|ui| {
            ui.heading(self.t(Msg::DpiTitle));
            self.help(ui, Msg::HelpDpi);
        });

        let mut selected: Option<usize> = None;
        let mut remove = false;
        egui::Grid::new("dpi_grid")
            .num_columns(6)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.label("");
                ui.label(self.t(Msg::ColOn))
                    .on_hover_text(self.t(Msg::HelpStageOn));
                ui.label(self.t(Msg::ColStage));
                ui.label(self.t(Msg::DpiTitle));
                ui.label(self.t(Msg::ColColor))
                    .on_hover_text(self.t(Msg::HelpColor));
                ui.label("");
                ui.end_row();
                for i in 0..self.dpi.shown {
                    let is_current = self.dpi.current == i;
                    let r = ui
                        .add_enabled(self.dpi.enabled[i], egui::RadioButton::new(is_current, ""))
                        .on_hover_text(self.t(Msg::HelpStageNow));
                    if r.clicked() && !is_current {
                        selected = Some(i);
                    }

                    let mut on = self.dpi.enabled[i];
                    if ui.checkbox(&mut on, "").changed() {
                        self.dpi.set_enabled(i, on);
                    }
                    ui.label(format!("{}", i + 1));

                    dpi_value_edit(ui, &mut self.dpi, i);
                    ui.add_enabled_ui(self.dpi.enabled[i], |ui| {
                        ui.color_edit_button_srgb(&mut self.dpi.colors[i]);
                    });
                    if i + 1 == self.dpi.shown && self.dpi.shown > 1 {
                        if ui
                            .small_button("−")
                            .on_hover_text(self.t(Msg::RemoveStage))
                            .clicked()
                        {
                            remove = true;
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        if remove {
            self.dpi.remove_last();
        }
        if let Some(i) = selected {
            self.select_stage(i, family);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.dpi.can_add(), egui::Button::new(self.t(Msg::AddStage)))
                .clicked()
            {
                self.dpi.add_stage();
            }
            let apply = ui.add_enabled(family.is_some(), egui::Button::new(self.t(Msg::ApplyDpi)));
            if apply.clicked() {
                if let Some(f) = family {
                    self.apply_dpi(f);
                }
            }
            if family.is_none() {
                ui.label(self.t(Msg::NeedMouse));
            }
        });
    }

    fn sensor_panel(&mut self, ui: &mut egui::Ui, family: Option<Family>) {
        ui.horizontal(|ui| {
            ui.heading(self.t(Msg::SensorTitle));
            self.help(ui, Msg::HelpSensor);
        });
        ui.horizontal(|ui| {
            ui.label(self.t(Msg::LodLabel));
            self.help(ui, Msg::HelpLod);
            ui.selectable_value(&mut self.options.lod, Lod::Mm1, "1 mm");
            ui.selectable_value(&mut self.options.lod, Lod::Mm2, "2 mm");
        });
        let toggles = [
            (Msg::RippleLabel, Msg::HelpRipple),
            (Msg::AngleLabel, Msg::HelpAngle),
            (Msg::MotionLabel, Msg::HelpMotion),
        ];
        let flags = [
            &mut self.options.ripple_control,
            &mut self.options.angle_snapping,
            &mut self.options.motion_sync,
        ];
        for ((label, help), flag) in toggles.into_iter().zip(flags) {
            ui.horizontal(|ui| {
                ui.checkbox(flag, label.tr(self.lang));
                ui.weak("(?)").on_hover_text(help.tr(self.lang));
            });
        }
        ui.add_space(6.0);
        let btn = ui.add_enabled(
            family.is_some(),
            egui::Button::new(self.t(Msg::ApplySensor)),
        );
        if let (true, Some(f)) = (btn.clicked(), family) {
            self.apply_options(f);
        }
    }

    fn polling_panel(&mut self, ui: &mut egui::Ui, family: Option<Family>) {
        ui.horizontal(|ui| {
            ui.heading(self.t(Msg::PollingTitle));
            self.help(ui, Msg::HelpPolling);
        });
        ui.horizontal_wrapped(|ui| {
            for rate in POLLING_RATES {
                ui.selectable_value(&mut self.polling, rate, format!("{} Hz", rate.hz()));
            }
        });
        ui.add_space(6.0);
        let btn = ui.add_enabled(
            family.is_some(),
            egui::Button::new(self.t(Msg::ApplyPolling)),
        );
        if btn.clicked() {
            if let Some(f) = family {
                let bytes = encode_polling(f, self.polling).to_vec();
                self.send(Section::Polling, bytes);
            }
        }
    }

    fn power_panel(&mut self, ui: &mut egui::Ui, family: Option<Family>) {
        ui.horizontal(|ui| ui.heading(self.t(Msg::PowerTitle)));
        ui.horizontal(|ui| {
            ui.label(self.t(Msg::SleepLabel));
            self.help(ui, Msg::HelpSleep);
            ui.add(egui::Slider::new(&mut self.power.sleep_minutes, 1..=20).suffix(" min"));
        });
        ui.horizontal(|ui| {
            ui.label(self.t(Msg::KeyResponseLabel));
            self.help(ui, Msg::HelpKeyResponse);
            let slider = egui::Slider::new(&mut self.power.key_response_ms, 2..=50)
                .step_by(2.0)
                .suffix(" ms");
            ui.add(slider);
        });
        ui.add_space(6.0);
        let btn = ui.add_enabled(family.is_some(), egui::Button::new(self.t(Msg::ApplyPower)));
        if let (true, Some(f)) = (btn.clicked(), family) {
            self.apply_power(f);
        }
    }

    fn startup_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(self.t(Msg::StartupTitle));
            self.help(ui, Msg::HelpStartup);
        });
        let previous = self.start_mode;
        let choices = [
            (StartMode::Off, Msg::StartOff),
            (StartMode::Minimized, Msg::StartMinimized),
            (StartMode::Normal, Msg::StartNormal),
        ];
        for (mode, msg) in choices {
            let label = self.t(msg);
            ui.radio_value(&mut self.start_mode, mode, label);
        }
        if self.start_mode != previous {
            self.change_startup(previous);
        }
    }

    fn log_panel(&mut self, ui: &mut egui::Ui) {
        let title = self.t(Msg::Diagnostics);
        let header = egui::CollapsingHeader::new(title).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(self.t(Msg::CopyLog)).clicked() {
                    let text = self.log.iter().cloned().collect::<Vec<_>>().join("\n");
                    ui.ctx().copy_text(text);
                }
                ui.weak(self.t(Msg::LogHelp));
            });
            egui::ScrollArea::vertical()
                .max_height(160.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
        });
        let _ = header;
    }
}

/// Builds the `0x05` packet for the given power settings on top of `profile`.
fn power_packet(family: Family, profile: &Profile, power: &Power) -> Result<Vec<u8>, String> {
    let mut profile = profile.clone();
    profile.power = power.clone();
    let cfg = profile.light_config().map_err(|e| e.to_string())?;
    let bytes = encode_light(family, &cfg).map_err(|e| e.to_string())?;
    Ok(bytes.to_vec())
}

/// The official driver sends the `0x0C` preamble before every apply, so the
/// power section does the same until we know whether the mouse needs it.
fn power_batch(
    family: Family,
    profile: &Profile,
    power: &Power,
) -> Result<Vec<(Section, Vec<u8>)>, String> {
    let packet = power_packet(family, profile, power)?;
    Ok(vec![
        (Section::Preamble, encode_reset().to_vec()),
        (Section::Power, packet),
    ])
}

fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

fn format_log_line(at: chrono::NaiveTime, text: &str) -> String {
    format!("[{}] {text}", at.format("%H:%M:%S"))
}

fn dpi_value_edit(ui: &mut egui::Ui, dpi: &mut DpiState, i: usize) {
    let mut v = dpi.dpi[i];
    let drag = egui::DragValue::new(&mut v)
        .range(MIN_DPI..=MAX_DPI)
        .speed(f64::from(DPI_STEP))
        .update_while_editing(false);
    if ui.add_enabled(dpi.enabled[i], drag).changed() {
        dpi.set_dpi(i, v);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.pump();
        let ctx = ui.ctx().clone();
        self.hide_on_close(&ctx);
        self.sync_tray_menu();
        if std::mem::take(&mut self.minimize_on_start) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        let family = self.writable_family();
        self.pump_tray(&ctx, family);
        if self
            .instance
            .as_ref()
            .is_some_and(InstanceGuard::take_show_request)
        {
            show_window(&ctx);
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            self.top_bar(ui);
            ui.add_space(4.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(2.0);
            let text = if self.status.is_empty() {
                self.t(Msg::StatusReady).to_owned()
            } else {
                self.status.clone()
            };
            ui.label(text);
            ui.add_space(2.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.profiles_panel(ui, family);
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                self.dpi_panel(ui, family);
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                self.sensor_panel(ui, family);
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                self.polling_panel(ui, family);
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                self.power_panel(ui, family);
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                self.buttons_panel(ui, family);
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                self.startup_panel(ui);
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                self.log_panel(ui);
            });
        });
    }
}

fn main() -> eframe::Result {
    let minimized = std::env::args().any(|a| a == autostart::MINIMIZED_FLAG);
    let instance =
        match config_dir().map_or(Start::Run(None), |d| single_instance::start(&d, minimized)) {
            Start::Quit => return Ok(()),
            Start::Run(guard) => guard,
        };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Delux M900 Pro")
        .with_inner_size([700.0, 620.0])
        .with_min_inner_size([560.0, 440.0]);
    if let Ok(icon) = app_icon::window() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Delux M900 Pro",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc.egui_ctx.clone(), minimized, instance)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn the_version_label_is_the_package_version_with_a_v() {
        assert_eq!(version_label(), format!("v{}", env!("CARGO_PKG_VERSION")));
    }

    use egui_kittest::Harness;

    fn harness_for_stage_one() -> Harness<'static, DpiState> {
        let state = DpiState::from_config(&SensorConfig::default());
        Harness::builder()
            .with_accessibility_check(false)
            .build_ui_state(|ui, state| dpi_value_edit(ui, state, 0), state)
    }

    #[test]
    fn typing_80_is_rounded_to_a_valid_dpi_once_confirmed() {
        let mut harness = harness_for_stage_one();
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::SpinButton)
            .click();
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::SpinButton)
            .type_text("80");
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();

        assert_eq!(harness.state().dpi[0], 100);
    }

    fn shown_dpi(harness: &Harness<'static, DpiState>) -> u16 {
        let node = harness.get_by_role(egui::accesskit::Role::SpinButton);
        let text = node.value().unwrap_or_default();
        text.trim()
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {text:?}"))
    }

    #[test]
    fn the_field_follows_a_dpi_that_changes_from_outside() {
        let mut harness = harness_for_stage_one();
        harness.run();
        harness.state_mut().dpi[0] = 2000;
        harness.run();
        assert_eq!(shown_dpi(&harness), 2000);
    }

    #[test]
    fn the_field_follows_a_dpi_that_changes_after_it_was_edited() {
        let mut harness = harness_for_stage_one();
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::SpinButton)
            .click();
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::SpinButton)
            .type_text("900");
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert_eq!(shown_dpi(&harness), 900);

        harness.state_mut().dpi[0] = 2000;
        harness.run();
        assert_eq!(shown_dpi(&harness), 2000);
    }

    #[test]
    fn log_lines_start_with_the_wall_clock_time() {
        let at = chrono::NaiveTime::from_hms_opt(14, 3, 9).unwrap();
        assert_eq!(format_log_line(at, "sent"), "[14:03:09] sent");
    }

    #[test]
    fn typing_800_keeps_the_typed_digits_until_confirmed() {
        let mut harness = harness_for_stage_one();
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::SpinButton)
            .click();
        harness.run();

        for digit in ["8", "0", "0"] {
            harness
                .get_by_role(egui::accesskit::Role::SpinButton)
                .type_text(digit);
            harness.run();
        }
        harness.key_press(egui::Key::Enter);
        harness.run();

        assert_eq!(harness.state().dpi[0], 800);
    }

    #[test]
    fn power_packet_for_the_slowest_sleep_and_key_response_is_pinned() {
        let power = Power {
            sleep_minutes: 20,
            key_response_ms: 50,
        };
        let bytes = power_packet(Family::Ms4, &Profile::default(), &power).unwrap();
        let expected = [
            0x05, 0x0F, 0x01, 0x70, 0x13, 0x48, 0x00, 0x00, 0xFF, 0x02, 0x19, 0x01, 0xE5, 0x00,
            0x00,
        ];
        assert_eq!(bytes, expected);
    }

    #[test]
    fn factory_power_matches_the_factory_light_packet() {
        let bytes = power_packet(Family::Ms4, &Profile::default(), &Power::default()).unwrap();
        let factory =
            delux_proto::encode_light(Family::Ms4, &delux_proto::LightConfig::default()).unwrap();
        assert_eq!(bytes, factory);
    }

    #[test]
    fn power_is_sent_after_the_preamble_like_the_official_driver_does() {
        let batch = power_batch(Family::Ms4, &Profile::default(), &Power::default()).unwrap();
        let sections: Vec<Section> = batch.iter().map(|(s, _)| *s).collect();
        assert_eq!(sections, [Section::Preamble, Section::Power]);
        assert_eq!(
            batch[0].1,
            [0x0C, 0x0A, 0x01, 0xFE, 0x01, 0xFE, 0, 0, 0, 0],
            "bytes read from the official driver's apply routine for MS_4"
        );
    }

    #[test]
    fn odd_key_response_is_refused_instead_of_rounded() {
        let power = Power {
            sleep_minutes: 10,
            key_response_ms: 7,
        };
        assert!(power_packet(Family::Ms4, &Profile::default(), &power).is_err());
    }
}
