//! Galaxy Buds devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, DeviceSnapshot, Setting};
use dc_api::{GalaxyReadings, GalaxySetting, NoiseControl, SettingsSupport, WearState};
use dc_core::DeviceClass;
use dc_core::{Freshness, LinkState, Part, ReadError, Reading, WriteState};
use dc_protocol::model::{GALAXY_MEP_UUID, SPP_UUID, Uuid128};
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, Transport, parse};

/// A paired Galaxy Buds device advertising the colour-id UUID `color_id`, with no modalias (Galaxy
/// devices are recognised by UUID and name, never by modalias).
fn galaxy_device(color_id: u16, name: &str) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 5]),
        name: Some(name.to_owned()),
        modalias: None,
        // derived-upstream: galaxyBudsConfig.js:78-80 (MEP and SPP UUIDs, DeviceIdPrefixUUID
        // d908aab5-7a90-4cbe-8641-86a553db + the two-byte id), c7d169b
        uuids: vec![
            GALAXY_MEP_UUID,
            SPP_UUID,
            Uuid128::parse(&format!("d908aab5-7a90-4cbe-8641-86a553db{color_id:04x}")).unwrap(),
        ],
        connected: true,
        identity_known: true,
    }
}

/// A scripted transport for `device` that never reports a modalias.
fn galaxy_transport(device: PairedDevice) -> Arc<Scripted> {
    let scripted = Scripted::new(RecordedTransport::new(device, parse("").unwrap()), 0);
    *scripted.modalias.lock().unwrap() = None;
    Arc::new(scripted)
}

fn why<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

/// The reason of every Galaxy-specific reading, in field order (the wear parts first).
fn galaxy_reasons(g: &GalaxyReadings) -> Vec<Option<&str>> {
    let mut reasons: Vec<Option<&str>> = g.wear.iter().map(|w| why(&w.reading)).collect();
    reasons.extend([
        why(&g.noise_control),
        why(&g.ambient_level),
        why(&g.anc_level),
        why(&g.noise_cycle),
        why(&g.detect_conversations),
        why(&g.conversation_timeout),
        why(&g.eq),
        why(&g.stereo_balance),
        why(&g.touch_lock),
        why(&g.touch_and_hold),
        why(&g.sidetone),
        why(&g.one_earbud),
        why(&g.outside_double_tap),
        why(&g.ambient_custom),
        why(&g.low_latency),
    ]);
    reasons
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
async fn galaxy_without_modalias_is_galaxy() {
    // derived-upstream: galaxyBudsDetector.js:20-78 (colour ids 0x012A..0x012D are the Buds Pro)
    // and checkForSamsungBuds (no modalias is read), c7d169b
    let mut h = start(galaxy_transport(galaxy_device(0x012A, "Pocket Buds")));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Galaxy Buds Pro"));
    // our rule A1: only a model with a session can be reached with the CLI
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(s.name.as_deref(), Some("Pocket Buds"));
    // derived-upstream: deviceConfigs/GalaxyBudsPro.js caseBattery, c7d169b
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    let galaxy = s.galaxy.expect("a Galaxy device has Galaxy readings");
    // our rule A1: nothing has been read from the device, so no reading holds a value
    assert!(s.battery.iter().all(|b| b.reading.value().is_none()));
    assert!(s.firmware.value().is_none());
    assert!(galaxy.wear.iter().all(|w| w.reading.value().is_none()));
    assert!(galaxy.noise_control.value().is_none());
    assert!(galaxy.eq.value().is_none());
}

#[tokio::test(start_paused = true)]
async fn sony_devices_have_no_galaxy_readings() {
    let mut h = start(Arc::new(xm4(INIT)));
    let s = h.first("init", init_done).await;
    assert_eq!(s.galaxy, None);
    assert_eq!(s.settings, SettingsSupport::Full);
    // every Sony field is as lists_and_runs_xm4 reads it
    assert_eq!(s.model, Some("WH-1000XM4"));
    assert_eq!(
        s.battery,
        battery_72(Freshness::Snapshot { read_at: ms(80) })
    );
    assert!(matches!(s.listening, Reading::Value { .. }));
    assert!(
        sony_reasons(&s)
            .iter()
            .all(|r| r.is_none_or(|r| !r.contains("Galaxy")))
    );
    // a device that is not recognised has none either
    let unknown = PairedDevice {
        uuids: Vec::new(),
        modalias: None,
        ..xm4_device()
    };
    let mut h = start(Arc::new(RecordedTransport::new(
        unknown,
        parse("").unwrap(),
    )));
    assert_eq!(h.first("listing", |_| true).await.galaxy, None);
}

#[tokio::test(start_paused = true)]
async fn galaxy_sony_fields_are_unsupported() {
    let mut h = start(galaxy_transport(galaxy_device(0x012A, "Pocket Buds")));
    let s = h.first("listing", |_| true).await;
    // our rule A1: a Galaxy device has none of the Sony settings, and says so
    assert_eq!(
        sony_reasons(&s),
        vec![Some("not available on Galaxy Buds Pro"); 9]
    );
}

// Rewritten from `unported_layout_is_unsupported_and_opens_no_link`: every layout is decoded now,
// so the Buds Live has a session like the Pro. It is read and set by the CLI (its snapshot says `CliOnly`), its readings say they are not read yet rather than "not supported yet", and the
// manager opens its link. Only what the Live lacks is `Unsupported`.
#[tokio::test(start_paused = true)]
async fn the_live_has_a_session_and_opens_a_link() {
    // derived-upstream: galaxyBudsDetector.js:20-78 (colour ids 0x0116..0x011C are the Buds Live),
    // c7d169b
    let scripted = galaxy_transport(galaxy_device(0x0116, "Pocket Buds"));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Galaxy Buds Live"));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    // derived-upstream: deviceConfigs/GalaxyBudsLive.js caseBattery, c7d169b
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.battery.len(), 3);
    assert!(s.battery.iter().all(|b| why(&b.reading).is_none()));
    assert_eq!(why(&s.firmware), None);
    let galaxy = s.galaxy.as_ref().expect("Galaxy readings");
    // derived-upstream: deviceConfigs/GalaxyBudsLive.js features (`noiseCancellation`, `stereoPan`,
    // no `noiseControl`, no `ambientSound`), c7d169b: the Live has a mode and a balance, nothing
    // else of the settings
    assert_eq!(why(&galaxy.noise_control), None);
    assert_eq!(why(&galaxy.stereo_balance), None);
    assert_eq!(
        why(&galaxy.noise_cycle),
        Some("not available on Galaxy Buds Live")
    );
    assert!(
        galaxy_reasons(galaxy)
            .iter()
            .all(|r| r.is_none_or(|text| text == "not available on Galaxy Buds Live")),
        "{galaxy:?}"
    );
    h.at(10_000).await;
    assert_eq!(scripted.opens().first(), Some(&0), "its link is opened");
}

