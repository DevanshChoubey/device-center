//! An R50i VI, whose service no source names: the one it lists, or the serial port, is asked for the state once, and it is that
//! model only when the state says so.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use dc_api::soundcore::{Flag, SoundcoreSetting};
use dc_api::{ApiError, DeviceSnapshot, Setting, SettingsSupport, WriteOutcome};
use dc_core::{LinkState, Reading};
use dc_protocol::model::{GFPS_UUID, SPP_UUID, Uuid128};
use dc_protocol::soundcore::frame::{Direction, Frame, encode};
use dc_protocol::soundcore::models::vendor_uuid;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, parse};

// observed, second hand: the state of an R50i (A3949); the file says where it is from. There is no recording of an R50i VI: the
// states below are derived from this one (the maker's app reads the A3969 with the A3949's classes, PairFree PROTOCOL.md:642).
const R50I: &str = include_str!("../../../dc-protocol/src/soundcore/captures/a3949_19.43.txt");
const OUT_STATE: &str = "08 ee 00 00 00 01 01 0a 00 02";

fn hex(direction: Direction, command: u16, body: Vec<u8>) -> String {
    encode(direction, &Frame { command, body })
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// derived: the recorded state with `code` as the first digits of the serial number and `gaming` in the gaming mode byte.
fn state(code: [u8; 4], gaming: u8) -> String {
    state_of(code, gaming, 0)
}

/// The same with `more` bytes after it, a length nobody has published.
fn state_of(code: [u8; 4], gaming: u8, more: usize) -> String {
    let line = R50I
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap();
    let mut body: Vec<u8> = line
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    assert_eq!(body[16..20], *b"3949");
    body[16..20].copy_from_slice(&code);
    body[71] = gaming;
    body.resize(body.len() + more, 0);
    hex(Direction::DeviceToHost, 0x0101, body)
}

fn r50i_vi(listed: Option<Uuid128>, text: &str) -> (RecordedTransport, Arc<Scripted>) {
    named(
        "soundcore R50i VI",
        std::iter::once(SPP_UUID).chain(listed).collect(),
        text,
    )
}

fn named(name: &str, uuids: Vec<Uuid128>, text: &str) -> (RecordedTransport, Arc<Scripted>) {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids,
        connected: true,
        identity_known: true,
    };
    let text = format!("# provenance: derived\n100 out {OUT_STATE}\n{text}");
    let recorded = RecordedTransport::new(device, parse(&text).unwrap());
    let scripted = Arc::new(Scripted::new(recorded.clone(), 0));
    (recorded, scripted)
}

fn gaming_on() -> Setting {
    Setting::Soundcore(SoundcoreSetting::Flag(Flag::GamingMode, true))
}

