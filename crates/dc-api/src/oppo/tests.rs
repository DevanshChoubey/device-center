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

// derived-upstream: deviceConfigs/RealmeBudsWireless3.js (`batteryLR: false`, no case), c7d169b
#[test]
fn wireless3_has_no_case_and_no_levels() {
    let mut s = snapshot(Some(dc_core::Brand::Realme), "Buds Wireless 3");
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
