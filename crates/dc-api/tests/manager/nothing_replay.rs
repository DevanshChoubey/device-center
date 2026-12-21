//! A Nothing Ear through the device manager, over the recorded init exchange.
//!
//! Provenance of every frame: `fixtures/nothing_ear_init_derived.txt` (derived-upstream,
//! nothingBudsSocket.js:275-333,456-500, c7d169b; CRCs from an independent script; control bytes
//! copied from the host encoder, not observed on a device).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::nothing::{EnhancedBass, NothingFeature, NothingNoise};
use dc_api::{DeviceSnapshot, Silence};
use dc_core::{Battery, Freshness, Part, Percent, ReadError, Reading, WriteState};
use dc_protocol::nothing::models::NOTHING_UUID;
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

const INIT: &str = include_str!("../fixtures/nothing_ear_init_derived.txt");

fn device(name: &str) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 0x21]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![NOTHING_UUID],
        connected: true,
        identity_known: true,
    }
}

fn transport(text: &str, name: &str) -> RecordedTransport {
    RecordedTransport::new(device(name), parse(text).unwrap())
}

/// The fixture lines after the header comments, as a list.
fn lines() -> Vec<&'static str> {
    INIT.lines().filter(|l| !l.starts_with('#')).collect()
}

fn snapshot_at(t: i64) -> Freshness {
    Freshness::Snapshot { read_at: ms(t) }
}

fn live_at(t: i64) -> Freshness {
    Freshness::Live { received_at: ms(t) }
}

fn ok<T>(value: T, freshness: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness,
    }
}

fn level(percent: u8, charging: bool, freshness: Freshness) -> Reading<Battery> {
    Reading::Value {
        value: Battery {
            percent: Percent::new(percent).unwrap(),
            charging: Some(charging),
        },
        freshness,
    }
}

async fn run(text: &str, name: &str, until: u64) -> (Harness, RecordedTransport, DeviceSnapshot) {
    let transport = transport(text, name);
    let h = start(Arc::new(transport.clone()));
    h.at(until).await;
    let s = h.devices().remove(0);
    (h, transport, s)
}

fn part(s: &DeviceSnapshot, which: Part) -> &Reading<Battery> {
    &s.battery.iter().find(|p| p.part == which).unwrap().reading
}

// The init sends upstream's order, with the model first and no private request: no serial
// number (C006), clock (F00A), gestures (C018), noise config (C01D) or paired devices (C028).
// The replay is in lockstep: any other `out` is a mismatch.
#[tokio::test(start_paused = true)]
async fn init_sends_upstream_order_without_private_requests() {
    let (_h, transport, s) = run(INIT, "Pocket Buds", 600).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    let kinds: Vec<String> = lines()
        .iter()
        .filter(|l| l.contains(" out "))
        .map(|l| {
            let t: Vec<&str> = l.split(' ').collect();
            format!("{}{}", t[6], t[5])
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "c001", "f001", "c01c", "c007", "c01f", "c042", "c00e", "c041", "c01e", "c04e", "c027"
        ]
    );
    for private in ["c006", "f00a", "c018", "c01d", "c028"] {
        assert!(!kinds.iter().any(|k| k == private), "{private} was sent");
    }
    // every request was sent, so the link was never closed for a mismatch
    assert!(matches!(s.link, dc_core::LinkState::Connected { .. }));
}

#[tokio::test(start_paused = true)]
async fn init_reads() {
    let (_h, _t, s) = run(INIT, "Pocket Buds", 600).await;
    assert_eq!(s.model, Some("Nothing Ear"));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(*part(&s, Part::Left), level(72, false, snapshot_at(340)));
    assert_eq!(*part(&s, Part::Right), level(65, false, snapshot_at(340)));
    assert_eq!(*part(&s, Part::Case), level(40, true, snapshot_at(340)));
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.0.9.98".to_owned(),
            freshness: snapshot_at(380)
        }
    );
    let n = s.nothing.unwrap();
    assert_eq!(
        n.model_id,
        Reading::Value {
            value: "B171".to_owned(),
            freshness: snapshot_at(320)
        }
    );
    // The device reports preset 03. The sources disagree on what that is on this model
    // (`guard::OFF_PRESETS`), so it is not named.
    assert!(
        matches!(
            n.eq_preset,
            Reading::Error(ReadError::InvalidValue { raw: 3, .. })
        ),
        "{:?}",
        n.eq_preset
    );
    assert_eq!(n.in_ear_detection, ok(true, snapshot_at(400)));
    assert_eq!(n.low_latency, ok(false, snapshot_at(420)));
    // Turned off on this model (`guard::OFF_ON_MODEL`): never asked for, and it says why.
    assert_eq!(
        n.personalized_anc,
        Reading::Unsupported {
            reason: n
                .off_reason(NothingFeature::PersonalizedAnc)
                .unwrap()
                .to_owned()
        }
    );
    assert_eq!(
        n.noise_control,
        ok(NothingNoise::Transparency, snapshot_at(460))
    );
    assert_eq!(
        n.enhanced_bass,
        ok(
            EnhancedBass {
                enabled: true,
                level: Some(3)
            },
            snapshot_at(480)
        )
    );
    assert_eq!(n.multipoint, ok(true, snapshot_at(500)));
    assert!(matches!(n.spatial_audio, Reading::Unsupported { .. }));
}