// our rules A1 and A5: a state that names the model makes it the model, and a change counts when the state shows it.
#[tokio::test(start_paused = true)]
async fn an_r50i_vi_is_read_and_changed_once_its_state_names_it() {
    let service = vendor_uuid([0x39, 0x99]);
    let write = hex(Direction::HostToDevice, 0x0187, vec![1]);
    let ack = hex(Direction::DeviceToHost, 0x0187, Vec::new());
    let text = format!(
        "140 in {}\n1000 out {write}\n1040 in {ack}\n1250 out {OUT_STATE}\n1300 in {}\n",
        state(*b"3969", 0),
        state(*b"3969", 1)
    );
    let (recorded, scripted) = r50i_vi(Some(service), &text);
    let mut h = start(scripted.clone());
    let s = h.first("the state", |s| s.firmware.value().is_some()).await;
    assert_eq!(s.model, Some("R50i VI"));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    h.at(1_000).await;
    let ticket = h.manager().set(&s.id, gaming_on());
    assert_eq!(answer(&ticket).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(scripted.profiles(), [LinkProfile::Rfcomm { service }]);
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// our rule A1: a state that names a model of another layout, a P30i's, leaves the device unrecognised and sent nothing more.
#[tokio::test(start_paused = true)]
async fn a_state_of_another_model_changes_nothing() {
    let (recorded, scripted) = r50i_vi(None, &format!("140 in {}\n", state(*b"3959", 0)));
    let mut h = start(scripted.clone());
    h.first("listing", |_| true).await;
    let s = h.first("the end of the check", |s| s.identified).await;
    assert_eq!((s.model, s.brand), (None, None));
    let ticket = h.manager().set(&s.id, gaming_on());
    assert!(answer(&ticket).await.is_err());
    h.at(60_000).await;
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// our rule: a listed service that does not open is left for the serial port.
#[tokio::test(start_paused = true)]
async fn a_service_that_does_not_open_falls_back_to_the_serial_port() {
    let service = vendor_uuid([0x39, 0x99]);
    let (recorded, scripted) = r50i_vi(Some(service), &format!("140 in {}\n", state(*b"3969", 0)));
    *scripted.refused_service.lock().unwrap() = Some(service);
    let mut h = start(scripted.clone());
    let s = h.first("the state", |s| s.firmware.value().is_some()).await;
    assert_eq!(s.model, Some("R50i VI"));
    assert_eq!(
        scripted.profiles(),
        [
            LinkProfile::Rfcomm { service },
            LinkProfile::Rfcomm { service: SPP_UUID }
        ]
    );
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

const SERIAL: LinkProfile = LinkProfile::Rfcomm { service: SPP_UUID };
const FAST_PAIR: LinkProfile = LinkProfile::Rfcomm { service: GFPS_UUID };

fn rfcomm(service: Uuid128) -> LinkProfile {
    LinkProfile::Rfcomm { service }
}

async fn read(h: &mut Harness) -> DeviceSnapshot {
    h.first("the state", |s| s.firmware.value().is_some()).await
}

fn unsupported<T>(reading: &Reading<T>) -> &str {
    match reading {
        Reading::Unsupported { reason } => reason,
        Reading::Value { .. } | Reading::Error(_) => "",
    }
}

// our rule A1: Fast Pair does not keep the state from being asked for first.
#[tokio::test(start_paused = true)]
async fn an_r50i_with_fast_pair_is_asked_for_its_state_first() {
    for (name, model, code) in [
        ("soundcore R50i VI", "R50i VI", *b"3969"),
        ("soundcore R50i", "P20i / P25i / R50i", *b"3949"),
    ] {
        let text = format!("140 in {}\n", state(code, 0));
        let (recorded, scripted) = named(name, vec![SPP_UUID, GFPS_UUID], &text);
        let mut h = start(scripted.clone());
        assert_eq!(read(&mut h).await.model, Some(model));
        assert_eq!(scripted.profiles(), [SERIAL]);
        assert_eq!(recorded.mismatches(), Vec::<String>::new());
    }
}

// our rule: nothing is lost against reading it over Fast Pair alone: no answer, a port that does not open, or another model.
#[tokio::test(start_paused = true)]
async fn an_r50i_that_does_not_name_itself_is_left_to_fast_pair() {
    for case in ["silent", "refused", "another model"] {
        let text = if case == "another model" {
            format!("140 in {}\n", state(*b"3959", 0))
        } else {
            String::new()
        };
        let (_, scripted) = r50i_vi_with_fast_pair(&text);
        match case {
            "silent" => scripted.silent_opens.store(1, Ordering::SeqCst),
            "refused" => *scripted.refused_service.lock().unwrap() = Some(SPP_UUID),
            _ => {}
        }
        let mut h = start(scripted.clone());
        let s = h
            .first("fast pair", |s| {
                s.gfps.is_some() && matches!(s.link, LinkState::Connected { .. })
            })
            .await;
        assert_eq!(
            (s.model, s.brand),
            (Some("Fast Pair device"), None),
            "{case}"
        );
        let why = unsupported(&s.equalizer).contains("another model");
        assert_eq!(why, case == "another model", "{case}: {:?}", s.equalizer);
        let answer = answer(&h.manager().set(&s.id, gaming_on())).await;
        let unrecognised = ApiError::NotSupported {
            reason: "this device's model is not recognised",
        };
        assert_ne!(answer, Err(unrecognised), "{case}");
        h.at(120_000).await;
        assert_eq!(scripted.profiles(), [SERIAL, FAST_PAIR], "{case}");
    }
}

fn r50i_vi_with_fast_pair(text: &str) -> (RecordedTransport, Arc<Scripted>) {
    named("soundcore R50i VI", vec![SPP_UUID, GFPS_UUID], text)
}

// our rule: a service that opens and says nothing, or closes, is left for the serial port, once.
#[tokio::test(start_paused = true)]
async fn a_silent_or_closing_service_is_left_for_the_serial_port() {
    let service = vendor_uuid([0x39, 0x99]);
    for closes in [false, true] {
        let text = format!("140 in {}\n", state(*b"3969", 0));
        let (recorded, scripted) = r50i_vi(Some(service), &text);
        scripted.silent_opens.store(1, Ordering::SeqCst);
        let mut h = start(scripted.clone());
        h.first("listing", |_| true).await;
        h.at(300).await;
        if closes {
            scripted.silent_links.lock().unwrap().clear();
        }
        assert_eq!(read(&mut h).await.model, Some("R50i VI"), "{closes}");
        assert_eq!(scripted.profiles(), [rfcomm(service), SERIAL], "{closes}");
        assert_eq!(recorded.mismatches(), Vec::<String>::new());
    }
}

// our rule: one try each, and no loop.
#[tokio::test(start_paused = true)]
async fn two_silent_links_end_the_check() {
    let service = vendor_uuid([0x39, 0x99]);
    let (_, scripted) = r50i_vi(Some(service), "");
    scripted.silent_opens.store(9, Ordering::SeqCst);
    let mut h = start(scripted.clone());
    h.first("listing", |_| true).await;
    let s = h.first("the end of the check", |s| s.identified).await;
    assert_eq!(s.model, None);
    h.at(600_000).await;
    assert_eq!(scripted.profiles(), [rfcomm(service), SERIAL]);
}

// our rules A1 and H2: the service is one that a known model has; the serial number in the state picks the row, and a change is
// made only with the row it picked.
#[tokio::test(start_paused = true)]
async fn the_state_picks_the_row_behind_a_shared_service() {
    for service in [[0x39, 0x4b], [0x39, 0x4a], [0x39, 0x49], [0x39, 0x48]] {
        for (code, model) in [
            (*b"3969", "R50i VI"),
            (*b"3949", "P20i / P25i / R50i"),
            (*b"3948", "R50i VI"),
        ] {
            let text = format!("140 in {}\n", state(code, 0));
            let (recorded, scripted) = r50i_vi(Some(vendor_uuid(service)), &text);
            let mut h = start(scripted.clone());
            assert_eq!(read(&mut h).await.model, Some(model));
            assert_eq!(recorded.mismatches(), Vec::<String>::new());
        }
    }
    let text = format!("140 in {}\n", state(*b"3959", 0));
    let (recorded, scripted) = r50i_vi(Some(vendor_uuid([0x39, 0x4b])), &text);
    let mut h = start(scripted.clone());
    h.first("listing", |_| true).await;
    h.at(120_000).await;
    let s = h.devices().first().unwrap().clone();
    assert_eq!(s.model, None);
    assert!(unsupported(&s.firmware).contains("another model"));
    assert!(answer(&h.manager().set(&s.id, gaming_on())).await.is_err());
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// our rule H2: without the R50i VI's name, a serial number of 3948 is an A20i, as it was.
#[tokio::test(start_paused = true)]
async fn an_a20i_keeps_its_row() {
    let text = format!("140 in {}\n", state(*b"3948", 0));
    let service = vendor_uuid([0x39, 0x48]);
    let (recorded, scripted) = named("soundcore A20i", vec![SPP_UUID, service], &text);
    let mut h = start(scripted.clone());
    assert_eq!(read(&mut h).await.model, Some("A20i"));
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// our rule A1: a state of another length is not read. One whose serial number names the model says so with the model; one
// that names nothing says so too. Nothing is changed.
#[tokio::test(start_paused = true)]
async fn a_state_of_another_length_is_said_and_not_changed() {
    for (code, model) in [(*b"3969", Some("R50i VI")), (*b"9999", None)] {
        let text = format!("140 in {}\n", state_of(code, 0, 3));
        let (recorded, scripted) = r50i_vi(None, &text);
        let mut h = start(scripted.clone());
        h.first("listing", |_| true).await;
        h.at(120_000).await;
        let s = h.devices().first().unwrap().clone();
        assert_eq!(s.model, model);
        let why = unsupported(&s.firmware);
        assert!(
            why.contains("layout") && why.contains("91 bytes"),
            "{why:?}"
        );
        assert!(answer(&h.manager().set(&s.id, gaming_on())).await.is_err());
        assert_eq!(recorded.mismatches(), Vec::<String>::new());
    }
}

// our rule: the row that the state picked is kept when the link drops and is opened again.
#[tokio::test(start_paused = true)]
async fn the_row_the_state_picked_is_kept_on_a_new_link() {
    let line = state(*b"3949", 0);
    let (recorded, scripted) = r50i_vi(None, &format!("140 in {line}\n"));
    // the first link is driven by hand, so that it can be dropped
    scripted.silent_opens.store(1, Ordering::SeqCst);
    let mut h = start(scripted.clone());
    h.first("listing", |_| true).await;
    h.at(300).await;
    let bytes: Vec<u8> = line
        .split(' ')
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    let to_host = scripted.silent_links.lock().unwrap()[0].tx.clone();
    to_host.send(bytes).await.unwrap();
    assert_eq!(read(&mut h).await.model, Some("P20i / P25i / R50i"));
    drop(to_host);
    scripted.silent_links.lock().unwrap().clear();
    h.at(60_000).await;
    let s = h.devices().first().unwrap().clone();
    assert_eq!(s.model, Some("P20i / P25i / R50i"));
    assert!(s.firmware.value().is_some(), "{:?}", s.firmware);
    assert_eq!(scripted.profiles(), [SERIAL, SERIAL]);
    assert_eq!(recorded.mismatches(), Vec::<String>::new());
}

// our rule: with no serial port in the list, the one unknown service is tried, and the serial port is not: with Fast Pair that
// is what is left.
#[tokio::test(start_paused = true)]
async fn without_the_serial_port_only_the_listed_service_is_tried() {
    let service = vendor_uuid([0x39, 0x99]);
    let text = format!("140 in {}\n", state(*b"3969", 0));
    let (recorded, scripted) = named("soundcore R50i VI", vec![service], &text);
    let mut h = start(scripted.clone());
    assert_eq!(read(&mut h).await.model, Some("R50i VI"));
    assert_eq!(scripted.profiles(), [rfcomm(service)]);
    assert_eq!(recorded.mismatches(), Vec::<String>::new());

    for (uuids, tried) in [
        (vec![service], vec![rfcomm(service)]),
        (vec![service, GFPS_UUID], vec![rfcomm(service), FAST_PAIR]),
    ] {
        let (_, scripted) = named("soundcore R50i VI", uuids, "");
        scripted.silent_opens.store(1, Ordering::SeqCst);
        let mut h = start(scripted.clone());
        h.first("listing", |_| true).await;
        h.at(600_000).await;
        let s = h.devices().first().unwrap().clone();
        assert!(s.identified);
        assert_eq!(s.brand, None);
        assert_eq!(scripted.profiles(), tried);
    }
}
