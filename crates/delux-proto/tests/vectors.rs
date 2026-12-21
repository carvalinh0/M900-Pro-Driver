//! Test vectors taken from packets documented by the people who reverse
//! engineered the official driver (see the README). Each checksum was
//! verified by hand.

use delux_proto::*;

fn h(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

#[test]
fn reset_frame_matches_documented_bytes() {
    let frame = wrap_output_report(&encode_reset(), 64);
    assert_eq!(
        frame[..15],
        h("04 0F 00 0C 0A 01 FE 01 FE 00 00 00 00 02 27")[..]
    );
    assert_eq!(frame.len(), 64);
    assert!(frame[15..].iter().all(|&b| b == 0));
}

#[test]
fn polling_8000_frame_matches_documented_bytes() {
    let inner = encode_polling(Family::Ms21, Polling::Hz8000);
    let frame = wrap_output_report(&inner, 64);
    assert_eq!(
        frame[..14],
        h("04 0E 00 06 09 01 74 8B 00 00 00 00 01 21")[..]
    );
}

#[test]
fn polling_packed_codes() {
    assert_eq!(
        encode_polling(Family::Ms15, Polling::Hz1000),
        [6, 9, 1, 0x44, 0xBB, 0, 0, 0, 0]
    );
    assert_eq!(
        encode_polling(Family::Ms15, Polling::Hz500),
        [6, 9, 1, 0x33, 0xCC, 0, 0, 0, 0]
    );
    assert_eq!(encode_polling(Family::Ms15, Polling::Hz8000)[3], 0x74);
}

#[test]
fn polling_one_hot_for_ms4() {
    assert_eq!(
        encode_polling(Family::Ms4, Polling::Hz1000),
        [6, 9, 1, 0x04, 0xFB, 0, 0, 0, 0]
    );
    assert_eq!(encode_polling(Family::Ms4, Polling::Hz8000)[3], 0x40);
    assert_eq!(encode_polling(Family::Ms4, Polling::Hz125)[3], 0x20);
}

#[test]
fn default_light_matches_factory_packet() {
    let p = encode_light(Family::Ms15, &LightConfig::default()).unwrap();
    assert_eq!(p[..], h("05 0F 01 70 03 A8 00 00 FF 02 03 02 1F 00 00")[..]);
}

#[test]
fn light_static_sends_brightness_other_modes_do_not() {
    let mut cfg = LightConfig {
        mode: 1,
        brightness: 3,
        ..LightConfig::default()
    };
    assert_eq!(encode_light(Family::Ms15, &cfg).unwrap()[5] & 0x0F, 3);
    cfg.mode = 2;
    assert_eq!(encode_light(Family::Ms15, &cfg).unwrap()[5] & 0x0F, 8);
}

#[test]
fn sleep_is_split_across_two_bytes() {
    let cfg = LightConfig {
        sleep_minutes: 0x2B,
        ..LightConfig::default()
    };
    let p = encode_light(Family::Ms15, &cfg).unwrap();
    assert_eq!(p[4] & 0xF0, 0x20);
    assert_eq!(p[5] >> 4, 0x0B);
}

#[test]
fn buttons_match_documented_factory_packet() {
    let mut map = ButtonMap::factory(Family::Ms15);
    map.0[5] = ButtonFunction::VolumeUp; // example validated on hardware
    let p = encode_buttons(&map);
    let want = h("08 3B 01  02 00 00  03 00 00  04 00 00  0D 00 00  28 00 00  1B 00 00  05 00 00 \
                  3C 00 00  01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 \
                  09 00 00  0A 00 00  00 B5");
    assert_eq!(p[..], want[..]);
}

#[test]
fn sensor_default_packed_layout() {
    let p = encode_sensor(Family::Ms15, &SensorConfig::default()).unwrap();
    assert_eq!(p[..3], [0x04, 0x38, 0x01]);
    assert_eq!(p[3], 0x01, "LOD 1mm, ripple on");
    assert_eq!(p[4], 0x01, "angle snapping off, motion sync on");
    assert_eq!(p[5], 0b0011_1111, "six stages");
    assert_eq!(p[6], 3, "gaming mode");
    assert_eq!(p[8], 7, "400 dpi => 400/50-1");
    assert_eq!(p[9], 15, "800 dpi");
    assert_eq!(p[24], 2);
    assert_eq!(p[25..28], [0xFF, 0, 0]);
    assert_eq!(p[49], 0x03);
    let sum = u16::from_be_bytes([p[50], p[51]]);
    assert_eq!(sum, p[3..50].iter().map(|&b| u16::from(b)).sum::<u16>());
    assert_eq!(p[52..], [0, 0, 0, 0]);
}

#[test]
fn sensor_split_layout_for_ms4() {
    let cfg = SensorConfig {
        lod: Lod::Mm2,
        angle_snapping: true,
        ..SensorConfig::default()
    };
    let p = encode_sensor(Family::Ms4, &cfg).unwrap();
    assert_eq!(
        (p[3], p[4], p[6], p[7]),
        (1, 1, 1, 1),
        "LOD, ripple, angle, motion"
    );
}

#[test]
fn sensor_high_dpi_uses_high_byte() {
    let mut cfg = SensorConfig::default();
    cfg.dpi[0] = Some(26000);
    let p = encode_sensor(Family::Ms15, &cfg).unwrap();
    let raw = 26000 / 50 - 1;
    assert_eq!((p[8], p[16]), ((raw & 0xFF) as u8, (raw >> 8) as u8));
}

#[test]
fn sensor_validation() {
    let mut cfg = SensorConfig::default();
    cfg.dpi[0] = Some(425);
    assert_eq!(
        encode_sensor(Family::Ms15, &cfg),
        Err(Error::InvalidDpi(425))
    );
    cfg.dpi[0] = Some(26050);
    assert_eq!(
        encode_sensor(Family::Ms15, &cfg),
        Err(Error::InvalidDpi(26050))
    );

    let none = SensorConfig {
        dpi: [None; 8],
        ..SensorConfig::default()
    };
    assert_eq!(encode_sensor(Family::Ms15, &none), Err(Error::NoDpiStage));

    let bad = SensorConfig {
        current_stage: 8,
        ..SensorConfig::default()
    }; // stage 8 is off
    assert_eq!(
        encode_sensor(Family::Ms15, &bad),
        Err(Error::InvalidCurrentStage(8))
    );
}

#[test]
fn light_validation() {
    let ok = LightConfig::default();
    assert!(encode_light(
        Family::Ms15,
        &LightConfig {
            debounce: 0,
            ..ok.clone()
        }
    )
    .is_err());
    assert!(encode_light(
        Family::Ms15,
        &LightConfig {
            debounce: 51,
            ..ok.clone()
        }
    )
    .is_err());
    assert!(encode_light(
        Family::Ms15,
        &LightConfig {
            mode: 12,
            ..ok.clone()
        }
    )
    .is_err());
    assert!(encode_light(
        Family::Ms15,
        &LightConfig {
            sleep_minutes: 61,
            ..ok.clone()
        }
    )
    .is_err());
    assert!(encode_light(
        Family::Ms4,
        &LightConfig {
            sleep_minutes: 21,
            ..ok.clone()
        }
    )
    .is_err());
    assert!(encode_light(
        Family::Ms4,
        &LightConfig {
            sleep_minutes: 20,
            ..ok
        }
    )
    .is_ok());
}

#[test]
fn polling_from_hz() {
    assert_eq!(Polling::from_hz(8000).unwrap().hz(), 8000);
    assert_eq!(Polling::from_hz(333), Err(Error::InvalidPolling(333)));
}

#[test]
fn parses_real_battery_events() {
    // Captured on hardware by the people who documented the protocol.
    let (model, ev) = parse_event(&[0x03, 0x3D, 0x40, 0x03, 0x46]).unwrap();
    assert_eq!(model, 0x3D);
    assert_eq!(
        ev,
        Event::Battery(Battery {
            state: ChargeState::Charging,
            percent: 70
        })
    );

    let (_, ev) = parse_event(&[0x03, 0x3D, 0x40, 0x01, 0x4D]).unwrap();
    assert_eq!(
        ev,
        Event::Battery(Battery {
            state: ChargeState::Discharging,
            percent: 77
        })
    );
}

#[test]
fn parses_ack_and_dpi_events() {
    let (_, ev) = parse_event(&[0x03, 0x3D, 0x50, 0x00, 0x06]).unwrap();
    assert_eq!(
        ev,
        Event::Ack {
            ok: true,
            report: 6
        }
    );
    let (_, ev) = parse_event(&[0x03, 0x3D, 0x10, 0x04, 0x00]).unwrap();
    assert_eq!(ev, Event::DpiStage(4));
}

#[test]
fn rejects_malformed_events() {
    assert!(parse_event(&[]).is_none());
    assert!(parse_event(&[0x03, 0x3D, 0x40]).is_none());
    assert!(parse_event(&[0x04, 0x3D, 0x40, 0x01, 0x4D]).is_none());
}

#[test]
fn family_codes_roundtrip() {
    for f in [Family::Ms4, Family::Ms15, Family::Ms16, Family::Ms21] {
        assert_eq!(Family::from_code(f.code()), Some(f));
    }
    assert_eq!(
        Family::from_code(0x10),
        None,
        "another mouse that uses the same receiver"
    );
}

#[test]
fn ms4_factory_buttons_put_side_buttons_in_slots_7_and_8() {
    let m = ButtonMap::factory(Family::Ms4);
    assert_eq!(m.0[6], ButtonFunction::Forward);
    assert_eq!(m.0[7], ButtonFunction::Backward);
    assert_eq!(m.0[3], ButtonFunction::DpiCycle);
    assert!(m.0.contains(&ButtonFunction::Left));
    // Another family: forward/backward on slots 6 and 7.
    let m15 = ButtonMap::factory(Family::Ms15);
    assert_eq!(m15.0[5], ButtonFunction::Forward);
}

#[test]
fn ms4_debounce_range_is_1_to_25() {
    let ok = LightConfig {
        debounce: 25,
        ..LightConfig::default()
    };
    assert!(encode_light(Family::Ms4, &ok).is_ok());
    let bad = LightConfig {
        debounce: 26,
        ..LightConfig::default()
    };
    assert!(encode_light(Family::Ms4, &bad).is_err());
    assert!(encode_light(Family::Ms15, &bad).is_ok());
}
