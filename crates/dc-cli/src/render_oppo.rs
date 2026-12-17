//! What `dcx` prints for OPPO-family readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.

use dc_api::oppo::{AncLevel, NoiseMode, OppoEqPreset, OppoReadings, OppoSetting, Side};
use dc_core::{Freshness, Reading, WriteState};

use crate::render::{reading, switch, write_state};

/// The OPPO lines of a status block, as (label, text).
pub(crate) fn lines(o: &OppoReadings) -> Vec<(String, String)> {
    let setting = |label: &str, text: String| (label.to_owned(), text);
    let switch_line =
        |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    let mut lines = vec![
        setting(
            "Noise control",
            reading(&o.noise_control, |w| write_state(w, |v| noise_mode(*v))),
        ),
        setting(
            "EQ preset",
            reading(&o.eq_preset, |w| write_state(w, |v| eq_preset(*v))),
        ),
        setting(
            "Bass level",
            reading(&o.bass_level, |w| write_state(w, ToString::to_string)),
        ),
        setting("In-ear detection", switch_line(&o.in_ear_detection)),
        setting("Game mode", switch_line(&o.game_mode)),
        setting("Dual connection", switch_line(&o.dual_connection)),
        setting("Wind noise reduction", switch_line(&o.wind_noise)),
        setting("Vocal enhancement", switch_line(&o.vocal_enhancement)),
        setting("Spatial audio", switch_line(&o.spatial_audio)),
        setting("High-res audio", switch_line(&o.high_res)),
        setting("Dynamic bass", switch_line(&o.dynamic_bass)),
        setting("Auto answer", switch_line(&o.auto_answer)),
    ];
    for (side, gesture, r) in o.gestures.all() {
        let side = match side {
            Side::Left => "Left",
            Side::Right => "Right",
        };
        let label = format!("{side} {}", gesture.name());
        lines.push((label, reading(r, |w| write_state(w, |v| v.name()))));
    }
    lines
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    o: &OppoReadings,
    setting: OppoSetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        OppoSetting::NoiseControl(_) => confirmed(&o.noise_control, |v| noise_mode(*v)),
        OppoSetting::EqPreset(_) => confirmed(&o.eq_preset, |v| eq_preset(*v)),
        OppoSetting::BassLevel(_) => confirmed(&o.bass_level, ToString::to_string),
        OppoSetting::Switch(feature, _) => confirmed(o.switch(feature), |v| switch(*v)),
        OppoSetting::Gesture(side, gesture, _) => {
            confirmed(o.gestures.get(side, gesture), |v| v.name())
        }
    }
}

fn noise_mode(m: NoiseMode) -> String {
    match m {
        NoiseMode::Off => "off".to_owned(),
        NoiseMode::Transparency => "transparency".to_owned(),
        NoiseMode::Adaptive => "adaptive".to_owned(),
        NoiseMode::NoiseCancelling { level: None } => "noise cancelling".to_owned(),
        NoiseMode::NoiseCancelling { level: Some(l) } => {
            let level = match l {
                AncLevel::Auto => "auto",
                AncLevel::Low => "low",
                AncLevel::Mid => "mid",
                AncLevel::High => "high",
            };
            format!("noise cancelling, {level}")
        }
    }
}

