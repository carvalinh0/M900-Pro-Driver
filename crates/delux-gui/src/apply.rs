//! Turns a whole profile into the packets to send, and moves settings between
//! the screen and a profile.

use delux_profile::{Power, Profile, Sensor};
use delux_proto::{encode_light, encode_polling, encode_reset, encode_sensor, Family, Polling};

use crate::buttons::{buttons_packet, ButtonsState};
use crate::dpi::DpiState;
use crate::sensor_options::SensorOptions;
use crate::worker::Section;

/// The settings the screen edits.
pub struct Screen {
    pub dpi: DpiState,
    pub options: SensorOptions,
    pub polling: Polling,
    pub power: Power,
    pub buttons: ButtonsState,
}

/// Packets for every section a profile holds, in the order the official
/// driver sends them. The button map goes only to the M900 Pro 8K layout, the
/// one confirmed on hardware.
pub fn profile_batch(family: Family, profile: &Profile) -> Result<Vec<(Section, Vec<u8>)>, String> {
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let sensor = encode_sensor(family, &profile.sensor_config().map_err(|e| err(&e))?)
        .map_err(|e| err(&e))?;
    let power =
        encode_light(family, &profile.light_config().map_err(|e| err(&e))?).map_err(|e| err(&e))?;
    let polling = encode_polling(family, profile.polling().map_err(|e| err(&e))?);
    let mut batch = vec![
        (Section::Preamble, encode_reset().to_vec()),
        (Section::Dpi, sensor.to_vec()),
        (Section::Power, power.to_vec()),
        (Section::Polling, polling.to_vec()),
    ];
    if family == Family::Ms4 {
        batch.push((Section::Buttons, buttons_packet(family, profile)?));
    }
    Ok(batch)
}

pub fn screen_from_profile(profile: &Profile) -> Result<Screen, String> {
    let sensor = profile.sensor_config().map_err(|e| e.to_string())?;
    Ok(Screen {
        dpi: DpiState::from_config(&sensor),
        options: SensorOptions::from_config(&sensor),
        polling: profile.polling().map_err(|e| e.to_string())?,
        power: profile.power.clone(),
        buttons: ButtonsState::from_profile(profile)?,
    })
}

/// `base` supplies what the screen does not edit (buttons, light, sensor mode).
pub fn profile_from_screen(base: &Profile, screen: &Screen) -> Profile {
    let mut sensor = base.sensor_config().unwrap_or_default();
    screen.dpi.apply_to(&mut sensor);
    screen.options.apply_to(&mut sensor);
    let mut profile = base.clone();
    profile.sensor = Sensor::from_config(&sensor);
    profile.polling_hz = screen.polling.hz();
    profile.power = screen.power.clone();
    screen.buttons.write_to(&mut profile);
    profile
}

#[cfg(test)]
mod tests {
    use super::*;
    use delux_proto::{encode_light, encode_polling, encode_reset, encode_sensor, Lod};

    fn busy_profile() -> Profile {
        let mut p = Profile {
            polling_hz: 500,
            power: Power {
                sleep_minutes: 3,
                key_response_ms: 8,
            },
            ..Profile::default()
        };
        p.sensor.lod_mm = 2;
        p
    }

    #[test]
    fn a_profile_is_sent_as_preamble_sensor_power_polling_buttons() {
        let batch = profile_batch(Family::Ms4, &busy_profile()).unwrap();
        let sections: Vec<Section> = batch.iter().map(|(s, _)| *s).collect();
        assert_eq!(
            sections,
            [
                Section::Preamble,
                Section::Dpi,
                Section::Power,
                Section::Polling,
                Section::Buttons
            ]
        );
    }