#[tokio::test(start_paused = true)]
async fn battery_push_is_live_and_case_not_reported() {
    let (_h, _t, s) = run(INIT, "Pocket Buds", 750).await;
    assert_eq!(*part(&s, Part::Left), level(71, false, live_at(700)));
    assert_eq!(*part(&s, Part::Right), level(65, false, live_at(700)));
    assert_eq!(
        *part(&s, Part::Case),
        Reading::Error(ReadError::NotReported)
    );
}

#[tokio::test(start_paused = true)]
async fn anc_push_is_live() {
    let (_h, _t, s) = run(INIT, "Pocket Buds", 900).await;
    assert_eq!(
        s.nothing.unwrap().noise_control,
        ok(NothingNoise::AncLow, live_at(800))
    );
}

// derived-upstream: the id the device reports decides; the name is only a fallback
// (nothingBudsSocket.js:288-296, :335-356), c7d169b.
#[tokio::test(start_paused = true)]
async fn reported_id_beats_name() {
    let (_h, _t, s) = run(INIT, "CMF Buds 2", 600).await;
    assert_eq!(s.model, Some("Nothing Ear"));
    assert!(s.nothing.unwrap().noise_control.value().is_some());
}

const UNKNOWN_ID_HEAD: &str = "0 out 55 60 01 01 c0 00 00 01 24 df\n\
150 out 55 60 01 01 f0 00 00 02 6b de\n\
300 out 55 60 01 1c c0 00 00 03 49 1c\n\
320 in 55 60 01 1c 40 02 00 03 99 b9 fb bb\n";

fn why<T>() -> Reading<T> {
    Reading::Error(ReadError::ModelNotRecognised)
}

fn with_header(body: &str, name: &str) -> String {
    format!("# model: Nothing Ear\n# address: 02:00:00:00:00:21\n# name: {name}\n{body}")
}

// derived-upstream: an id that is in no table falls back to the name (_getModelByName
// :335-356), c7d169b. The frame is the plan's, CRC from an independent script.
#[tokio::test(start_paused = true)]
async fn unknown_id_falls_back_to_name() {
    let text = with_header(UNKNOWN_ID_HEAD, "Nothing Ear (a)");
    let (_h, _t, s) = run(&text, "Nothing Ear (a)", 400).await;
    assert_eq!(s.model, Some("Nothing Ear (a)"));
    // the link ends at once (the replay has no more lines), so only the value is checked
    assert_eq!(
        s.nothing.unwrap().model_id.value().map(String::as_str),
        Some("B999")
    );
}

