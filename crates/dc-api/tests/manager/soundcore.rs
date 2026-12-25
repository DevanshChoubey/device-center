//! Soundcore devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::soundcore::{Flag, SoundcoreSetting};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, DeviceSnapshot, Setting, SettingsSupport};
use dc_core::{Brand, DeviceClass, Freshness, LinkState, Part, Reading};
use dc_protocol::model::{SPP_UUID, Uuid128};
use dc_protocol::soundcore::guard::{model_off, nothing_sent};
use dc_protocol::soundcore::models::{Body, SOUNDCORE_MODELS, vendor_uuid};
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

/// A paired Soundcore device advertising the serial port and the vendor UUID of `code`, with a
/// name that names no model and no modalias: only the UUID can identify it.
fn soundcore_device(code: [u8; 2]) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("Pocket Earbuds".to_owned()),
        modalias: None,
        // derived-upstream: soundcoreDevice.js:43-54 (isSoundcore: SPP + the vendor UUID,
        // 0cf12d31-fac3-4553-bd80-d6832e7b + the model code), c7d169b
        uuids: vec![SPP_UUID, vendor_uuid(code)],
        connected: true,
        identity_known: true,
    }
}

fn transport(device: PairedDevice) -> Arc<RecordedTransport> {
    Arc::new(RecordedTransport::new(device, parse("").unwrap()))
}

fn why<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

fn sony_reasons(s: &DeviceSnapshot) -> Vec<Option<&str>> {
    vec![
        why(&s.listening),
        why(&s.equalizer),
        why(&s.speak_to_chat),
        why(&s.speak_to_chat_config),
        why(&s.dsee),
        why(&s.pause_when_taken_off),
        why(&s.auto_power_off),
        why(&s.voice_notifications),
        why(&s.paired_hosts),
    ]
}

#[tokio::test(start_paused = true)]
async fn soundcore_is_recognised_by_uuid() {
    // derived-upstream: soundcoreConfig.js:6-9 (model codes 3947 and 3956), c7d169b
    for (code, model, settings) in [
        ([0x39, 0x47], "Liberty 4 NC", SettingsSupport::CliOnly),
        // turned off: see `the_liberty_5_pro_is_listed_with_its_reason_and_sent_nothing`
        ([0x39, 0x56], "Liberty 5 Pro", SettingsSupport::NotSupported),
    ] {
        let mut h = start(transport(soundcore_device(code)));
        let s = h.first("listing", |_| true).await;
        assert_eq!(s.model, Some(model));
        assert_eq!(s.brand, Some(Brand::Soundcore));
        assert_eq!(s.class, Some(DeviceClass::Earbuds));
        // our rule A1: only the CLI reaches it until the owner has run it on hardware
        assert_eq!(s.settings, settings);
        // derived-upstream: deviceConfigs/SoundcoreLiberty4NC.js (case battery), c7d169b
        assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
        let soundcore = s.soundcore.as_ref().expect("Soundcore readings");
        // our rule A1: nothing was read from the device, so no reading holds a value
        assert!(s.battery.iter().all(|b| b.reading.value().is_none()));
        assert!(s.firmware.value().is_none());
        assert!(soundcore.ambient.value().is_none());
        assert!(soundcore.equalizer.value().is_none());
        assert_eq!(soundcore.flags.len(), 8);
        assert_eq!(soundcore.gestures.len(), 8);
        assert_eq!(s.galaxy, None);
    }
}

