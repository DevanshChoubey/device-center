//! A device with the name of a Life Q30, the serial port and no Soundcore service: tried once, and it is that model only when its
//! state says so.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use dc_api::soundcore::{AmbientMode, SoundcoreSetting};
use dc_api::{ApiError, DeviceSnapshot, Setting, SettingsSupport, WriteOutcome};
use dc_core::{Brand, LinkState};
use dc_protocol::model::SPP_UUID;
use dc_protocol::soundcore::frame::{Direction, Frame, encode};
use dc_protocol::soundcore::models::vendor_uuid;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, TransportError, parse};

// observed, second hand: the state of a Life Q30; the file says where it is from.
const Q30: &str = include_str!("../../../dc-protocol/src/soundcore/captures/a3028_05.19.txt");
const OUT_STATE: &str = "08 ee 00 00 00 01 01 0a 00 02";
const NOT_YET: ApiError = ApiError::NotSupported {
    reason: "this device has not been identified yet",
};
const NOT_RECOGNISED: ApiError = ApiError::NotSupported {
    reason: "this device's model is not recognised",
};

/// The recorded state with `code` as the first four digits of the serial number (byte 44).
fn state_naming(code: [u8; 4]) -> String {
    let line = Q30.lines().find_map(|l| l.strip_prefix("< 0101 ")).unwrap();
    let mut body: Vec<u8> = line
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    assert_eq!(body[44..48], *b"3028");
    body[44..48].copy_from_slice(&code);
    let frame = Frame {
        command: 0x0101,
        body,
    };
    encode(Direction::DeviceToHost, &frame)
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn named(answer: Option<[u8; 4]>) -> (RecordedTransport, Arc<Scripted>) {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("Soundcore Life Q30".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let answer = answer.map_or_else(String::new, |code| {
        format!("400 in {}\n", state_naming(code))
    });
    let text = format!("# provenance: observed\n100 out {OUT_STATE}\n{answer}");
    let recorded = RecordedTransport::new(device, parse(&text).unwrap());
    let scripted = Arc::new(Scripted::new(recorded.clone(), 0));
    (recorded, scripted)
}

fn normal() -> Setting {
    Setting::Soundcore(SoundcoreSetting::Ambient(AmbientMode::Normal))
}

/// Nothing of a model is shown.
fn no_model(s: &DeviceSnapshot) {
    assert_eq!((s.model, s.brand, s.class), (None, None, None));
    assert_eq!(s.soundcore, None);
    assert!(s.battery.is_empty() && s.parts.is_empty());
}

/// The device is being checked at 300 ms: connecting, not identified, and it takes no setting.
async fn is_being_checked(h: &Harness) -> DeviceSnapshot {
    h.at(300).await;
    let s = h.devices().first().unwrap().clone();
    assert_eq!(s.link, LinkState::Connecting);
    assert!(!s.identified);
    no_model(&s);
    let ticket = h.manager().set(&s.id, normal());
    assert_eq!(answer(&ticket).await, Err(NOT_YET));
    s
}

/// The device ends as not recognised, with one link and one request in all.
async fn ends_not_recognised(transport: (RecordedTransport, Arc<Scripted>)) {
    let (recorded, scripted) = transport;
    let mut h = start(scripted.clone());
    h.first("listing", |_| true).await;
    is_being_checked(&h).await;
    let s = h.first("the end of the check", |s| s.identified).await;
    no_model(&s);
    assert!(matches!(s.link, LinkState::Connected { .. }));
    let ticket = h.manager().set(&s.id, normal());
    assert_eq!(answer(&ticket).await, Err(NOT_RECOGNISED));
    h.at(120_000).await;
    no_model(h.devices().first().unwrap());
    assert_eq!(scripted.opens().len(), 1);
    assert_eq!(
        scripted.profiles(),
        [LinkProfile::Rfcomm { service: SPP_UUID }]
    );
    // the fixture has the one state request, so another frame would be a mismatch
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// derived-doc: docs/soundcore-id-audit.md, "Models tried by their name" (this and the tests below).
#[tokio::test(start_paused = true)]
async fn a_state_with_another_code_is_not_this_model() {
    ends_not_recognised(named(Some(*b"3027"))).await;
}

#[tokio::test(start_paused = true)]
async fn no_answer_is_not_this_model_and_is_not_asked_again() {
    ends_not_recognised(named(None)).await;
}

#[tokio::test(start_paused = true)]
async fn a_state_with_the_code_makes_it_the_model() {
    let (recorded, scripted) = named(Some(*b"3028"));
    let mut h = start(scripted.clone());
    h.first("listing", |_| true).await;
    is_being_checked(&h).await;
    let s = h.first("the state", |s| s.firmware.value().is_some()).await;
    assert_eq!(s.model, Some("Life Q30 / Q30"));
    assert_eq!(s.brand, Some(Brand::Soundcore));
    assert!(s.identified);
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.firmware.value().map(String::as_str), Some("05.19"));
    let mode = s.soundcore.as_ref().unwrap().ambient.value().unwrap();
    assert_eq!(*mode.shown(), AmbientMode::Transparency);
    h.at(60_000).await;
    assert_eq!(scripted.opens().len(), 1);
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// observed, second hand: dc-protocol captures/a3028_05.24.txt: an owner's Q30, its name and services, its state, the write of the mode and the answer.
// The service it lists ends in 302a and its serial number starts with 3028; the link is opened on the service it lists, and on no other.
#[tokio::test(start_paused = true)]
async fn a_real_q30_is_read_and_changed_on_the_service_it_lists() {
    const REAL: &str = include_str!("../../../dc-protocol/src/soundcore/captures/a3028_05.24.txt");
    let framed = |command, body| {
        let frame = Frame { command, body };
        let bytes = encode(Direction::DeviceToHost, &frame).unwrap();
        let hex: Vec<_> = bytes.iter().map(|b| format!("{b:02x}")).collect();
        hex.join(" ")
    };
    let line = REAL
        .lines()
        .filter_map(|l| l.strip_prefix("< 0101 "))
        .nth(1);
    let mut body: Vec<u8> = line
        .unwrap()
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    let before = framed(0x0101, body.clone());
    body[35..39].copy_from_slice(&[1, 1, 0, 0]);
    let after = framed(0x0101, body);
    let ack = framed(0x0681, Vec::new());
    let text = format!(
        "# provenance: observed\n100 out {OUT_STATE}\n140 in {before}\n1000 out 08 ee 00 00 00 06 81 0e 00 01 01 00 00 8d\n\
         1040 in {ack}\n1250 out {OUT_STATE}\n1300 in {after}\n"
    );
    let service = vendor_uuid([0x30, 0x2a]);
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("soundcore  Q30".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID, service],
        connected: true,
        identity_known: true,
    };
    let recorded = RecordedTransport::new(device, parse(&text).unwrap());
    let scripted = Arc::new(Scripted::new(recorded.clone(), 0));
    let mut h = start(scripted.clone());
    let s = h.first("the state", |s| s.firmware.value().is_some()).await;
    assert_eq!(s.model, Some("Life Q30 / Q30"));
    assert_eq!(s.firmware.value().map(String::as_str), Some("05.24"));
    h.at(1_000).await;
    let setting = Setting::Soundcore(SoundcoreSetting::Ambient(AmbientMode::Transparency));
    let ticket = h.manager().set(&s.id, setting);
    assert_eq!(answer(&ticket).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(scripted.profiles(), [LinkProfile::Rfcomm { service }]);
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// our rule: an open that fails sends nothing, so it is tried again, three times in all
#[tokio::test(start_paused = true)]
async fn a_port_that_never_opens_ends_the_check() {
    let (recorded, scripted) = named(None);
    *scripted.open_error.lock().unwrap() = Some(TransportError::Timeout);
    let mut h = start(scripted.clone());
    h.first("listing", |_| true).await;
    let s = h.first("the end of the check", |s| s.identified).await;
    no_model(&s);
    h.at(120_000).await;
    assert_eq!(scripted.opens().len(), 3);
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
    assert!(!scripted.opening.load(Ordering::SeqCst).gt(&0));
}