fn eq_preset(p: OppoEqPreset) -> String {
    match p {
        OppoEqPreset::Balanced => "balanced".to_owned(),
        OppoEqPreset::DeepBass => "deep bass".to_owned(),
        OppoEqPreset::Vocal => "vocal".to_owned(),
        OppoEqPreset::ClearBass => "clear bass".to_owned(),
        OppoEqPreset::Bass => "bass".to_owned(),
        OppoEqPreset::Unknown(id) => format!("preset {id} (not in this model's list)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsupported<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not in the model table".to_owned(),
        }
    }

    fn all_not_connected() -> OppoReadings {
        fn e<T>() -> Reading<T> {
            Reading::Error(dc_core::ReadError::NotConnected)
        }
        OppoReadings {
            noise_control: e(),
            eq_preset: e(),
            bass_level: e(),
            in_ear_detection: e(),
            game_mode: e(),
            dual_connection: e(),
            wind_noise: e(),
            vocal_enhancement: e(),
            spatial_audio: e(),
            high_res: e(),
            dynamic_bass: e(),
            auto_answer: e(),
            gestures: dc_api::oppo::OppoGestures::each(|_, _| e()),
            product_id: None,
        }
    }

    #[test]
    fn oppo_status_lines() {
        let mut o = all_not_connected();
        o.noise_control = Reading::Value {
            value: WriteState::Confirmed(NoiseMode::Adaptive),
            freshness: Freshness::Snapshot {
                read_at: dc_core::Timestamp::from_millis(1),
            },
        };
        let lines = lines(&o);
        let labels: Vec<&str> = lines.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Noise control",
                "EQ preset",
                "Bass level",
                "In-ear detection",
                "Game mode",
                "Dual connection",
                "Wind noise reduction",
                "Vocal enhancement",
                "Spatial audio",
                "High-res audio",
                "Dynamic bass",
                "Auto answer",
                "Left single tap",
                "Left double tap",
                "Left triple tap",
                "Left long press",
                "Right single tap",
                "Right double tap",
                "Right triple tap",
                "Right long press",
            ]
        );
        assert!(lines[0].1.starts_with("adaptive"), "{:?}", lines[0]);
        // an unread value is a dash and a reason, never a default
        assert!(lines[1].1.starts_with("—  "), "{:?}", lines[1]);
    }

    // derived-private: PN-OPPO-249 (`11` is game mode; `04` has no known name outside the OnePlus
    // Buds and Buds Z).
    #[test]
    fn gesture_lines_show_what_the_earbuds_reported() {
        use dc_api::oppo::{Gesture, GestureAction, Side};
        let mut o = all_not_connected();
        let read = |action| Reading::Value {
            value: WriteState::Confirmed(action),
            freshness: Freshness::Snapshot {
                read_at: dc_core::Timestamp::from_millis(1),
            },
        };
        o.gestures.left.double_tap = read(GestureAction::GameMode);
        o.gestures.right.long_press = read(GestureAction::Unknown(0x04));
        o.gestures.right.single_tap = unsupported();
        let lines = lines(&o);
        let line = |label: &str| lines.iter().find(|(l, _)| l == label).unwrap().1.clone();
        assert!(
            line("Left double tap").starts_with("game mode"),
            "{lines:?}"
        );
        assert!(
            line("Right long press").starts_with("function 0x04"),
            "{lines:?}"
        );
        assert_eq!(line("Right single tap"), "—  not in the model table");
        assert!(line("Left single tap").starts_with("—  "), "{lines:?}");
        let got = confirmed_value(
            &o,
            dc_api::oppo::OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::None),
        );
        assert!(matches!(got, Ok((ref v, _)) if v == "game mode"), "{got:?}");
    }

    #[test]
    fn not_confirmed_names_oppo_setting() {
        let o = all_not_connected();
        let got = confirmed_value(&o, OppoSetting::BassLevel(2));
        assert!(got.is_err(), "{got:?}");
    }

    #[test]
    fn a_recognised_oppo_family_model_shows_its_brand() {
        use dc_core::{Brand, DeviceId};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("Buds Air 7"),
            None,
        );
        s.brand = Some(Brand::Realme);
        s.oppo = Some(all_not_connected());
        assert_eq!(crate::render::device(&s), "Studio Cans (Realme Buds Air 7)");
        assert!(crate::render::busy(&s).starts_with("Another app is using the earbuds"));
    }

    // derived-private: PN-OPPO-48 (the brand is written `OPPO`) and PN-OPPO-71 (`OPPO Enco X`).
    #[test]
    fn an_oppo_brand_model_shows_its_brand() {
        use dc_core::{Brand, DeviceId};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("Enco X"),
            None,
        );
        s.brand = Some(Brand::Oppo);
        s.oppo = Some(all_not_connected());
        assert_eq!(crate::render::device(&s), "Studio Cans (OPPO Enco X)");
    }

    // derived-private: PN-OPPO-155 (the brand word is written `DIZO`, as in `DIZO GoPods`).
    #[test]
    fn a_dizo_brand_model_shows_its_brand() {
        use dc_core::{Brand, DeviceId};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("GoPods"),
            None,
        );
        s.brand = Some(Brand::Dizo);
        s.oppo = Some(all_not_connected());
        assert_eq!(crate::render::device(&s), "Studio Cans (DIZO GoPods)");
    }

    // The earbuds name their model a moment after they connect. Until then nothing says it is not recognised.
    #[test]
    fn a_model_still_being_read_is_not_called_unrecognised() {
        use dc_core::{DeviceId, LinkState, ReadError, Timestamp};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some(dc_api::oppo::FAMILY_LABEL),
            None,
        );
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(1),
        };
        let mut o = all_not_connected();
        for (reading, text) in [
            (Reading::Error(ReadError::NotReadYet), ReadError::NotReadYet),
            (Reading::Error(ReadError::NoReply), ReadError::NoReply),
            (unsupported(), ReadError::ModelNotRecognised),
        ] {
            o.noise_control = reading;
            s.oppo = Some(o.clone());
            let lines = crate::render::status_lines(&s);
            assert_eq!(lines[0], ("Battery".to_owned(), format!("—  {text}")));
        }
    }

    // An OPPO-family device whose model is not known (not in the table, or the product id was
    // never answered) has no battery parts to wait for: `status` must settle on it.
    #[test]
    fn a_connected_oppo_device_with_no_model_settles() {
        use dc_core::{DeviceId, LinkState, Timestamp};
        let mut s = dc_api::DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some(dc_api::oppo::FAMILY_LABEL),
            None,
        );
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(1),
        };
        // as the session leaves them: the Sony readings unsupported, the firmware answered
        s.listening = unsupported();
        s.equalizer = unsupported();
        s.firmware = Reading::Error(dc_core::ReadError::NoReply);
        s.oppo = Some(OppoReadings {
            noise_control: unsupported(),
            eq_preset: unsupported(),
            bass_level: unsupported(),
            in_ear_detection: unsupported(),
            game_mode: unsupported(),
            dual_connection: unsupported(),
            wind_noise: unsupported(),
            vocal_enhancement: unsupported(),
            spatial_audio: unsupported(),
            high_res: unsupported(),
            dynamic_bass: unsupported(),
            auto_answer: unsupported(),
            gestures: dc_api::oppo::OppoGestures::each(|_, _| unsupported()),
            product_id: None,
        });
        assert!(crate::select::settled(&s));
        let lines = crate::render::status_lines(&s);
        assert_eq!(
            lines.first(),
            Some(&(
                "Battery".to_owned(),
                "—  this device's model is not recognised".to_owned()
            ))
        );
    }

    #[test]
    fn noise_words() {
        assert_eq!(
            noise_mode(NoiseMode::NoiseCancelling {
                level: Some(AncLevel::Mid)
            }),
            "noise cancelling, mid"
        );
        assert_eq!(
            eq_preset(OppoEqPreset::Unknown(9)),
            "preset 9 (not in this model's list)"
        );
    }
}