// derived-doc: the Liberty 5 Pro's protocol is not the ported one (docs/soundcore-id-audit.md). It
// is listed as connected, every reading says why it has no value, and no link is opened.
#[tokio::test(start_paused = true)]
async fn the_liberty_5_pro_is_listed_with_its_reason_and_sent_nothing() {
    const REASON: &str =
        "this model uses a newer Soundcore protocol that this app does not have yet";
    let transport = transport(soundcore_device([0x39, 0x56]));
    let mut h = start(transport.clone());
    let s = h.first("listing", |_| true).await;
    h.at(70_000).await;
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert!(s.battery.iter().all(|b| why(&b.reading) == Some(REASON)));
    assert_eq!(why(&s.firmware), Some(REASON));
    let r = s.soundcore.as_ref().expect("Soundcore readings");
    assert_eq!(why(&r.ambient), Some(REASON));
    assert_eq!(why(&r.hosts), Some(REASON));
    let setting = Setting::Soundcore(SoundcoreSetting::Flag(Flag::TouchLock, true));
    let ticket = h.manager().set(&s.id, setting);
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::NotSupported { reason: REASON })
    );
    // the fixture is empty, so any frame sent would be a mismatch
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// our rules A1 and H1: a model the wire guard lists nothing for is listed as connected, every reading gives
// the reason, a setting is refused with it, and no link is opened. No reading says that the model
// lacks something: nobody here knows.
#[tokio::test(start_paused = true)]
async fn a_model_without_a_guard_entry_is_listed_with_its_reason_and_sent_nothing() {
    let silent = || {
        SOUNDCORE_MODELS
            .iter()
            .filter(|m| model_off(m).is_none())
            .filter_map(|m| nothing_sent(m).map(|reason| (m, reason)))
    };
    assert!(silent().count() > 0);
    for (model, reason) in silent() {
        let transport = transport(PairedDevice {
            uuids: vec![SPP_UUID, model.vendor_uuid()],
            ..soundcore_device([0, 0])
        });
        let mut h = start(transport.clone());
        let s = h.first("listing", |_| true).await;
        h.at(70_000).await;
        assert_eq!(s.model, Some(model.name));
        assert!(matches!(s.link, LinkState::Connected { .. }));
        assert_eq!(s.settings, SettingsSupport::NotSupported);
        assert!(s.battery.iter().all(|b| why(&b.reading) == Some(reason)));
        assert_eq!(why(&s.firmware), Some(reason));
        let r = s.soundcore.as_ref().expect("Soundcore readings");
        // a row for a model with a capture already says what is not ported yet
        if model.unported.is_empty() {
            for text in [why(&r.ambient), why(&r.equalizer), why(&r.cycle)] {
                assert_eq!(text, Some(reason), "{}", model.name);
            }
            let rest = [
                why(&r.auto_power_off),
                why(&r.volume_limit),
                why(&r.ldac),
                why(&r.multipoint),
                why(&r.hosts),
            ];
            assert_eq!(rest, [Some(reason); 5], "{}", model.name);
        }
        let setting = Setting::Soundcore(SoundcoreSetting::Flag(Flag::TouchTone, true));
        let ticket = h.manager().set(&s.id, setting);
        assert_eq!(
            answer(&ticket).await,
            Err(ApiError::NotSupported { reason })
        );
        // the fixture is empty, so any frame sent would be a mismatch
        assert_eq!(transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn soundcore_sony_fields_are_unsupported() {
    let mut h = start(transport(soundcore_device([0x39, 0x47])));
    let s = h.first("listing", |_| true).await;
    // our rule A1: a Soundcore device has none of the Sony settings, and says so
    assert_eq!(
        sony_reasons(&s),
        vec![Some("not available on Liberty 4 NC"); 9]
    );
    assert!(matches!(
        s.link,
        LinkState::Connecting | LinkState::Connected { .. }
    ));
}

#[tokio::test(start_paused = true)]
async fn sony_and_galaxy_devices_have_no_soundcore_readings() {
    let mut h = start(Arc::new(xm4(INIT)));
    assert_eq!(h.first("init", init_done).await.soundcore, None);
    let text = "# provenance: derived-upstream\n# address: 02:00:00:00:00:05\n\
                # name: Pocket Buds\n# model: Galaxy Buds Live\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    assert_eq!(h.first("listing", |_| true).await.soundcore, None);
}

#[tokio::test(start_paused = true)]
async fn sony_session_refuses_soundcore_setting() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    let ticket = h.manager().set(
        &s.id,
        Setting::Soundcore(SoundcoreSetting::Flag(Flag::TouchLock, true)),
    );
    // our rule A3: a Sony session has no Soundcore settings and sends nothing
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Soundcore settings",
            model: "WH-1000XM4",
        })
    );
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn unknown_vendor_code_is_not_recognised() {
    // derived-upstream: soundcoreDevice.js:43-54, a vendor UUID whose model code is not in the
    // table is not a ported model, c7d169b
    let mut h = start(transport(soundcore_device([0x39, 0x99])));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.soundcore, None);
    assert_eq!(s.brand, None);
    assert_eq!(s.model, None);
    // the serial port alone is not enough either
    let spp_only = PairedDevice {
        uuids: vec![SPP_UUID],
        ..soundcore_device([0x39, 0x47])
    };
    let mut h = start(transport(spp_only));
    assert_eq!(h.first("listing", |_| true).await.soundcore, None);
    // and the vendor UUID without the serial port
    let vendor_only = PairedDevice {
        uuids: vec![vendor_uuid([0x39, 0x47])],
        ..soundcore_device([0x39, 0x47])
    };
    let mut h = start(transport(vendor_only));
    assert_eq!(h.first("listing", |_| true).await.soundcore, None);
}

