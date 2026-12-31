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

use dc_api::soundcore::{Flag, SoundcoreSetting};
use dc_api::{Setting, SettingsSupport, WriteOutcome};
use dc_protocol::model::{SPP_UUID, Uuid128};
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
    hex(Direction::DeviceToHost, 0x0101, body)
}

fn r50i_vi(listed: Option<Uuid128>, text: &str) -> (RecordedTransport, Arc<Scripted>) {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("soundcore R50i VI".to_owned()),
        modalias: None,
        uuids: std::iter::once(SPP_UUID).chain(listed).collect(),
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

// our rule A1: a state that names another model, an ordinary R50i's, leaves the device unrecognised and sent nothing more.
#[tokio::test(start_paused = true)]
async fn a_state_of_another_model_changes_nothing() {
    let (recorded, scripted) = r50i_vi(None, &format!("140 in {}\n", state(*b"3949", 0)));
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
