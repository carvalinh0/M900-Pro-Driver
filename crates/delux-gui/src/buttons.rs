//! Button assignments the official driver lets the user change on the M900 Pro 8K.
//!
//! The `0x08` packet carries all 18 slots, but the official driver shows only
//! five of them for this model (`res/MS/MS_4/ms_4_page.xml`, rows 1, 2, 3, 7 and
//! 8). The others, including the DPI button, stay at the factory values.

use delux_profile::{format_function, Profile};
use delux_proto::{encode_buttons, ButtonFunction, Family};

use crate::i18n::{Lang, Msg};

/// Slots (0-based) of left, right, wheel click, forward and backward.
pub const EDITABLE_SLOTS: [usize; 5] = [0, 1, 2, 6, 7];

/// The functions in the official driver's list for these buttons that have a
/// profile name. Macros and keyboard shortcuts are left out until they exist here.
pub const CHOICES: [ButtonFunction; 23] = [
    ButtonFunction::Left,
    ButtonFunction::Right,
    ButtonFunction::Middle,
    ButtonFunction::Backward,
    ButtonFunction::Forward,
    ButtonFunction::DoubleClick,
    ButtonFunction::FireButton,
    ButtonFunction::ScrollUp,
    ButtonFunction::ScrollDown,
    ButtonFunction::TiltLeft,
    ButtonFunction::TiltRight,
    ButtonFunction::DpiCycle,
    ButtonFunction::DpiUp,
    ButtonFunction::DpiDown,
    ButtonFunction::MediaPlayer,
    ButtonFunction::PrevTrack,
    ButtonFunction::NextTrack,
    ButtonFunction::PlayPause,
    ButtonFunction::Stop,
    ButtonFunction::Mute,
    ButtonFunction::VolumeUp,
    ButtonFunction::VolumeDown,
    ButtonFunction::Disabled,
];

/// Display name of a function. Functions the list does not offer (macros, shortcuts
/// written by hand in a profile) show their profile name instead.
pub fn function_label(function: &ButtonFunction, lang: Lang) -> String {
    use ButtonFunction::*;
    let msg = match function {
        Left => Msg::FnLeft,
        Right => Msg::FnRight,
        Middle => Msg::FnMiddle,
        Backward => Msg::FnBackward,
        Forward => Msg::FnForward,
        DoubleClick => Msg::FnDoubleClick,
        FireButton => Msg::FnFire,
        ScrollUp => Msg::FnScrollUp,
        ScrollDown => Msg::FnScrollDown,
        TiltLeft => Msg::FnTiltLeft,
        TiltRight => Msg::FnTiltRight,
        DpiCycle => Msg::FnDpiCycle,
        DpiUp => Msg::FnDpiUp,
        DpiDown => Msg::FnDpiDown,
        MediaPlayer => Msg::FnMediaPlayer,
        PrevTrack => Msg::FnPrevTrack,
        NextTrack => Msg::FnNextTrack,
        PlayPause => Msg::FnPlayPause,
        Stop => Msg::FnStop,
        Mute => Msg::FnMute,
        VolumeUp => Msg::FnVolumeUp,
        VolumeDown => Msg::FnVolumeDown,
        Disabled => Msg::FnDisabled,
        Keyboard { .. } | Macro(_) | Raw(_) => {
            return format_function(function).unwrap_or_else(|| "?".to_owned())
        }
    };
    msg.tr(lang).to_owned()
}

/// What the five buttons do, in the order of [`EDITABLE_SLOTS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonsState {
    pub functions: [ButtonFunction; 5],
}

impl ButtonsState {
    /// Reads the five buttons from the profile; the rest of its map is not shown.
    pub fn from_profile(profile: &Profile) -> Result<Self, String> {
        let map = profile.button_map(Family::Ms4).map_err(|e| e.to_string())?;
        Ok(ButtonsState {
            functions: EDITABLE_SLOTS.map(|slot| map.0[slot]),
        })
    }