// Merge of main (0.1.0) into m3: a Galaxy Buds Pro runs a session, so an open the OS refuses is
// tried once per connection and every reading says why (m3 S0, review C1).
#[tokio::test(start_paused = true)]
async fn a_refused_galaxy_open_is_tried_once_and_shows_why() {
    let scripted = galaxy_transport(galaxy_device(0x012A, "Pocket Buds"));
    *scripted.open_error.lock().unwrap() = Some(dc_transport::TransportError::PermissionDenied);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    tokio::time::timeout(std::time::Duration::from_secs(60), h.at(10_000))
        .await
        .expect("the manager spun without yielding: the refused open is being retried");
    assert_eq!(scripted.opens(), vec![0]);
    let s = &h.devices()[0];
    assert_eq!(s.model, Some("Galaxy Buds Pro"));
    assert!(matches!(s.link, LinkState::Connected { .. }), "{s:?}");
    let text = format!(
        "{} {}",
        dc_transport::PERMISSION_DENIED,
        dc_api::REFUSAL_RETRY_HINT
    );
    assert!(s.battery.len() >= 2, "left and right at least: {s:?}");
    assert!(
        s.battery
            .iter()
            .all(|b| why(&b.reading) == Some(text.as_str())),
        "{s:?}"
    );
    let galaxy = s.galaxy.as_ref().expect("Galaxy readings");
    assert_eq!(why(&galaxy.noise_control), Some(text.as_str()));
    assert_eq!(
        h.manager()
            .set(&s.id, Setting::Galaxy(GalaxySetting::TouchLock(true)))
            .poll(),
        Some(Err(ApiError::NotSupported {
            reason: dc_transport::PERMISSION_DENIED
        }))
    );
}

#[tokio::test(start_paused = true)]
async fn sony_session_refuses_galaxy_setting() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Galaxy(GalaxySetting::TouchLock(true)));
    // our rule A3: a Sony session has no Galaxy settings and sends nothing
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Galaxy Buds settings",
            model: "WH-1000XM4",
        })
    );
    // "sends nothing", asserted: the replay is in lockstep and every `out` line of the init
    // exchange is spent, so any byte written now would be recorded as a mismatch
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn testing_header_resolves_a_galaxy_model() {
    let text = "# provenance: derived-upstream\n# address: 02:00:00:00:00:05\n\
                # name: Pocket Buds\n# model: Galaxy Buds Live\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    assert_eq!(
        h.first("listing", |_| true).await.model,
        Some("Galaxy Buds Live")
    );
    let pro = text.replace("Galaxy Buds Live", "Galaxy Buds Pro");
    let mut h = start(testing::recorded(&pro, ReplayOptions::default()).unwrap());
    assert_eq!(
        h.first("listing", |_| true).await.model,
        Some("Galaxy Buds Pro")
    );
}

const BUDS_PRO_INIT: &str = include_str!("../fixtures/buds_pro_init_derived.txt");

