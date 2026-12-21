//! Mouse profile in TOML.
//!
//! The mouse cannot be read back, so the profile is the source of truth: the
//! program reads the file and sends everything to the mouse.

use std::collections::BTreeMap;

use delux_proto::{
    ButtonFunction, ButtonMap, Family, LightConfig, Lod, Polling, Rgb, SensorConfig, SensorMode,
    BUTTON_SLOTS, DPI_STAGES,
};
use serde::{Deserialize, Serialize};

/// Error while reading or converting a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileError(pub String);

impl core::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProfileError {}

fn err<T>(msg: impl Into<String>) -> Result<T, ProfileError> {
    Err(ProfileError(msg.into()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub polling_hz: u16,
    pub sensor: Sensor,
    pub power: Power,
    /// Ignored on the M900 Pro, which has no lighting: the official driver
    /// hides these controls. Kept for models that do have it.
    pub light: Light,
    /// Slot ("1" to "18") to function. Missing slots keep the factory default.
    pub buttons: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sensor {
    /// DPI per stage, up to 8. `0` disables the stage.
    pub dpi: Vec<u16>,
    /// Color of each stage, `"#rrggbb"`.
    pub colors: Vec<String>,
    /// Current stage, 1..=8.
    pub current_stage: u8,
    /// Lift-off distance in mm: 1 or 2.
    pub lod_mm: u8,
    pub ripple_control: bool,
    pub angle_snapping: bool,
    pub motion_sync: bool,
    /// Only on families that have the field: `high_performance`, `low_power`,
    /// `office` or `gaming`.
    pub sensor_mode: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Power {
    /// Idle time before the mouse sleeps, in minutes (1 to 20 on the M900 Pro 8K).
    pub sleep_minutes: u8,
    /// Key response time (debounce) in ms: 2 to 50, in steps of 2 on the M900 Pro 8K.
    /// The mouse receives half of this value.
    pub key_response_ms: u8,
}

impl Default for Power {
    fn default() -> Self {
        let l = LightConfig::default();
        Power {
            sleep_minutes: l.sleep_minutes,
            key_response_ms: l.debounce * 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Light {
    /// 0..=11 (0 off, 1 static, 2 breathing...).
    pub mode: u8,
    pub brightness: u8,
    pub breath_speed: u8,
    pub color: String,
    /// Turn the light off after N minutes.
    pub off_minutes: u8,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            name: "default".into(),
            polling_hz: 1000,
            sensor: Sensor::default(),
            power: Power::default(),
            light: Light::default(),
            buttons: BTreeMap::new(),
        }
    }
}

impl Default for Sensor {
    fn default() -> Self {
        let f = SensorConfig::default();
        Sensor {
            dpi: f.dpi.iter().map(|d| d.unwrap_or(0)).collect(),
            colors: f.colors.iter().map(|c| format_color(*c)).collect(),
            current_stage: f.current_stage,
            lod_mm: 1,
            ripple_control: false, // default of the official driver on the M900 Pro 8K
            angle_snapping: f.angle_snapping,
            motion_sync: f.motion_sync,
            sensor_mode: "gaming".into(),
        }
    }
}

impl Sensor {
    /// Inverse of [`Profile::sensor_config`]: stores the applied configuration
    /// so the interface can remember it next time.
    pub fn from_config(c: &SensorConfig) -> Self {
        Sensor {
            dpi: c.dpi.iter().map(|d| d.unwrap_or(0)).collect(),
            colors: c.colors.iter().map(|c| format_color(*c)).collect(),
            current_stage: c.current_stage,
            lod_mm: if c.lod == Lod::Mm2 { 2 } else { 1 },
            ripple_control: c.ripple_control,
            angle_snapping: c.angle_snapping,
            motion_sync: c.motion_sync,
            sensor_mode: match c.sensor_mode {
                SensorMode::HighPerformance => "high_performance",
                SensorMode::LowPower => "low_power",
                SensorMode::Office => "office",
                SensorMode::Gaming => "gaming",
            }
            .into(),
        }
    }
}

impl Default for Light {
    fn default() -> Self {
        let l = LightConfig::default();
        Light {
            mode: l.mode,
            brightness: l.brightness,
            breath_speed: l.breath_speed,
            color: format_color(l.color),
            off_minutes: l.light_off_minutes,
        }
    }
}

impl Profile {
    pub fn from_toml(text: &str) -> Result<Self, ProfileError> {
        toml::from_str(text).map_err(|e| ProfileError(e.to_string()))
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("a profile always serializes")
    }

    pub fn polling(&self) -> Result<Polling, ProfileError> {
        Polling::from_hz(self.polling_hz).map_err(|e| ProfileError(e.to_string()))
    }

    pub fn sensor_config(&self) -> Result<SensorConfig, ProfileError> {
        let s = &self.sensor;
        if s.dpi.len() > DPI_STAGES {
            return err(format!(
                "sensor.dpi has {} stages (maximum {DPI_STAGES})",
                s.dpi.len()
            ));
        }
        if s.colors.len() > DPI_STAGES {
            return err(format!(
                "sensor.colors has {} colors (maximum {DPI_STAGES})",
                s.colors.len()
            ));
        }
        let mut cfg = SensorConfig {
            dpi: [None; DPI_STAGES],
            ..SensorConfig::default()
        };
        for (slot, &v) in cfg.dpi.iter_mut().zip(&s.dpi) {
            *slot = (v != 0).then_some(v);
        }
        for (slot, c) in cfg.colors.iter_mut().zip(&s.colors) {
            *slot = parse_color(c)?;
        }
        cfg.current_stage = s.current_stage;
        cfg.lod = match s.lod_mm {
            1 => Lod::Mm1,
            2 => Lod::Mm2,
            n => return err(format!("sensor.lod_mm = {n}: use 1 or 2")),
        };
        cfg.ripple_control = s.ripple_control;
        cfg.angle_snapping = s.angle_snapping;
        cfg.motion_sync = s.motion_sync;
        cfg.sensor_mode = match s.sensor_mode.as_str() {
            "high_performance" => SensorMode::HighPerformance,
            "low_power" => SensorMode::LowPower,
            "office" => SensorMode::Office,
            "gaming" => SensorMode::Gaming,
            other => return err(format!("sensor.sensor_mode = \"{other}\" is unknown")),
        };
        Ok(cfg)
    }

    pub fn light_config(&self) -> Result<LightConfig, ProfileError> {
        let l = &self.light;
        Ok(LightConfig {
            mode: l.mode,
            brightness: l.brightness,
            breath_speed: l.breath_speed,
            sleep_minutes: self.power.sleep_minutes,
            color: parse_color(&l.color)?,
            light_off_minutes: l.off_minutes,
            debounce: key_response_to_raw(self.power.key_response_ms)?,
        })
    }

    pub fn button_map(&self, family: Family) -> Result<ButtonMap, ProfileError> {
        let mut map = ButtonMap::factory(family);
        for (key, name) in &self.buttons {
            let slot: usize = match key.trim().parse() {
                Ok(n) if (1..=BUTTON_SLOTS).contains(&n) => n,
                _ => {
                    return err(format!(
                        "button \"{key}\": slots go from 1 to {BUTTON_SLOTS}"
                    ))
                }
            };
            map.0[slot - 1] = parse_function(name)?;
        }
        // The official driver also refuses a map without a left click: without
        // one there would be no way to use the mouse to undo the mistake.
        if !map.0.contains(&ButtonFunction::Left) {
            return err("the button map must keep at least one left button (\"left\")");
        }
        Ok(map)
    }
}

/// Converts ms (2..=50, even) to the value sent to the mouse (1..=25).
fn key_response_to_raw(ms: u8) -> Result<u8, ProfileError> {
    if ms % 2 != 0 || !(2..=50).contains(&ms) {
        return err(format!(
            "power.key_response_ms = {ms}: use even values from 2 to 50"
        ));
    }
    Ok(ms / 2)
}

/// `"#rrggbb"` (the `#` is optional).
pub fn parse_color(s: &str) -> Result<Rgb, ProfileError> {
    let h = s.strip_prefix('#').unwrap_or(s);
    if h.len() != 6 || !h.is_ascii() {
        return err(format!("invalid color \"{s}\": use #rrggbb"));
    }
    let byte = |i: usize| {
        u8::from_str_radix(&h[i..i + 2], 16)
            .map_err(|_| ProfileError(format!("invalid color \"{s}\": use #rrggbb")))
    };
    Ok(Rgb::new(byte(0)?, byte(2)?, byte(4)?))
}

pub fn format_color(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Accepted names: `left`, `right`, `middle`, `backward`, `forward`,
/// `double_click`, `fire`, `scroll_up`, `scroll_down`, `tilt_left`,
/// `tilt_right`, `dpi_cycle`, `dpi_up`, `dpi_down`, `disabled`, `media_player`,
/// `prev_track`, `next_track`, `play_pause`, `stop`, `mute`, `volume_up`,
/// `volume_down`, `macro:N` and `raw:XX XX XX`.
pub fn parse_function(name: &str) -> Result<ButtonFunction, ProfileError> {
    use ButtonFunction::*;
    let name = name.trim();
    if let Some(n) = name.strip_prefix("macro:") {
        return match n.trim().parse::<u8>() {
            Ok(i) if i >= 1 => Ok(Macro(i)),
            _ => err(format!("\"{name}\": the macro index starts at 1")),
        };
    }
    if let Some(hex) = name.strip_prefix("raw:") {
        let bytes: Vec<u8> = hex
            .split_whitespace()
            .map(|b| u8::from_str_radix(b, 16))
            .collect::<Result<_, _>>()
            .map_err(|_| ProfileError(format!("\"{name}\": bytes must be hexadecimal")))?;
        return match <[u8; 3]>::try_from(bytes) {
            Ok(b) => Ok(Raw(b)),
            Err(_) => err(format!("\"{name}\": exactly 3 bytes are required")),
        };
    }
    Ok(match name {
        "disabled" => Disabled,
        "left" => Left,
        "right" => Right,
        "middle" => Middle,
        "backward" => Backward,
        "forward" => Forward,
        "double_click" => DoubleClick,
        "fire" => FireButton,
        "scroll_up" => ScrollUp,
        "scroll_down" => ScrollDown,
        "tilt_left" => TiltLeft,
        "tilt_right" => TiltRight,
        "dpi_cycle" => DpiCycle,
        "dpi_up" => DpiUp,
        "dpi_down" => DpiDown,
        "media_player" => MediaPlayer,
        "prev_track" => PrevTrack,
        "next_track" => NextTrack,
        "play_pause" => PlayPause,
        "stop" => Stop,
        "mute" => Mute,
        "volume_up" => VolumeUp,
        "volume_down" => VolumeDown,
        other => return err(format!("unknown button function \"{other}\"")),
    })
}

/// The name [`parse_function`] reads back, or `None` for a keyboard shortcut,
/// which has no profile syntax yet.
pub fn format_function(function: &ButtonFunction) -> Option<String> {
    use ButtonFunction::*;
    let name = match function {
        Disabled => "disabled",
        Left => "left",
        Right => "right",
        Middle => "middle",
        Backward => "backward",
        Forward => "forward",
        DoubleClick => "double_click",
        FireButton => "fire",
        ScrollUp => "scroll_up",
        ScrollDown => "scroll_down",
        TiltLeft => "tilt_left",
        TiltRight => "tilt_right",
        DpiCycle => "dpi_cycle",
        DpiUp => "dpi_up",
        DpiDown => "dpi_down",
        MediaPlayer => "media_player",
        PrevTrack => "prev_track",
        NextTrack => "next_track",
        PlayPause => "play_pause",
        Stop => "stop",
        Mute => "mute",
        VolumeUp => "volume_up",
        VolumeDown => "volume_down",
        Macro(n) => return Some(format!("macro:{n}")),
        Raw([a, b, c]) => return Some(format!("raw:{a:02X} {b:02X} {c:02X}")),
        Keyboard { .. } => return None,
    };
    Some(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use delux_proto::{encode_buttons, encode_light, encode_sensor, Family};

    #[test]
    fn every_function_name_parses_back_to_the_same_function() {
        use ButtonFunction::*;
        let all = [
            Disabled,
            Left,
            Right,
            Middle,
            Backward,
            Forward,
            DoubleClick,
            FireButton,
            ScrollUp,
            ScrollDown,
            TiltLeft,
            TiltRight,
            DpiCycle,
            DpiUp,
            DpiDown,
            MediaPlayer,
            PrevTrack,
            NextTrack,
            PlayPause,
            Stop,
            Mute,
            VolumeUp,
            VolumeDown,
            Macro(3),
            Raw([0x28, 0, 0]),
        ];
        for f in all {
            let name = format_function(&f).expect("named");
            assert_eq!(parse_function(&name).unwrap(), f, "{name}");
        }
    }

    #[test]
    fn a_keyboard_shortcut_has_no_profile_name_yet() {
        let shortcut = ButtonFunction::Keyboard {
            modifier: 0x01,
            usage: 0x04,
        };
        assert_eq!(format_function(&shortcut), None);
    }

    #[test]
    fn default_profile_matches_proto_defaults() {
        let p = Profile::default();
        let want = SensorConfig {
            ripple_control: false,
            ..SensorConfig::default()
        };
        assert_eq!(p.sensor_config().unwrap(), want);
        assert_eq!(p.light_config().unwrap(), LightConfig::default());
        assert_eq!(p.light_config().unwrap().debounce, 3, "6 ms");
        assert_eq!(
            p.button_map(Family::Ms15).unwrap(),
            ButtonMap::factory(Family::Ms15)
        );
        assert_eq!(p.polling().unwrap(), Polling::Hz1000);
    }

    #[test]
    fn sensor_config_roundtrips_through_profile() {
        let cfg = SensorConfig {
            lod: Lod::Mm2,
            angle_snapping: true,
            sensor_mode: SensorMode::LowPower,
            current_stage: 3,
            ..SensorConfig::default()
        };
        let p = Profile {
            sensor: Sensor::from_config(&cfg),
            ..Profile::default()
        };
        let again = Profile::from_toml(&p.to_toml()).unwrap();
        assert_eq!(again.sensor_config().unwrap(), cfg);
    }

    #[test]
    fn toml_roundtrip() {
        let mut p = Profile::default();
        p.buttons.insert("6".into(), "volume_up".into());
        let back = Profile::from_toml(&p.to_toml()).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let p = Profile::from_toml("polling_hz = 500\n[sensor]\ncurrent_stage = 1\n").unwrap();
        assert_eq!(p.polling_hz, 500);
        assert_eq!(p.sensor.current_stage, 1);
        assert_eq!(p.sensor.dpi, Sensor::default().dpi);
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(Profile::from_toml("pooling_hz = 500").is_err());
    }

    #[test]
    fn zero_dpi_disables_stage() {
        let p = Profile::from_toml("[sensor]\ndpi = [800, 0, 1600]\ncurrent_stage = 3\n").unwrap();
        let cfg = p.sensor_config().unwrap();
        assert_eq!(cfg.dpi[..4], [Some(800), None, Some(1600), None]);
        assert!(encode_sensor(Family::Ms4, &cfg).is_ok());
    }

    #[test]
    fn colors_parse() {
        assert_eq!(parse_color("#ff8000").unwrap(), Rgb::new(255, 128, 0));
        assert_eq!(parse_color("00ff00").unwrap(), Rgb::new(0, 255, 0));
        assert!(parse_color("#fff").is_err());
        assert!(parse_color("#gg0000").is_err());
        assert!(parse_color("#ééé").is_err());
    }

    #[test]
    fn button_overrides_reach_the_packet() {
        let p = Profile::from_toml("[buttons]\n6 = \"volume_up\"\n").unwrap();
        let pkt = encode_buttons(&p.button_map(Family::Ms4).unwrap());
        assert_eq!(pkt[3 + 5 * 3..6 + 5 * 3], [0x1B, 0, 0]);
    }

    #[test]
    fn invalid_values_are_reported() {
        assert!(Profile::from_toml("[buttons]\n19 = \"left\"")
            .unwrap()
            .button_map(Family::Ms4)
            .is_err());
        assert!(Profile::from_toml("[buttons]\n1 = \"nope\"")
            .unwrap()
            .button_map(Family::Ms4)
            .is_err());
        assert!(Profile::from_toml("[sensor]\nlod_mm = 3")
            .unwrap()
            .sensor_config()
            .is_err());
        assert!(Profile::from_toml("polling_hz = 333")
            .unwrap()
            .polling()
            .is_err());
        let p = Profile::from_toml("[sensor]\ndpi = [1,2,3,4,5,6,7,8,9]").unwrap();
        assert!(p.sensor_config().is_err());
    }

    #[test]
    fn map_without_left_click_is_refused() {
        let p = Profile::from_toml("[buttons]\n1 = \"disabled\"\n").unwrap();
        assert!(p.button_map(Family::Ms4).is_err());
        let ok = Profile::from_toml("[buttons]\n1 = \"disabled\"\n9 = \"left\"\n").unwrap();
        assert!(ok.button_map(Family::Ms4).is_ok());
    }

    #[test]
    fn key_response_is_in_ms_and_even() {
        let at = |ms: u8| {
            Profile::from_toml(&format!("[power]\nkey_response_ms = {ms}\n"))
                .unwrap()
                .light_config()
        };
        assert_eq!(at(2).unwrap().debounce, 1);
        assert_eq!(at(50).unwrap().debounce, 25);
        assert!(at(0).is_err());
        assert!(at(7).is_err());
        assert!(at(52).is_err());
    }

    #[test]
    fn macro_and_raw_functions() {
        assert_eq!(parse_function("macro:2").unwrap(), ButtonFunction::Macro(2));
        assert!(parse_function("macro:0").is_err());
        assert_eq!(
            parse_function("raw:28 00 00").unwrap(),
            ButtonFunction::Raw([0x28, 0, 0])
        );
        assert!(parse_function("raw:28 00").is_err());
    }

    #[test]
    fn light_from_profile_encodes() {
        let p = Profile::from_toml("[light]\nmode = 1\ncolor = \"#ff0000\"\n").unwrap();
        let pkt = encode_light(Family::Ms4, &p.light_config().unwrap()).unwrap();
        assert_eq!(pkt[3], 0x10);
        assert_eq!(pkt[6..9], [0xFF, 0, 0]);
    }
}