    /// Writes only the five visible slots, so hidden ones keep their factory value.
    pub fn write_to(&self, profile: &mut Profile) {
        for (slot, function) in EDITABLE_SLOTS.into_iter().zip(&self.functions) {
            if let Some(name) = format_function(function) {
                profile.buttons.insert((slot + 1).to_string(), name);
            }
        }
    }

    /// The official driver refuses a map without a left click.
    pub fn has_left(&self) -> bool {
        self.functions.contains(&ButtonFunction::Left)
    }
}

/// The `0x08` packet for the profile's button map.
pub fn buttons_packet(family: Family, profile: &Profile) -> Result<Vec<u8>, String> {
    let map = profile.button_map(family).map_err(|e| e.to_string())?;
    Ok(encode_buttons(&map).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use delux_proto::{encode_buttons, ButtonMap, Family};

    #[test]
    fn a_default_profile_shows_the_factory_buttons() {
        let state = ButtonsState::from_profile(&Profile::default()).unwrap();
        assert_eq!(
            state.functions,
            [
                ButtonFunction::Left,
                ButtonFunction::Right,
                ButtonFunction::Middle,
                ButtonFunction::Forward,
                ButtonFunction::Backward,
            ]
        );
    }

    #[test]
    fn unchanged_buttons_send_the_factory_packet() {
        let packet = buttons_packet(Family::Ms4, &Profile::default()).unwrap();
        assert_eq!(packet, encode_buttons(&ButtonMap::factory(Family::Ms4)));
    }

    #[test]
    fn a_remapped_side_button_changes_only_its_slot() {
        let mut state = ButtonsState::from_profile(&Profile::default()).unwrap();
        state.functions[3] = ButtonFunction::VolumeUp;
        let mut profile = Profile::default();
        state.write_to(&mut profile);

        let map = profile.button_map(Family::Ms4).unwrap();
        let factory = ButtonMap::factory(Family::Ms4);
        assert_eq!(map.0[6], ButtonFunction::VolumeUp);
        for slot in (0..18).filter(|&s| s != 6) {
            assert_eq!(map.0[slot], factory.0[slot], "slot {slot}");
        }
    }

    #[test]
    fn the_hidden_slots_are_never_written_to_the_profile() {
        let mut state = ButtonsState::from_profile(&Profile::default()).unwrap();
        state.functions[0] = ButtonFunction::Right;
        state.functions[4] = ButtonFunction::Left;
        let mut profile = Profile::default();
        state.write_to(&mut profile);
        let keys: Vec<&str> = profile.buttons.keys().map(String::as_str).collect();
        assert_eq!(keys, ["1", "2", "3", "7", "8"]);
    }

    #[test]
    fn a_map_without_a_left_click_is_refused() {
        let mut state = ButtonsState::from_profile(&Profile::default()).unwrap();
        state.functions[0] = ButtonFunction::Disabled;
        assert!(!state.has_left());
        let mut profile = Profile::default();
        state.write_to(&mut profile);
        assert!(buttons_packet(Family::Ms4, &profile).is_err());
    }

    #[test]
    fn the_left_click_may_live_on_another_button() {
        let mut state = ButtonsState::from_profile(&Profile::default()).unwrap();
        state.functions[0] = ButtonFunction::Right;
        state.functions[4] = ButtonFunction::Left;
        assert!(state.has_left());
        let mut profile = Profile::default();
        state.write_to(&mut profile);
        assert!(buttons_packet(Family::Ms4, &profile).is_ok());
    }

    #[test]
    fn every_choice_has_a_name_in_every_language() {
        for f in CHOICES {
            for lang in Lang::ALL {
                let label = function_label(&f, lang);
                assert!(!label.trim().is_empty() && label != "?", "{f:?} {lang:?}");
            }
        }
    }

    #[test]
    fn a_function_outside_the_list_shows_its_profile_name() {
        assert_eq!(
            function_label(&ButtonFunction::Macro(2), Lang::En),
            "macro:2"
        );
    }

    #[test]
    fn every_choice_can_be_saved_in_a_profile() {
        for f in CHOICES {
            assert!(format_function(&f).is_some(), "{f:?}");
        }
    }
}
