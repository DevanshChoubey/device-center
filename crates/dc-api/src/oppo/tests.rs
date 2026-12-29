//! Tests for the OPPO part of a snapshot. The model facts come from the model table
//! (`dc_protocol::oppo::models`), whose rows are derived upstream.

use dc_core::{DeviceClass, DeviceId, Freshness, LinkState, Timestamp};

use super::*;

fn snapshot(brand: Option<dc_core::Brand>, model: &'static str) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([1; 16]),
        None,
        Some(model),
        Some(DeviceClass::Earbuds),
    );
    s.brand = brand;
    s
}

/// BudsLink's Buds Wireless 3 (`200005`, deviceConfigs/RealmeBudsWireless3.js, c7d169b): its name
/// is shared with another row, so it is found by its id.
fn budslink_wireless3() -> &'static OppoModel {
    dc_protocol::oppo::models::model_by_product_id(0x20_0005).unwrap()
}

fn reason<T>(r: &Reading<T>) -> Option<&str> {
    match r {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

// derived-upstream: deviceConfigs/RealmeBudsAir8.js (`volumeEnhancer: false`, no `dynamicBass`),
// c7d169b
#[test]
fn a_feature_the_model_lacks_is_unsupported() {
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Air 8");
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    let o = s.oppo.unwrap();
    assert_eq!(reason(&o.vocal_enhancement), Some("not on Buds Air 8"));
    assert_eq!(reason(&o.dynamic_bass), Some("not on Buds Air 8"));
    assert_eq!(reason(&o.bass_level), Some("not on Buds Air 8"));
    assert_eq!(o.noise_control, Reading::Error(ReadError::NotConnected));
    assert_eq!(o.game_mode, Reading::Error(ReadError::NotConnected));
    assert_eq!(s.link, LinkState::NotConnected { last_seen: None });
}

#[test]
fn no_model_means_every_reading_errors() {
    let mut s = snapshot(None, FAMILY_LABEL);
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    let o = s.oppo.unwrap();
    for feature in Feature::ALL {
        assert_eq!(
            o.switch(feature),
            &Reading::Error(ReadError::NotConnected),
            "{feature:?}"
        );
    }
    assert_eq!(o.noise_control, Reading::Error(ReadError::NotConnected));
    assert_eq!(o.eq_preset, Reading::Error(ReadError::NotConnected));
    assert_eq!(o.bass_level, Reading::Error(ReadError::NotConnected));
    assert_eq!(s.parts.len(), 0);
    assert_eq!(s.battery.len(), 0);
    assert_eq!(
        reason(&s.listening),
        Some("not available on OPPO, OnePlus, Realme or DIZO earbuds")
    );
}

#[test]
fn unreadable_keeps_unsupported_for_known_model() {
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Air 8");
    oppo_unreadable(&mut s, &ReadError::LinkDropped);
    let o = s.oppo.unwrap();
    assert_eq!(reason(&o.vocal_enhancement), Some("not on Buds Air 8"));
    assert_eq!(o.game_mode, Reading::Error(ReadError::LinkDropped));
}

// derived-upstream: deviceConfigs/RealmeBudsWireless3.js (`batteryLR: false`, no case), c7d169b.
// Two rows share this name, so the snapshot names BudsLink's (`200005`) by its id.
#[test]
fn wireless3_has_no_case_and_no_levels() {
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Wireless 3");
    s.oppo = Some(Box::new(OppoReadings::for_model(
        Some(budslink_wireless3()),
        &ReadError::NotReadYet,
    )));
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(s.battery.len(), 1);
}

// derived-upstream: deviceConfigs/RealmeBudsAir7.js (`batteryLR`, `batteryCase`), c7d169b
#[test]
fn a_case_model_has_left_right_and_case() {
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Air 7");
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
}

// derived-private: the Bullets Wireless Z3 entry has no `oneButton` (PN-OPPO-55, PN-OPPO-100), so
// its parts come from its battery reply. With no session there is no reply: the parts a link
// learned are not kept, and the battery is one reading with no value, never three parts.
#[test]
fn a_model_whose_parts_come_from_the_reply_has_one_battery_without_a_session() {
    let mut s = snapshot(Some(dc_core::Brand::OnePlus), "Bullets Wireless Z3");
    s.parts = &[Part::Left, Part::Right];
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(
        s.battery,
        vec![PartReading {
            part: Part::Single,
            reading: Reading::Error(ReadError::NotConnected),
        }]
    );
}

// The parts a battery list leaves: they only grow, in left, right, case order, and stay one
// battery while at most one part has been named.
#[test]
fn the_parts_carried_only_grow() {
    let none = [false; 3];
    assert_eq!(
        parts_carried(&[Part::Single], [true, false, false]),
        &[Part::Single]
    );
    assert_eq!(
        parts_carried(&[Part::Single], [false, false, true]),
        &[Part::Single]
    );
    assert_eq!(parts_carried(&[Part::Single], none), &[Part::Single]);
    assert_eq!(
        parts_carried(&[Part::Single], [true, true, false]),
        &[Part::Left, Part::Right]
    );
    assert_eq!(
        parts_carried(&[Part::Single], [true, false, true]),
        &[Part::Left, Part::Case]
    );
    assert_eq!(
        parts_carried(&[Part::Single], [false, true, true]),
        &[Part::Right, Part::Case]
    );
    assert_eq!(
        parts_carried(&[Part::Left, Part::Right], [true, false, false]),
        &[Part::Left, Part::Right]
    );
    assert_eq!(
        parts_carried(&[Part::Left, Part::Right], [false, false, true]),
        &[Part::Left, Part::Right, Part::Case]
    );
}

// derived-private: a setting the source lists for a model and this app leaves out on purpose reads
// "not supported yet", never "not on" the model: game mode with game sound (Buds Ace 3, PN-OPPO-168,
// PN-OPPO-18) or the byte-3 push (Enco Air Lite, PN-OPPO-183, PN-OPPO-102), high-res `18` with
// `hiRes` (Enco X2, PN-OPPO-187, PN-OPPO-101). The bass level was one of them until 2026-12-29. A
// setting the entry does not list keeps "not on" (the Buds Ace 3 has no `1A` and no `windMode`),
// and a row with no data keeps "no data" for the rest.
#[test]
fn a_setting_left_out_on_purpose_is_not_ported_yet() {
    let reasons = |brand, name| {
        let mut s = snapshot(Some(brand), name);
        oppo_unreadable(&mut s, &ReadError::NotConnected);
        s.oppo.unwrap()
    };
    let not_ported = Some("not supported yet");
    let ace3 = reasons(dc_core::Brand::OnePlus, "Buds Ace 3");
    assert_eq!(reason(&ace3.game_mode), not_ported);
    assert_eq!(
        ace3.bass_level,
        Reading::Error(ReadError::NotConnected),
        "read"
    );
    assert_eq!(reason(&ace3.wind_noise), Some("not on Buds Ace 3"));
    let air_lite = reasons(dc_core::Brand::Oppo, "Enco Air Lite");
    assert_eq!(reason(&air_lite.game_mode), not_ported);
    assert_eq!(
        reason(&air_lite.noise_control),
        Some("no data for this model yet")
    );
    let x2 = reasons(dc_core::Brand::Oppo, "Enco X2");
    assert_eq!(reason(&x2.high_res), not_ported);
    let w6 = reasons(dc_core::Brand::Realme, "Buds Wireless 6 ANC");
    // Auto answer was on this list until 2026-12-29: now it is read.
    assert_eq!(
        w6.auto_answer,
        Reading::Error(ReadError::NotConnected),
        "auto answer"
    );
}

#[test]
fn make_stale_visits_oppo() {
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Air 7");
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    let live = Freshness::Live {
        received_at: Timestamp::from_millis(5),
    };
    let value = |v: bool| Reading::Value {
        value: WriteState::Confirmed(v),
        freshness: live,
    };
    let o = s.oppo.as_mut().unwrap();
    o.game_mode = value(true);
    o.noise_control = Reading::Value {
        value: WriteState::Confirmed(NoiseMode::Off),
        freshness: live,
    };
    o.bass_level = Reading::Value {
        value: WriteState::Confirmed(3),
        freshness: live,
    };
    s.make_stale(Timestamp::from_millis(9));
    let o = s.oppo.unwrap();
    let stale = Freshness::Stale {
        since: Timestamp::from_millis(9),
    };
    assert_eq!(freshness_of(&o.game_mode), Some(stale));
    assert_eq!(freshness_of(&o.noise_control), Some(stale));
    assert_eq!(freshness_of(&o.bass_level), Some(stale));
}

fn freshness_of<T>(r: &Reading<T>) -> Option<Freshness> {
    match r {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

// derived-doc: the read-only rows of crates/dc-protocol/src/oppo/guard/lists.rs `OFF` (high-res
// audio on every model, every setting of the Buds Wireless 3) and `BY_LINK` (dual connection), recorded in docs/oppo-id-audit.md; the model rows are derived-private: PN-OPPO-26,
// PN-OPPO-27 and BudsLink deviceConfigs, as the model table says.
#[test]
fn a_switch_on_the_read_only_list_is_not_changed() {
    let nord = model_by_label(dc_core::Brand::OnePlus, "Nord Buds 4").unwrap();
    assert!(changes_switch(nord, Feature::InEarDetection));
    assert!(changes_switch(nord, Feature::SpatialAudio));
    assert!(
        changes_switch(nord, Feature::DynamicBass),
        "the maker's own list, since 2026-12-26"
    );
    assert!(
        !changes_switch(nord, Feature::DualConnection),
        "waits for the link"
    );
    assert!(!changes_switch(nord, Feature::GameMode), "not on the model");
    let pro = model_by_label(dc_core::Brand::OnePlus, "Nord Buds 4 Pro").unwrap();
    assert!(changes_switch(pro, Feature::DynamicBass));
    assert!(!changes_switch(pro, Feature::HighRes));
    let w3 = budslink_wireless3();
    assert!(
        !changes_switch(w3, Feature::SpatialAudio),
        "the model only reads"
    );
}

// derived-doc: as above; the Buds Wireless 3 row of `OFF` names every setting of the model.
#[test]
fn every_change_of_a_read_only_model_is_off() {
    let model = |brand, name| model_by_label(brand, name).unwrap();
    let w3 = budslink_wireless3();
    assert!(reads_only(w3));
    assert!(!changes(w3, OppoSetting::EqPreset(OppoEqPreset::Vocal)));
    assert!(!changes(w3, OppoSetting::BassLevel(1)));
    let buds4 = model(dc_core::Brand::OnePlus, "Buds 4");
    assert!(!reads_only(buds4));
    let adaptive = OppoSetting::NoiseControl(NoiseMode::Adaptive);
    assert!(changes(buds4, adaptive));
    assert!(changes(buds4, OppoSetting::BassLevel(2)));
    assert!(changes(buds4, OppoSetting::EqPreset(OppoEqPreset::Bass)));
    let deep = OppoSetting::EqPreset(OppoEqPreset::DeepBass);
    assert!(!changes(buds4, deep), "not in the model's list");
    let nord = model(dc_core::Brand::OnePlus, "Nord Buds 4");
    // Both makers' lists give a bass, in one form each (`models::bass`); the Buds T300 has none.
    let three = OppoSetting::BassTone(Tone::High, 0);
    assert!(changes(nord, OppoSetting::BassLevel(0)));
    assert!(!changes(nord, three), "one level");
    let air7 = model(dc_core::Brand::Realme, "Buds Air 7");
    assert!(changes(air7, three));
    assert!(!changes(air7, OppoSetting::BassLevel(0)), "three levels");
    let t300 = model(dc_core::Brand::Realme, "Buds T300");
    assert!(!changes(t300, OppoSetting::BassLevel(0)) && !changes(t300, three));
    assert!(!changes(nord, adaptive));
}

#[test]
fn the_model_is_named_once_the_earbuds_said_which_they_are() {
    let mut s = snapshot(Some(dc_core::Brand::OnePlus), "Nord Buds 4");
    assert_eq!(model(&s), None, "not an OPPO-family snapshot");
    s.oppo = Some(Box::new(OppoReadings::for_model(
        None,
        &ReadError::NotConnected,
    )));
    assert_eq!(model(&s).map(|m| m.name), Some("Nord Buds 4"));
    s.model = Some(FAMILY_LABEL);
    s.brand = None;
    assert_eq!(model(&s), None, "before the product id is read");
}

// The snapshot keeps the product id of the row the earbuds named, so the model is found by that id
// and never by a name another row may share. Rows: BudsLink's Air 7 (`064812`) and Buds 4
// (`065414`), derived-upstream deviceConfigs, c7d169b.
#[test]
fn the_model_comes_from_the_product_id_the_snapshot_keeps() {
    let air7 = dc_protocol::oppo::models::model_by_product_id(0x06_4812).unwrap();
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Air 7");
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    assert_eq!(s.oppo.as_ref().unwrap().product_id, Some(0x06_4812));
    assert!(model_of(&s).is_some_and(|m| std::ptr::eq(m, air7)));
    // An id whose row has another name is not taken: neither row is guessed.
    s.oppo.as_mut().unwrap().product_id = Some(0x06_5414);
    assert!(model_of(&s).is_none());
    // A snapshot from before the id was kept falls back to the name.
    s.oppo.as_mut().unwrap().product_id = None;
    assert!(model_of(&s).is_some_and(|m| std::ptr::eq(m, air7)));
}

// A snapshot that names the Buds Wireless 3 with no product id (one made before the id was kept)
// cannot say which of the two rows it is: no model, no battery parts and no recognised model, never
// BudsLink's row by guess. Every snapshot this app makes for a known model carries the id.
#[test]
fn a_shared_name_without_a_product_id_names_no_model() {
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Wireless 3");
    assert!(model_of(&s).is_none());
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    assert!(model_of(&s).is_none());
    assert_eq!(s.oppo.as_ref().unwrap().product_id, None);
    assert_eq!(s.parts, &[] as &[Part]);
    // the id a session leaves behind keeps the row through a lost link
    s.oppo = Some(Box::new(OppoReadings::for_model(
        Some(budslink_wireless3()),
        &ReadError::NotReadYet,
    )));
    oppo_unreadable(&mut s, &ReadError::LinkDropped);
    assert_eq!(s.oppo.as_ref().unwrap().product_id, Some(0x20_0005));
    assert_eq!(s.parts, &[Part::Single]);
}

// derived-private: PN-OPPO-151 (no owner confirmed the OPPO Enco Quiet, PN-OPPO-172, and the `OnePlus` Buds
// Ace 3, PN-OPPO-168). No public source opens a setting of the first. The maker's own list opens the second's
// (`guard::official`), but for high-res audio and 3D audio.
#[test]
fn an_unconfirmed_model_only_reads() {
    let model = |id| dc_protocol::oppo::models::model_by_product_id(id).unwrap();
    assert!(reads_only(model(0x05_0010)));
    let ace3 = model(0x06_6414);
    assert!(changes_switch(ace3, Feature::InEarDetection));
    assert!(!changes_switch(ace3, Feature::HighRes));
    assert!(!changes_switch(ace3, Feature::SpatialAudio));
    assert!(changes(ace3, OppoSetting::EqPreset(OppoEqPreset::Bass)));
    assert!(!changes(ace3, OppoSetting::EqPreset(OppoEqPreset::Bold)));
    let off = OppoSetting::NoiseControl(NoiseMode::Off);
    assert!(changes(ace3, off));
    assert!(!changes(model(0x06_3C10), off));
}

// What nobody is known to have tried is said, in other words than what an owner confirmed. On the Buds Pro
// two noise modes are new (docs/oppo-id-audit.md, "Opened by the maker's own list") and the others were seen; the
// Buds Clip has two new presets; the Nord Buds 4 Pro has the bass level alone.
#[test]
fn what_only_the_makers_list_opens_is_said_to_be_untried() {
    let model = |id| dc_protocol::oppo::models::model_by_product_id(id).unwrap();
    for (id, what) in [
        (
            0x06_F010,
            &[
                "noise control",
                "the EQ preset",
                "game mode",
                "dual connection",
                "the hearing profile",
            ][..],
        ),
        (
            0x06_0C14,
            &[
                "some noise control modes",
                "in-ear detection",
                "dual connection",
                "the hearing profile",
            ],
        ),
        (0x06_E410, &["some EQ presets"]),
        (
            0x06_7052,
            &[
                "noise control",
                "the dynamic bass levels",
                "dual connection",
                "spatial audio",
            ],
        ),
        (0x06_6814, &["the bass level"]),
    ] {
        assert_eq!(not_tried(model(id)), what, "{id:06X}");
    }
    // An owner changed the bass of the Buds 4, the maker's app did on a real Buds Air 7 Pro.
    assert_eq!(not_tried(model(0x06_5414)), [""; 0]);
    assert_eq!(settings_not_tried(model(0x06_5414)), None);
    assert_eq!(
        settings_not_tried(model(0x06_F010)).as_deref(),
        Some(
            "As far as we know, nobody has tried these changes on this model yet: noise control, the EQ \
             preset, game mode, dual connection and the hearing profile. They come from the maker's own list for this model. A change counts only when the earbuds \
             confirm it. When dual connection is changed, the earbuds may disconnect for a moment."
        )
    );
    // Without dual connection there is no such sentence.
    let nord4 = settings_not_tried(model(0x06_7014)).unwrap();
    assert!(!nord4.contains("disconnect"), "{nord4}");
}

// derived-private: PN-OPPO-301 (realme Buds Air 7: double 581, triple 8825, per-bud hold 8833),
// PN-OPPO-252 (its owner names gestures); PN-OPPO-257 (Buds 4: names none); PN-OPPO-168 and the
// unconfirmed list (Buds Ace 3); PN-OPPO-274 (realme Buds Air 5: triple 12 921); PN-OPPO-249 and
// docs/oppo-id-audit.md "Gestures" (voice assistant and switch device are never written).
#[test]
fn a_gesture_is_changed_only_to_what_the_model_offers() {
    let air7 = model_by_product_id(0x06_4812).unwrap();
    let left_double = |a| OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, a);
    // 581 = 512 + 64 + 4 + 1
    assert_eq!(
        offered(air7, Gesture::DoubleTap),
        [
            GestureAction::None,
            GestureAction::PlayPause,
            GestureAction::NextTrack,
            GestureAction::VoiceAssistant,
        ]
    );
    for action in [
        GestureAction::None,
        GestureAction::PlayPause,
        GestureAction::NextTrack,
    ] {
        assert!(changes(air7, left_double(action)), "{action:?}");
    }
    // Voice assistant is offered by the model and never written (BudsLink writes
    // `04`, the capture and the maker's table `03`: a disputed byte).
    assert!(!changes(air7, left_double(GestureAction::VoiceAssistant)));
    assert!(!changes(air7, left_double(GestureAction::VolumeUp)));
    assert!(!changes(air7, left_double(GestureAction::Unknown(0x04))));
    assert!(!changes_gesture(air7, Side::Left, Gesture::SingleTap));
    assert!(changes_gesture(air7, Side::Right, Gesture::LongPress));
    // The realme Buds Air 5's triple tap lists switch device (12 921 has 4096); its byte is disputed
    // (docs/oppo-id-audit.md "Disputed bytes"), so it is not offered: 12 921 = 8192 + 4096 + 512 + 64 + 32 + 16 + 8 + 1.
    let air5 = model_by_product_id(0x06_2012).unwrap();
    let left_triple = |a| OppoSetting::Gesture(Side::Left, Gesture::TripleTap, a);
    assert_eq!(
        offered(air5, Gesture::TripleTap),
        [
            GestureAction::None,
            GestureAction::PreviousTrack,
            GestureAction::NextTrack,
            GestureAction::VoiceAssistant,
            GestureAction::VolumeUp,
            GestureAction::VolumeDown,
            GestureAction::GameMode,
        ]
    );
    assert!(changes(air5, left_triple(GestureAction::GameMode)));
    // An owner changed a Buds 4's (pacceka-buddha/BudsControl 7a93986, docs/TESTING.md L39).
    let buds4 = model_by_product_id(0x06_5414).unwrap();
    assert!(changes_gesture(buds4, Side::Left, Gesture::DoubleTap));
    // Two public sources open the T200 Lite's (`guard::TWO_SOURCES`), and the maker's own list the
    // Buds Pro 2's and Buds Ace 3's. The Enco X4's owner says that gestures do not work (PN-OPPO-93).
    let t200_lite = model_by_product_id(0x06_5052).unwrap();
    assert!(changes_gesture(t200_lite, Side::Left, Gesture::DoubleTap));
    let pro2 = model_by_product_id(0x06_2014).unwrap();
    assert!(changes_gesture(pro2, Side::Left, Gesture::DoubleTap));
    let ace3 = model_by_product_id(0x06_6414).unwrap();
    assert!(changes_gesture(ace3, Side::Left, Gesture::DoubleTap));
    let x4 = model_by_product_id(0x06_EC10).unwrap();
    assert!(!changes_gesture(x4, Side::Left, Gesture::DoubleTap));
    // Gestures do not make a model writable on the app's page: the Enco Air has nothing else.
    let enco_air = model_by_product_id(0x06_1810).unwrap();
    assert!(changes_gesture(enco_air, Side::Left, Gesture::DoubleTap));
    assert!(reads_only(enco_air));
}

// derived-private: PN-OPPO-251 (`oneButton` neckbands, `bothHold` rows) and PN-OPPO-248 (the Buds
// Air Pro's table); PN-OPPO-280 (Buds T110: no single tap, hold for both buds).
#[test]
fn gestures_read_as_the_model_has_them() {
    let why = ReadError::NotConnected;
    let readings = |id| OppoReadings::for_model(model_by_product_id(id), &why).gestures;
    let not_ported = Reading::Unsupported {
        reason: NOT_PORTED.to_owned(),
    };
    let t110 = readings(0x06_2812);
    assert_eq!(
        t110.get(Side::Left, Gesture::DoubleTap),
        &Reading::Error(why.clone())
    );
    assert_eq!(t110.get(Side::Left, Gesture::LongPress), &not_ported);
    assert_eq!(
        t110.get(Side::Right, Gesture::SingleTap),
        &Reading::Unsupported {
            reason: "not on Buds T110".to_owned()
        }
    );
    for id in [0x05_1412, 0x20_0006] {
        assert!(
            readings(id).all().all(|(_, _, r)| *r == not_ported),
            "{id:06x}"
        );
    }
    // No model yet: every gesture is the reason.
    let none = OppoReadings::for_model(None, &why).gestures;
    assert!(
        none.all()
            .all(|(_, _, r)| *r == Reading::Error(why.clone()))
    );
}

// A snapshot saved before the hearing profile and the custom equalizer were read has neither key:
// it loads with both "not read yet", never a value.
#[test]
fn a_snapshot_without_the_new_readings_loads_them_as_not_read_yet() {
    let model = dc_protocol::oppo::models::model_by_product_id(0x06_5014).unwrap();
    let readings = OppoReadings::for_model(Some(model), &ReadError::NotConnected);
    let mut saved = serde_json::to_value(&readings).unwrap();
    let map = saved.as_object_mut().unwrap();
    assert!(map.remove("hearing_profile").is_some());
    assert!(map.remove("custom_eq").is_some());
    let loaded: OppoReadings = serde_json::from_value(saved).unwrap();
    assert_eq!(
        loaded.hearing_profile,
        Reading::Error(ReadError::NotReadYet)
    );
    assert_eq!(loaded.custom_eq, Reading::Error(ReadError::NotReadYet));
    assert_eq!(loaded.noise_control, readings.noise_control);
}

// The reasons are the guard's lists (docs/oppo-id-audit.md): dynamic bass of the Buds T500, which the maker's list does
// not have among its switches, and derived-private, PN-OPPO-8 (Nord Buds 3 Pro).
#[test]
fn a_change_that_is_not_made_has_its_reason() {
    let t500 = model_by_product_id(0x06_7052).unwrap();
    assert_eq!(
        change_refusal(t500, OppoSetting::Switch(Feature::DynamicBass, true)),
        Some("not confirmed on this model yet, so Device Center only shows it")
    );
    assert_eq!(
        change_refusal(t500, OppoSetting::Switch(Feature::AutoAnswer, true)),
        None,
        "not on the model"
    );
    let nord = model_by_product_id(0x06_4414).unwrap();
    assert!(change_refusal(nord, OppoSetting::Switch(Feature::GameMode, true)).is_some());
    let preset = |id| OppoSetting::EqPreset(OppoEqPreset::Unknown(id));
    // observed: ids 3 to 5 (the guard's PRESETS_BY_MODEL); 3 and 5 have names, so only 4 is chosen by
    // its number
    assert!(changes(nord, preset(4)));
    assert_eq!(change_refusal(nord, preset(4)), None);
    for id in [0, 2, 3, 5, 6] {
        assert!(!changes(nord, preset(id)), "{id}");
    }
    let t01 = model_by_product_id(0x06_4412).unwrap();
    assert!(!changes(t01, preset(1)));
    assert!(change_refusal(t01, preset(1)).is_some());
}

// One reason covers the Buds Wireless 3 of `200005`; the Buds T200 Lite changes nothing either, for
// a reason per setting. The Buds Air 3 Neo has nothing but its battery, the Enco Buds its gestures.
#[test]
fn which_models_have_something_to_show_and_to_change() {
    assert!(changes_nothing(budslink_wireless3()));
    // The realme Buds T01: its equalizer is read only and its game mode waits for the link.
    let t01 = model_by_product_id(0x06_4412).unwrap();
    assert!(reads_only(t01) && !changes_nothing(t01));
    assert!(has_settings(t01));
    assert!(has_settings(model_by_product_id(0x06_1812).unwrap()));
    assert!(!has_settings(model_by_product_id(0xC7_0A70).unwrap()));
    assert!(has_settings(model_by_product_id(0x06_2410).unwrap()));
}

// Two public sources open the gestures of the realme Buds T100 and the OPPO Enco Air and Air2, and neither says that
// somebody tried one there (`guard::TWO_SOURCES`); nobody is known to have tried what only the maker's own list opens
// (`guard::official`: the Buds Pro 2 and Ace of the confirmed models). An owner did on every other model whose gestures are changed.
#[test]
fn only_gestures_nobody_is_known_to_have_tried_are_said_to_be() {
    let mut said = Vec::new();
    for m in dc_protocol::oppo::models::all_models() {
        if let Some(text) = gestures_not_tried(m) {
            assert_eq!(
                text,
                "As far as we know, nobody has tried to change a gesture of this model yet. A change counts only when the earbuds confirm it."
            );
            assert!(
                changes_gesture(m, Side::Left, Gesture::DoubleTap),
                "{}",
                m.name
            );
            said.push(m.name);
        }
    }
    let confirmed: Vec<&str> = dc_protocol::oppo::models::all_models()
        .filter(|m| !m.is_unconfirmed() && said.contains(&m.name))
        .map(|m| m.name)
        .collect();
    assert_eq!(confirmed, ["Buds Pro 2", "Buds Ace", "Buds T100"]);
    for name in ["Enco Air", "Enco Air2", "Buds Ace 3", "Enco X3", "Buds N1"] {
        assert!(said.contains(&name), "{name}");
    }
    // An owner's record or test shows it on these.
    for name in ["Enco Free4", "Buds 4", "Buds T200 Lite", "Enco X4"] {
        assert!(!said.contains(&name), "{name}");
    }
}

// A model whose table has a preset by its number alone (the Nord Buds 3 Pro's 4): it is one of its own presets, unless the
// earbuds list that number as the person's own equalizer.
#[test]
fn a_preset_known_by_its_number_locks_the_bass_only_as_a_persons_own() {
    let freshness = dc_core::Freshness::Snapshot {
        read_at: dc_core::Timestamp::from_millis(1),
    };
    let model = dc_protocol::oppo::models::model_by_product_id(0x06_4414);
    let mut o = OppoReadings::for_model(model, &ReadError::NotReadYet);
    o.eq_preset = Reading::Value {
        value: WriteState::Confirmed(OppoEqPreset::Unknown(4)),
        freshness,
    };
    assert_eq!(bass_locked(&o), None);
    o.custom_eq = Reading::Value {
        value: vec![CustomPreset {
            id: 4,
            name: "Mine".to_owned(),
            selected: true,
            min: -6,
            max: 6,
            bands: Vec::new(),
        }],
        freshness,
    };
    assert_eq!(bass_locked(&o), Some(BASS_OWN_EQUALIZER));
}