    #[test]
    fn each_packet_matches_its_own_encoder() {
        let p = busy_profile();
        let batch = profile_batch(Family::Ms4, &p).unwrap();
        let sensor = encode_sensor(Family::Ms4, &p.sensor_config().unwrap()).unwrap();
        let power = encode_light(Family::Ms4, &p.light_config().unwrap()).unwrap();
        let polling = encode_polling(Family::Ms4, p.polling().unwrap());
        assert_eq!(batch[0].1, encode_reset());
        assert_eq!(batch[1].1, sensor);
        assert_eq!(batch[2].1, power);
        assert_eq!(batch[3].1, polling);
        assert_eq!(batch[4].1, buttons_packet(Family::Ms4, &p).unwrap());
    }

    #[test]
    fn an_invalid_profile_sends_nothing() {
        let mut p = Profile::default();
        p.power.key_response_ms = 7;
        assert!(profile_batch(Family::Ms4, &p).is_err());
    }

    #[test]
    fn the_screen_round_trips_through_a_profile() {
        let p = busy_profile();
        let screen = screen_from_profile(&p).unwrap();
        assert_eq!(screen.options.lod, Lod::Mm2);
        assert_eq!(screen.polling.hz(), 500);
        assert_eq!(screen.power.sleep_minutes, 3);

        let back = profile_from_screen(&Profile::default(), &screen);
        assert_eq!(back.polling_hz, 500);
        assert_eq!(back.power, p.power);
        assert_eq!(back.sensor, p.sensor);
    }

    #[test]
    fn going_to_a_profile_with_fewer_stages_and_back_keeps_every_dpi() {
        let dir = std::env::temp_dir().join(format!("delux-roundtrip-{}", std::process::id()));
        let store = crate::profile_store::ProfileStore::new(dir.clone());
        let mut three = Profile::default();
        three.sensor.dpi = vec![400, 800, 2000, 0, 0, 0, 0, 0];
        let mut two = Profile::default();
        two.sensor.dpi = vec![1600, 3200, 0, 0, 0, 0, 0, 0];

        let mut screen = screen_from_profile(&three).unwrap();
        store
            .save("three", &profile_from_screen(&Profile::default(), &screen))
            .unwrap();
        screen = screen_from_profile(&two).unwrap();
        store
            .save("two", &profile_from_screen(&Profile::default(), &screen))
            .unwrap();

        let back = screen_from_profile(&store.load("three").unwrap()).unwrap();
        assert_eq!(back.dpi.dpi[..3], [400, 800, 2000]);
        assert!(back.dpi.enabled[..3].iter().all(|&e| e));
        let other = screen_from_profile(&store.load("two").unwrap()).unwrap();
        assert_eq!(other.dpi.dpi[..2], [1600, 3200]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn button_choices_travel_through_the_profile() {
        let mut p = Profile::default();
        p.buttons.insert("7".into(), "volume_up".into());
        let screen = screen_from_profile(&p).unwrap();
        assert_eq!(
            screen.buttons.functions[3],
            delux_proto::ButtonFunction::VolumeUp
        );
        let back = profile_from_screen(&Profile::default(), &screen);
        assert_eq!(back.buttons.get("7").map(String::as_str), Some("volume_up"));
    }

    #[test]
    fn layouts_other_than_the_pro_8k_never_receive_a_button_map() {
        let batch = profile_batch(Family::Ms15, &Profile::default()).unwrap();
        assert!(batch.iter().all(|(s, _)| *s != Section::Buttons));
    }

    #[test]
    fn an_invalid_button_map_sends_nothing() {
        let mut p = Profile::default();
        p.buttons.insert("1".into(), "disabled".into());
        assert!(profile_batch(Family::Ms4, &p).is_err());
    }

    #[test]
    fn saving_the_screen_keeps_the_parts_the_screen_does_not_edit() {
        let mut base = Profile::default();
        base.buttons.insert("4".into(), "dpi_up".into());
        let screen = screen_from_profile(&Profile::default()).unwrap();
        let saved = profile_from_screen(&base, &screen);
        assert_eq!(
            saved.buttons.get("4").map(String::as_str),
            Some("dpi_up"),
            "a slot the screen does not show is left as it was"
        );
        assert_eq!(saved.light, base.light);
    }
}
