//! Galaxy Buds devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use super::*;
use dc_api::{GalaxyReadings, GalaxySetting};
use dc_core::DeviceClass;
use dc_protocol::model::{GALAXY_MEP_UUID, SPP_UUID, Uuid128};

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

#[tokio::test(start_paused = true)]
async fn unported_layout_is_unsupported_and_opens_no_link() {
    // derived-upstream: galaxyBudsDetector.js:20-78 (colour ids 0x0116..0x011C are the Buds Live),
    // c7d169b; the layout is not ported (plan call 2)
    let scripted = galaxy_transport(galaxy_device(0x0116, "Pocket Buds"));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Galaxy Buds Live"));
    let copy = Some("Galaxy Buds Live support is not ported yet");
    // derived-upstream: deviceConfigs/GalaxyBudsLive.js caseBattery, c7d169b
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.battery.len(), 3);
    assert!(s.battery.iter().all(|b| why(&b.reading) == copy));
    assert_eq!(why(&s.firmware), copy);
    let galaxy = s.galaxy.as_ref().expect("Galaxy readings");
    assert!(galaxy_reasons(galaxy).iter().all(|r| *r == copy));
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    h.at(10_000).await;
    assert_eq!(scripted.opens(), Vec::<u128>::new(), "no link is opened");
    assert_eq!(
        h.manager()
            .set(&s.id, Setting::Galaxy(GalaxySetting::TouchLock(true)))
            .poll(),
        Some(Err(ApiError::NotSupported {
            reason: "this Galaxy Buds model's protocol is not ported yet"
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