#[tokio::test(start_paused = true)]
async fn testing_header_resolves_a_soundcore_model() {
    let text = "# provenance: derived-upstream\n# address: 02:00:00:00:00:07\n\
                # name: Pocket Earbuds\n# model: Liberty 5 Pro\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Liberty 5 Pro"));
    assert_eq!(s.brand, Some(Brand::Soundcore));
}

const BUDS_PRO_INIT: &str = include_str!("../fixtures/buds_pro_init_derived.txt");

#[tokio::test(start_paused = true)]
async fn galaxy_session_refuses_soundcore_setting() {
    let transport = testing::recorded(BUDS_PRO_INIT, ReplayOptions::default()).unwrap();
    let mut h = start(transport);
    let s = h
        .first("the noise-control push", |s| {
            s.galaxy
                .as_ref()
                .is_some_and(|g| g.noise_control.value().is_some())
        })
        .await;
    let ticket = h.manager().set(
        &s.id,
        Setting::Soundcore(SoundcoreSetting::Flag(Flag::TouchLock, true)),
    );
    // our rule A3: a Galaxy session has no Soundcore settings
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Soundcore settings",
            model: "Galaxy Buds Pro",
        })
    );
}

const LIBERTY_INIT: &str = include_str!("../fixtures/liberty_4_nc_init_derived.txt");

#[tokio::test(start_paused = true)]
async fn soundcore_session_reads_then_goes_stale_and_recovers() {
    let transport = testing::recorded(
        LIBERTY_INIT,
        ReplayOptions {
            disconnect_at_ms: Some(2000),
            ..ReplayOptions::default()
        },
    )
    .unwrap();
    let mut h = start(transport);
    let s = h
        .first("the host list", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| r.hosts.value().is_some())
        })
        .await;
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    // derived-upstream: the fictional state body (left 4, right 3, case 5 of 5, 20 percent a step)
    let levels: Vec<_> = s
        .battery
        .iter()
        .map(|p| (p.part, p.reading.value().map(|b| b.percent.get())))
        .collect();
    assert_eq!(
        levels,
        vec![
            (Part::Left, Some(80)),
            (Part::Right, Some(60)),
            (Part::Case, Some(100))
        ]
    );
    assert_eq!(
        s.firmware.value().map(String::as_str),
        Some("08.61 / 08.60")
    );
    let s = h
        .first("reconnecting", |s| {
            matches!(s.link, LinkState::Reconnecting { .. })
        })
        .await;
    assert_eq!(s.link, LinkState::Reconnecting { lost_at: ms(2000) });
    let stale = Freshness::Stale { since: ms(2000) };
    assert!(matches!(s.firmware, Reading::Value { freshness, .. } if freshness == stale));
    let r = s.soundcore.as_ref().unwrap();
    assert!(matches!(r.ambient, Reading::Value { freshness, .. } if freshness == stale));
}