// Ruling: the id the device reported stays shown (it is a value it gave), every other reading
// says the model is not recognised, and nothing more is sent.
#[tokio::test(start_paused = true)]
async fn no_id_no_name_is_not_recognised() {
    let text = with_header(UNKNOWN_ID_HEAD, "Studio Cans");
    let (_h, transport, s) = run(&text, "Studio Cans", 5_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert_eq!(s.firmware, why());
    assert_eq!(s.battery, Vec::new());
    let n = s.nothing.unwrap();
    assert_eq!(n.noise_control, why());
    assert_eq!(n.eq_preset, why());
    assert_eq!(n.enhanced_bass, why());
    assert_eq!(n.multipoint, why());
    assert_eq!(n.low_latency, why());
    assert_eq!(n.in_ear_detection, why());
    assert_eq!(n.personalized_anc, why());
    assert_eq!(n.spatial_audio, why());
}

// No reading stays "not read yet": a request with no reply ends as NoReply after 2 s and the
// rest of the init goes on.
#[tokio::test(start_paused = true)]
async fn no_reply_is_no_reply() {
    let text = INIT
        .lines()
        .filter(|l| !l.starts_with("420 in "))
        .collect::<Vec<_>>()
        .join("\n");
    let (_h, transport, s) = run(&text, "Pocket Buds", 3_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    let n = s.nothing.unwrap();
    assert_eq!(n.low_latency, Reading::Error(ReadError::NoReply));
    assert!(n.noise_control.value().is_some());
    assert!(n.multipoint.value().is_some());
}

#[tokio::test(start_paused = true)]
async fn link_drop_makes_nothing_stale() {
    let text = format!("# disconnect-at-ms: 600\n{INIT}");
    let mut h = start(Arc::new(transport(&text, "Pocket Buds").disconnect_at(600)));
    let s = h
        .first("stale", |s| {
            matches!(
                s.nothing.as_ref().map(|n| &n.noise_control),
                Some(Reading::Value {
                    freshness: Freshness::Stale { .. },
                    ..
                })
            )
        })
        .await;
    let stale = Freshness::Stale { since: ms(600) };
    let n = s.nothing.clone().unwrap();
    assert_eq!(n.noise_control, ok(NothingNoise::Transparency, stale));
    assert_eq!(*part(&s, Part::Left), level(72, false, stale));
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.0.9.98".to_owned(),
            freshness: stale
        }
    );
}

/// The battery request after the init's 11 requests (sequence number 12), CRC from an independent
/// script over nothingBudsSocket.js:104-121's layout, c7d169b.
const PROBE: &str = "55 60 01 07 c0 00 00 0c 6d 1a";

// The 60 s and 5 s are the owner's approved behaviour on every brand (`session/watchdog.rs`). The
// fixture's last frame is the push at 800 ms, so the probe is due at 60 800 ms.
#[tokio::test(start_paused = true)]
async fn a_silent_device_is_asked_once_and_then_shown_as_not_answering() {
    let text = format!("{INIT}60800 out {PROBE}\n");
    let (h, transport, s) = run(&text, "Pocket Buds", 65_400).await;
    assert_eq!(s.silence, Silence::Answering);
    h.at(66_000).await;
    let s = h.devices().remove(0);
    assert!(matches!(s.link, dc_core::LinkState::Connected { .. }));
    assert_eq!(
        s.silence,
        Silence::Silent {
            last_frame: ms(800)
        }
    );
    // Drawn as old, never as live (rule A2).
    assert_eq!(
        s.shown().nothing.unwrap().noise_control,
        ok(NothingNoise::AncLow, Freshness::Stale { since: ms(800) })
    );
    h.at(300_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn any_frame_lifts_the_silence() {
    let push = "55 60 01 03 e0 03 00 22 01 03 00 e2 a7";
    let text = format!("{INIT}60800 out {PROBE}\n70000 in {push}\n");
    let (h, _t, s) = run(&text, "Pocket Buds", 66_000).await;
    assert!(matches!(s.silence, Silence::Silent { .. }));
    h.at(70_100).await;
    let s = h.devices().remove(0);
    assert_eq!(s.silence, Silence::Answering);
    assert_eq!(
        s.nothing.unwrap().noise_control,
        ok(NothingNoise::AncLow, live_at(70_000))
    );
}

// The recording has eight reads after the model reply at 320 ms, 2 s each: the last one is asked for at
// 14.32 s and awaited until 16.32 s.
#[tokio::test(start_paused = true)]
async fn the_last_reading_is_awaited_while_the_reads_before_it_run_out() {
    // Only the model is answered.
    let text = INIT
        .lines()
        .filter(|l| !l.contains(" in ") || l.starts_with("320 in "))
        .collect::<Vec<_>>()
        .join("\n");
    let (h, transport, s) = run(&text, "Pocket Buds", 16_200).await;
    assert!(s.awaiting_first_read);
    assert_eq!(
        s.nothing.unwrap().multipoint,
        Reading::Error(ReadError::NotReadYet)
    );
    h.at(16_400).await;
    let s = h.devices().remove(0);
    assert!(!s.awaiting_first_read);
    assert_eq!(
        s.nothing.unwrap().multipoint,
        Reading::Error(ReadError::NoReply)
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