// The Pro session through the supervisor: the init exchange and the pushes of
// buds_pro_init_derived.txt arrive as readings, a link drop turns every one of them stale and
// the manager reconnects and reads them again (the stub this replaces showed nothing).
#[expect(
    clippy::too_many_lines,
    reason = "one scenario: read, drop, reconnect; each step asserts its own readings"
)]
#[tokio::test(start_paused = true)]
async fn galaxy_pro_session_reads_then_goes_stale_and_recovers() {
    let transport = testing::recorded(
        BUDS_PRO_INIT,
        ReplayOptions {
            disconnect_at_ms: Some(2000),
            ..ReplayOptions::default()
        },
    )
    .unwrap();
    let mut h = start(transport);
    let s = h
        .first("the noise-control push", |s| {
            s.galaxy.as_ref().is_some_and(|g| {
                g.noise_control.value()
                    == Some(&WriteState::Confirmed(NoiseControl::NoiseReduction))
            })
        })
        .await;
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    // derived-upstream: the fixture's battery push at 900 (L71 R65 case 40) and firmware push at
    // 950 (galaxyBudsSocket.js :507-524, :224-232, c7d169b)
    let live = Freshness::Live {
        received_at: ms(900),
    };
    let levels: Vec<_> = s
        .battery
        .iter()
        .map(|p| (p.part, p.reading.value().map(|b| b.percent.get())))
        .collect();
    assert_eq!(
        levels,
        vec![
            (Part::Left, Some(71)),
            (Part::Right, Some(65)),
            (Part::Case, Some(40))
        ]
    );
    assert!(s.battery.iter().all(|p| matches!(
        p.reading,
        Reading::Value { freshness, .. } if freshness == live
    )));
    assert_eq!(s.firmware.value().map(String::as_str), Some("R190XXU0AUA1"));
    let g = s.galaxy.as_ref().unwrap();
    assert!(
        g.wear
            .iter()
            .all(|w| w.reading.value() == Some(&WearState::Wearing))
    );

    // the drop at 2000: the supervisor shows Reconnecting, and nothing is current
    let s = h
        .first("reconnecting", |s| {
            matches!(s.link, LinkState::Reconnecting { .. })
        })
        .await;
    assert_eq!(s.link, LinkState::Reconnecting { lost_at: ms(2000) });
    let stale = Freshness::Stale { since: ms(2000) };
    assert!(s.battery.iter().all(|p| matches!(
        p.reading,
        Reading::Value { freshness, .. } if freshness == stale
    )));
    assert!(matches!(s.firmware, Reading::Value { freshness, .. } if freshness == stale));
    let g = s.galaxy.as_ref().unwrap();
    assert!(matches!(g.noise_control, Reading::Value { freshness, .. } if freshness == stale));
    assert!(matches!(g.eq, Reading::Value { freshness, .. } if freshness == stale));
    assert!(
        g.wear
            .iter()
            .all(|w| matches!(w.reading, Reading::Value { freshness, .. } if freshness == stale))
    );

    // after the first backoff (1000 ms) the link reopens and the init is read again
    let s = h
        .first("reconnected", |s| {
            matches!(s.link, LinkState::Connected { since } if since == ms(3000))
                && matches!(
                    s.galaxy.as_ref().map(|g| &g.eq),
                    Some(Reading::Value {
                        freshness: Freshness::Snapshot { .. },
                        ..
                    })
                )
        })
        .await;
    // the 0x68 firmware push is replayed later, so firmware has no value yet (not the stale one)
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReported));
    assert_eq!(
        s.battery
            .iter()
            .map(|p| p.reading.value().map(|b| b.percent.get()))
            .collect::<Vec<_>>(),
        vec![Some(72), Some(65), Some(40)]
    );
}

#[tokio::test(start_paused = true)]
async fn galaxy_brand_is_samsung() {
    // Buds Pro: has a session. derived-upstream: galaxyBudsDetector.js:20-78, c7d169b
    let mut h = start(galaxy_transport(galaxy_device(0x012A, "Pocket Buds")));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Galaxy Buds Pro"));
    assert_eq!(s.brand, Some(dc_core::Brand::Samsung));
    // Buds Live: has a session too (every layout is decoded).
    let mut h = start(galaxy_transport(galaxy_device(0x0116, "Pocket Buds")));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Galaxy Buds Live"));
    assert_eq!(s.brand, Some(dc_core::Brand::Samsung));
}

// derived-doc: GalaxyBudsClient GalaxyBudsRFCommProtocol.md:302-306, 9896f5e (the id 0x016B). Our rule H2: no
// status layout of the Galaxy Buds On is proven, so it is named and sent nothing.
#[tokio::test(start_paused = true)]
async fn the_buds_on_is_named_and_sent_nothing() {
    let transport = galaxy_transport(galaxy_device(0x016B, "Pocket Buds"));
    let mut h = start(transport.clone());
    let s = h.first("listing", |_| true).await;
    h.at(70_000).await;
    assert_eq!(s.model, Some("Galaxy Buds On"));
    assert_eq!(s.brand, Some(dc_core::Brand::Samsung));
    assert_eq!(s.settings, SettingsSupport::NotSupported);
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(s.battery, Vec::new());
    assert!(why(&s.firmware).is_some_and(|r| r.contains("not confirmed")));
    // no link was ever opened
    assert_eq!(*transport.opens.lock().unwrap(), Vec::<u128>::new());
}
