//! System tray icon: show the window, switch profile, quit.
//!
//! The tray lives on the OS side, so its clicks arrive on other threads. They
//! are turned into [`TrayCommand`]s on a channel that the interface drains.

use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const SHOW_ID: &str = "show";
const QUIT_ID: &str = "quit";
/// Profile ids carry a prefix so a profile named "quit" cannot be mistaken for the Quit item.
const PROFILE_PREFIX: &str = "profile:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    Show,
    Quit,
    ApplyProfile(String),
}

/// Menu texts, already translated by the caller.
pub struct TrayLabels<'a> {
    pub tooltip: &'a str,
    pub show: &'a str,
    pub profiles: &'a str,
    pub no_profiles: &'a str,
    pub quit: &'a str,
}

fn profile_menu_id(name: &str) -> String {
    format!("{PROFILE_PREFIX}{name}")
}

fn command_from_id(id: &str) -> Option<TrayCommand> {
    if let Some(name) = id.strip_prefix(PROFILE_PREFIX) {
        return Some(TrayCommand::ApplyProfile(name.to_owned()));
    }
    match id {
        SHOW_ID => Some(TrayCommand::Show),
        QUIT_ID => Some(TrayCommand::Quit),
        _ => None,
    }
}

fn build_menu(labels: &TrayLabels, profile_names: &[String]) -> Result<Menu, String> {
    let err = |e: tray_icon::menu::Error| e.to_string();
    let show = MenuItem::with_id(SHOW_ID, labels.show, true, None);
    let quit = MenuItem::with_id(QUIT_ID, labels.quit, true, None);
    let profiles = Submenu::new(labels.profiles, !profile_names.is_empty());
    for name in profile_names {
        let item = MenuItem::with_id(profile_menu_id(name), name, true, None);
        profiles.append(&item).map_err(err)?;
    }
    if profile_names.is_empty() {
        let none = MenuItem::new(labels.no_profiles, false, None);
        profiles.append(&none).map_err(err)?;
    }
    let menu = Menu::new();
    menu.append_items(&[&show, &profiles, &PredefinedMenuItem::separator(), &quit])
        .map_err(err)?;
    Ok(menu)
}

pub struct Tray {
    icon: TrayIcon,
}

impl Tray {
    /// Creates the tray icon. Must run on the thread that owns the window's event loop.
    pub fn new(
        ctx: egui::Context,
        labels: &TrayLabels,
        profile_names: &[String],
    ) -> Result<(Tray, Receiver<TrayCommand>), String> {
        let (tx, rx) = channel();
        forward_menu_clicks(tx.clone(), ctx.clone());
        forward_icon_clicks(tx, ctx);

        let art = crate::app_icon::tray()?;
        let icon = Icon::from_rgba(art.rgba, art.width, art.height).map_err(|e| e.to_string())?;
        let menu = build_menu(labels, profile_names)?;
        let icon = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(labels.tooltip)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| e.to_string())?;
        Ok((Tray { icon }, rx))
    }

    /// Rebuilds the menu after the language or the list of profiles changed.
    pub fn update_menu(&self, labels: &TrayLabels, profile_names: &[String]) -> Result<(), String> {
        let menu = build_menu(labels, profile_names)?;
        self.icon.set_menu(Some(Box::new(menu)));
        self.icon
            .set_tooltip(Some(labels.tooltip))
            .map_err(|e| e.to_string())
    }
}

fn forward_menu_clicks(tx: Sender<TrayCommand>, ctx: egui::Context) {
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if let Some(command) = command_from_id(&event.id.0) {
            let _ = tx.send(command);
            ctx.request_repaint();
        }
    }));
}

fn forward_icon_clicks(tx: Sender<TrayCommand>, ctx: egui::Context) {
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        let left_click = matches!(
            event,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        );
        if left_click {
            let _ = tx.send(TrayCommand::Show);
            ctx.request_repaint();
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_back_to_commands() {
        assert_eq!(command_from_id(SHOW_ID), Some(TrayCommand::Show));
        assert_eq!(command_from_id(QUIT_ID), Some(TrayCommand::Quit));
        assert_eq!(
            command_from_id(&profile_menu_id("Game 1")),
            Some(TrayCommand::ApplyProfile("Game 1".into()))
        );
    }

    #[test]
    fn a_profile_name_that_looks_like_an_id_is_still_a_profile() {
        let id = profile_menu_id("quit");
        assert_eq!(
            command_from_id(&id),
            Some(TrayCommand::ApplyProfile("quit".into()))
        );
    }

    #[test]
    fn unknown_ids_are_ignored() {
        assert_eq!(command_from_id("something else"), None);
        assert_eq!(command_from_id(""), None);
    }
}
