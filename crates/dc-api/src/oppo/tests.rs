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
        Some("not available on OPPO, OnePlus or Realme earbuds")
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
    s.oppo = Some(OppoReadings::for_model(
        Some(budslink_wireless3()),
        &ReadError::NotReadYet,
    ));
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

// derived-doc: the read-only rows of crates/dc-protocol/src/oppo/guard/lists.rs `OFF` (dynamic bass
// on the Nord Buds 4, dual connection and high-res audio on every model, every setting of the Buds
// Wireless 3), recorded in docs/oppo-id-audit.md; the model rows are derived-private: PN-OPPO-26,
// PN-OPPO-27 and BudsLink deviceConfigs, as the model table says.
#[test]
fn a_switch_on_the_read_only_list_is_not_changed() {
    let nord = model_by_label(dc_core::Brand::OnePlus, "Nord Buds 4").unwrap();
    assert!(changes_switch(nord, Feature::InEarDetection));
    assert!(changes_switch(nord, Feature::SpatialAudio));
    assert!(
        !changes_switch(nord, Feature::DynamicBass),
        "read only on the Nord Buds 4"
    );
    assert!(
        !changes_switch(nord, Feature::DualConnection),
        "read only everywhere"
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
    assert!(!changes(nord, OppoSetting::BassLevel(0)), "no bass level");
    assert!(!changes(nord, adaptive));
}

#[test]
fn the_model_is_named_once_the_earbuds_said_which_they_are() {
    let mut s = snapshot(Some(dc_core::Brand::OnePlus), "Nord Buds 4");
    assert_eq!(model(&s), None, "not an OPPO-family snapshot");
    s.oppo = Some(OppoReadings::for_model(None, &ReadError::NotConnected));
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
    s.oppo = Some(OppoReadings::for_model(
        Some(budslink_wireless3()),
        &ReadError::NotReadYet,
    ));
    oppo_unreadable(&mut s, &ReadError::LinkDropped);
    assert_eq!(s.oppo.as_ref().unwrap().product_id, Some(0x20_0005));
    assert_eq!(s.parts, &[Part::Single]);
}

// derived-private: PN-OPPO-151 (no owner confirmed the `OnePlus` Buds Ace 3, PN-OPPO-168): the app
// draws its settings as values only, and no change of it is offered.
#[test]
fn an_unconfirmed_model_only_reads() {
    let ace3 = dc_protocol::oppo::models::model_by_product_id(0x06_6414).unwrap();
    assert!(reads_only(ace3));
    assert!(!changes(ace3, OppoSetting::EqPreset(OppoEqPreset::Bass)));
    assert!(!changes_switch(ace3, Feature::InEarDetection));
    let off = OppoSetting::NoiseControl(NoiseMode::Off);
    assert!(!changes(ace3, off));
}