// derived-upstream: the model codes of OpenSCQ30 (its README), b9d2bab. Most of
// these models are read only, and say so (our rule A1).
#[tokio::test(start_paused = true)]
async fn models_with_a_capture_are_recognised_by_uuid() {
    let both = &[Part::Left, Part::Right][..];
    let with_case = &[Part::Left, Part::Right, Part::Case][..];
    for (code, model, parts) in [
        ([0x39, 0x36], "Space A40", with_case),
        ([0x39, 0x52], "Liberty 3 Pro", with_case),
        ([0x39, 0x55], "P40i", with_case),
        ([0x33, 0x88], "AeroClip", with_case),
        ([0x39, 0x09], "Liberty 2 Pro", both),
        ([0x39, 0x53], "Liberty 4", with_case),
        ([0x39, 0x57], "Liberty 5", with_case),
        ([0x39, 0x59], "P30i / R50i NC", both),
        ([0x39, 0x68], "Sport X20", with_case),
    ] {
        let mut h = start(transport(soundcore_device(code)));
        let s = h.first("listing", |_| true).await;
        assert_eq!(s.model, Some(model));
        assert_eq!(s.brand, Some(Brand::Soundcore));
        // these three have settings with two sources (guard::MODEL_SENDS)
        let settings = if ["Space A40", "P30i / R50i NC", "Liberty 4"].contains(&model) {
            SettingsSupport::CliOnly
        } else {
            SettingsSupport::ReadingsOnly
        };
        assert_eq!(s.settings, settings, "{model}");
        assert_eq!(s.parts, parts, "{model}");
        assert!(s.battery.iter().all(|b| b.reading.value().is_none()));
    }
}

// our rule A1: headphones are listed as headphones with one battery, and have no case or second earbud. Those with a capture are
// read only but for the Q20i, the Life Q30, the Space One Pro and the Space 2, the others have no settings at all.
#[tokio::test(start_paused = true)]
async fn headphones_are_listed_as_headphones() {
    let read = [
        "Life Q30 / Q30",
        "Life Tune",
        "Q20i",
        "Space One Pro",
        "Space 2",
    ];
    let all: Vec<_> = SOUNDCORE_MODELS
        .iter()
        .filter(|m| m.body == Body::Headband)
        .collect();
    assert_eq!(all.len(), 12);
    for model in all {
        let mut h = start(transport(PairedDevice {
            uuids: vec![SPP_UUID, model.vendor_uuid()],
            ..soundcore_device([0, 0])
        }));
        let s = h.first("listing", |_| true).await;
        assert_eq!(s.model, Some(model.name));
        assert_eq!(s.class, Some(DeviceClass::Headphones), "{}", model.name);
        assert_eq!(s.parts, [Part::Single], "{}", model.name);
        let shown: Vec<_> = s.battery.iter().map(|b| b.part).collect();
        assert_eq!(shown, [Part::Single], "{}", model.name);
        let settings =
            if ["Q20i", "Life Q30 / Q30", "Space One Pro", "Space 2"].contains(&model.name) {
                SettingsSupport::CliOnly
            } else if read.contains(&model.name) {
                SettingsSupport::ReadingsOnly
            } else {
                SettingsSupport::NotSupported
            };
        assert_eq!(s.settings, settings, "{}", model.name);
    }
}

// derived-upstream: OpenSCQ30 tools/soundcore-device-faker/devices/d1202.toml:3, d1202c.toml:3 and d1301.toml:3, b9d2bab. The P31i, the
// R60i NC and the Sleep A30 are recognised by their own UUID, listed as earbuds, and sent nothing (our rule H2: one source, a simulator).
// The R60i NC's UUID has no `d` before its code (`71202c`), so the helper above, which builds A series UUIDs, cannot make it.
#[tokio::test(start_paused = true)]
async fn the_d_series_earbuds_with_a_simulator_uuid_are_listed_and_sent_nothing() {
    for (uuid, model) in [
        ("0cf12d31-fac3-4553-bd80-d6832e7d1202", "P31i"),
        ("0cf12d31-fac3-4553-bd80-d6832e71202c", "R60i NC"),
        ("0cf12d31-fac3-4553-bd80-d6832e7d1301", "Sleep A30"),
    ] {
        let transport = transport(PairedDevice {
            uuids: vec![SPP_UUID, Uuid128::parse(uuid).expect("a UUID")],
            ..soundcore_device([0, 0])
        });
        let mut h = start(transport.clone());
        let s = h.first("listing", |_| true).await;
        h.at(70_000).await;
        assert_eq!(s.model, Some(model));
        assert_eq!(s.brand, Some(Brand::Soundcore));
        assert_eq!(s.class, Some(DeviceClass::Earbuds), "{model}");
        assert_eq!(s.settings, SettingsSupport::NotSupported, "{model}");
        assert!(
            s.battery.iter().all(|b| b.reading.value().is_none()),
            "{model}"
        );
        // no recorded frame exists, so any frame sent would be a mismatch
        assert_eq!(transport.mismatches(), Vec::<String>::new(), "{model}");
    }
}
