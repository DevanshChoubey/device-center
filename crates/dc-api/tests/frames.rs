//! Frame tap and recordings (`dcx --trace-frames`, `dcx record`), and the replay header that
//! `dcx --replay` reads, on tokio's paused clock.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_api::frames::{
    FILL_IN, FrameDirection, FrameRecord, FrameSink, PROTOCOL_V2, RECORDING_ADDRESS,
    RECORDING_NAME, RecordedFrom, recording_header, recording_header_with, recording_line,
    with_unmasked_warning,
};
use dc_api::testing::{self, ReplayError, ReplayOptions, ReplayTransport};
use dc_api::{DeviceManager, DeviceSnapshot, ManagerConfig, Repaint};
use dc_core::{Clock, LinkState, ReadError, Reading, Timestamp};
use dc_transport::{Dir, parse};
use tokio::runtime::Handle;
use tokio::time::{Instant, timeout};

const INIT: &str = include_str!("fixtures/xm4_init_derived.txt");
const HOSTS_INIT: &str = include_str!("fixtures/xm4_settings_hosts_derived.txt");

fn start(transport: ReplayTransport, config: ManagerConfig) -> DeviceManager {
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let repaint: Repaint = Arc::new(|| {});
    testing::start_on(&Handle::current(), transport, clock, repaint, config)
}

async fn first(
    manager: &DeviceManager,
    condition: impl Fn(&DeviceSnapshot) -> bool,
) -> DeviceSnapshot {
    let mut events = manager.subscribe();
    timeout(Duration::from_secs(600), async {
        loop {
            if let Some(s) = manager.devices().into_iter().next().filter(&condition) {
                return s;
            }
            events.recv().await.unwrap();
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out: {:?}", manager.devices()))
}

fn init_done(s: &DeviceSnapshot) -> bool {
    // The last reading of the init exchange (the settings reads follow the noise control).
    matches!(s.paired_hosts, Reading::Value { .. })
}

fn collecting() -> (FrameSink, Arc<Mutex<Vec<FrameRecord>>>) {
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink = FrameSink::new(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    (sink, records)
}

/// The fixture's chunks as (direction, bytes): what a tap of a replay of it must see.
fn chunks(text: &str) -> Vec<(FrameDirection, Vec<u8>)> {
    parse(text)
        .unwrap()
        .lines
        .into_iter()
        .map(|l| {
            let dir = match l.dir {
                Dir::In => FrameDirection::FromDevice,
                Dir::Out => FrameDirection::ToDevice,
            };
            (dir, l.bytes)
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn tap_sees_every_chunk_in_both_directions() {
    let (sink, records) = collecting();
    let config = ManagerConfig {
        frames: Some(sink),
        ..ManagerConfig::new([7; 32])
    };
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let manager = start(transport, config);
    let s = first(&manager, init_done).await;
    let seen = records.lock().unwrap().clone();
    // derived-upstream: every chunk of xm4_init_derived.txt, in file order (lockstep replay
    // delivers and expects them in that order), nothing else
    let got: Vec<(FrameDirection, Vec<u8>)> = seen
        .iter()
        .map(|r| (r.direction, r.bytes.clone()))
        .collect();
    assert_eq!(got, chunks(INIT));
    assert!(seen.iter().all(|r| r.device == s.id && r.link == 1));
    // Paused clock: each chunk is recorded at its fixture time.
    let times: Vec<u64> = seen.iter().map(|r| r.at_ms).collect();
    let fixture_times: Vec<u64> = parse(INIT).unwrap().lines.iter().map(|l| l.at_ms).collect();
    assert_eq!(times, fixture_times);
}

#[tokio::test(start_paused = true)]
async fn tapped_link_still_closes_on_shutdown() {
    let (sink, _records) = collecting();
    let config = ManagerConfig {
        frames: Some(sink),
        ..ManagerConfig::new([7; 32])
    };
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let manager = start(transport, config);
    first(&manager, init_done).await;
    let ticket = manager.shutdown();
    timeout(Duration::from_secs(60), async {
        while ticket.poll().is_none() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(ticket.poll(), Some(Ok(())));
}

#[tokio::test(start_paused = true)]
async fn recording_replays_as_the_exchange_it_recorded() {
    let (sink, records) = collecting();
    let config = ManagerConfig {
        frames: Some(sink),
        ..ManagerConfig::new([7; 32])
    };
    let manager = start(
        testing::recorded(INIT, ReplayOptions::default()).unwrap(),
        config,
    );
    let s = first(&manager, init_done).await;
    let mut text = recording_header(s.model, RecordedFrom::Device);
    for record in records.lock().unwrap().iter() {
        text.push_str(&recording_line(record));
    }
    let fixture = parse(&text).unwrap();
    assert_eq!(fixture.header_value("provenance"), Some("observed"));
    assert_eq!(fixture.header_value("model"), Some("WH-1000XM4"));
    assert_eq!(fixture.header_value("address"), Some(RECORDING_ADDRESS));
    assert_eq!(fixture.header_value("name"), Some(RECORDING_NAME));
    for key in ["firmware", "os", "date"] {
        assert_eq!(fixture.header_value(key), Some(FILL_IN), "{key}");
    }
    assert_eq!(chunks(&text), chunks(INIT));

    // The recording replays: the same init, read from it.
    let replay = start(
        testing::recorded(&text, ReplayOptions::default()).unwrap(),
        ManagerConfig::new([7; 32]),
    );
    let again = first(&replay, init_done).await;
    assert_eq!(again.battery, s.battery);
    assert_eq!(again.listening, s.listening);
    assert_eq!(again.firmware, s.firmware);
}

// our rule A6 (specified behaviour): a recording of a replay is never observed
#[test]
fn a_recording_of_a_replay_is_pending_not_observed() {
    let fixture = parse(&recording_header(Some("WH-1000XM4"), RecordedFrom::Replay)).unwrap();
    assert_eq!(fixture.header_value("provenance"), Some("pending"));
    assert!(
        fixture
            .header_value("recorded-from")
            .is_some_and(|v| v.starts_with("replay")),
        "{fixture:?}"
    );
    assert_eq!(fixture.header_value("address"), Some(RECORDING_ADDRESS));
}

#[test]
fn recording_without_a_model_has_no_model_header() {
    let fixture = parse(&recording_header(None, RecordedFrom::Device)).unwrap();
    assert_eq!(fixture.header_value("model"), None);
    assert_eq!(fixture.header_value("address"), Some(RECORDING_ADDRESS));
}

#[test]
fn recording_line_is_a_fixture_line() {
    let record = FrameRecord {
        device: dc_core::DeviceId::from_bytes([1; 16]),
        link: 1,
        at_ms: 120,
        direction: FrameDirection::ToDevice,
        bytes: vec![0x3e, 0x0c, 0x3c],
        masked: 0,
        unmasked: 0,
    };
    assert_eq!(recording_line(&record), "120 out 3e 0c 3c\n");
    let record = FrameRecord {
        direction: FrameDirection::FromDevice,
        ..record
    };
    assert_eq!(recording_line(&record), "120 in 3e 0c 3c\n");
}

#[test]
fn frame_sinks_compare_by_identity() {
    let (a, _) = collecting();
    let (b, _) = collecting();
    assert_eq!(a, a.clone());
    assert_ne!(a, b);
    let config = ManagerConfig {
        frames: Some(a),
        ..ManagerConfig::new([7; 32])
    };
    assert!(format!("{config:?}").contains("frames: Some"));
}

#[tokio::test(start_paused = true)]
async fn replay_header_busy_makes_every_open_busy() {
    // A header-only fixture: `dcx --replay` cannot pass ReplayOptions, so the fixture says it.
    let text = INIT.replace(
        "# model: WH-1000XM4\n",
        "# model: WH-1000XM4\n# replay: busy\n",
    );
    assert_ne!(text, INIT);
    let manager = start(
        testing::recorded(&text, ReplayOptions::default()).unwrap(),
        ManagerConfig::new([7; 32]),
    );
    let s = first(&manager, |s| {
        s.firmware == Reading::Error(ReadError::ControlChannelBusy)
    })
    .await;
    assert!(matches!(s.link, LinkState::Connected { .. }));

    let bad = INIT.replace(
        "# model: WH-1000XM4\n",
        "# model: WH-1000XM4\n# replay: sideways\n",
    );
    assert_eq!(
        testing::recorded(&bad, ReplayOptions::default()).err(),
        Some(ReplayError::BadReplayOption("sideways".to_owned()))
    );
}

/// A Sony v1 frame by the upstream algorithm (sonySocketBase.js `_encodeSonyMessage`, c7d169b),
/// transcribed here rather than taken from our encoder.
fn sony_frame(kind: u8, seq: u8, payload: &[u8]) -> Vec<u8> {
    let mut body = vec![kind, seq];
    body.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
    body.extend_from_slice(payload);
    let sum = body.iter().fold(0u8, |s, &b| s.wrapping_add(b));
    body.push(sum);
    let mut out = vec![0x3e];
    for b in body {
        if (0x3c..=0x3e).contains(&b) {
            out.extend([0x3d, b & 0xef]);
        } else {
            out.push(b);
        }
    }
    out.push(0x3c);
    out
}

/// derived-upstream: sonySocketV1.js `_parseDeviceList` (:724-790), `PERI_NTFY_PARAM` (0x39,
/// sonyConfig.js PTV1T2) in `handleMessageType2` (:915-920), commit
/// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: one paired host, fictional address and name.
fn device_list_payload(mac: &[u8], name: &[u8]) -> Vec<u8> {
    let mut p = vec![0x39, 0x01, 0x01];
    p.extend_from_slice(mac);
    p.push(0x01);
    p.push(u8::try_from(name.len()).unwrap());
    p.extend_from_slice(name);
    p.push(0x01);
    p
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[tokio::test(start_paused = true)]
async fn a_masked_sink_gets_paired_hosts_masked_and_frames_still_valid() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let config = ManagerConfig {
        frames: Some(sink),
        ..ManagerConfig::new([7; 32])
    };
    let list = sony_frame(
        0x0e,
        0x00,
        &device_list_payload(b"02:00:00:AB:CD:EF", b"Pixel Phone"),
    );
    // Our ACK of the device's seq-0 command: seq 1, empty payload (as in INIT).
    let text = format!(
        "{INIT}200 in {}\n200 out 3e 01 01 00 00 00 00 02 3c\n",
        hex(&list)
    );
    let transport = testing::recorded(&text, ReplayOptions::default()).unwrap();
    let manager = start(transport, config);
    first(&manager, init_done).await;
    // The ACK going out shows the session decoded the (unmasked) frame it was handed.
    timeout(Duration::from_secs(60), async {
        while records.lock().unwrap().len() < chunks(&text).len() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let seen = records.lock().unwrap().clone();
    let got: Vec<(FrameDirection, Vec<u8>)> = seen
        .iter()
        .map(|r| (r.direction, r.bytes.clone()))
        .collect();
    let mut want = chunks(&text);
    let masked = sony_frame(
        0x0e,
        0x00,
        &device_list_payload(b"02:00:00:00:00:02", b"***********"),
    );
    if let Some(last_in) = want
        .iter_mut()
        .rev()
        .find(|(d, _)| *d == FrameDirection::FromDevice)
    {
        last_in.1 = masked;
    }
    assert_eq!(got, want);
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 2);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_masked_sink_masks_the_0x37_host_list_of_the_init_stream() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let config = ManagerConfig {
        frames: Some(sink),
        ..ManagerConfig::new([7; 32])
    };
    let transport = testing::recorded(HOSTS_INIT, ReplayOptions::default()).unwrap();
    let manager = start(transport, config);
    first(&manager, init_done).await;
    timeout(Duration::from_secs(60), async {
        while records.lock().unwrap().len() < chunks(HOSTS_INIT).len() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let seen = records.lock().unwrap().clone();
    // Derived by hand from the fixture: the only frame holding addresses or names is the one
    // `37 01 02` reply (260 in), two hosts, each with one 17-byte address and one name
    // ("Test Laptop", "Test Phone"): 2 + 2 = 4 masked. No other frame holds a 17-byte address,
    // and the sink has no names to match; nothing is left unmasked.
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 4);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
    let all: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    let lower = all.to_ascii_lowercase();
    for needle in [
        "02:00:00:aa:00:01",
        "02:00:00:aa:00:02",
        "test laptop",
        "test phone",
    ] {
        assert!(
            !lower.windows(needle.len()).any(|w| w == needle.as_bytes()),
            "{needle} survived masking"
        );
    }
    // Every masked chunk is still a valid frame (length, checksum, escaping).
    let mut parser = dc_protocol::sony::frame::Decoder::new();
    for r in &seen {
        let frames_out = parser.push(&r.bytes);
        assert!(frames_out.iter().all(Result::is_ok), "{frames_out:?}");
        assert_eq!(frames_out.len(), 1, "one frame per chunk");
    }
}

#[test]
fn an_unmasked_warning_goes_after_the_header_and_still_parses() {
    let text = format!(
        "{}0 out 3e 0c 3c\n",
        recording_header(Some("WH-1000XM4"), RecordedFrom::Device)
    );
    assert_eq!(with_unmasked_warning(&text, 0), text);
    let warned = with_unmasked_warning(&text, 2);
    let fixture = parse(&warned).unwrap();
    let warning = fixture.header_value("warning").unwrap();
    assert!(warning.starts_with("2 Bluetooth address"), "{warning}");
    assert_eq!(fixture.lines.len(), 1);
    assert!(warned.ends_with("0 out 3e 0c 3c\n"), "{warned}");
}

#[test]
fn the_recording_note_claims_only_what_is_masked() {
    let fixture = parse(&recording_header(None, RecordedFrom::Device)).unwrap();
    let note = fixture.header_value("note").unwrap();
    assert!(note.contains("header address and name replaced"), "{note}");
    assert!(
        note.contains("inside decoded Sony and Galaxy frames"),
        "{note}"
    );
    assert!(note.contains("not masked"), "{note}");
}

/// A transport with one paired device whose link delivers `incoming` as one chunk and then ends.
struct OneChunk {
    device: dc_transport::PairedDevice,
    incoming: Vec<u8>,
}

impl dc_transport::Transport for OneChunk {
    fn paired_devices(
        &self,
    ) -> dc_transport::BoxFuture<
        '_,
        Result<Vec<dc_transport::PairedDevice>, dc_transport::TransportError>,
    > {
        Box::pin(async move { Ok(vec![self.device.clone()]) })
    }

    fn open(
        &self,
        _addr: dc_transport::BtAddr,
        _profile: dc_transport::LinkProfile,
    ) -> dc_transport::BoxFuture<'_, Result<dc_transport::Link, dc_transport::TransportError>> {
        Box::pin(async move {
            let (in_tx, in_rx) = tokio::sync::mpsc::channel(4);
            let (out_tx, _out_rx) = tokio::sync::mpsc::channel(4);
            in_tx.send(self.incoming.clone()).await.unwrap();
            Ok(dc_transport::Link {
                rx: in_rx,
                tx: out_tx,
            })
        })
    }

    fn forget(
        &self,
        _addr: dc_transport::BtAddr,
    ) -> dc_transport::BoxFuture<'_, Result<(), dc_transport::TransportError>> {
        Box::pin(async { Err(dc_transport::TransportError::NotPaired) })
    }

    fn events(&self) -> tokio::sync::mpsc::Receiver<dc_transport::TransportEvent> {
        tokio::sync::mpsc::channel(1).1
    }
}

// derived-upstream: galaxyBudsSocket.js _parseCradleSerial :241-247 and _encode, c7d169b: a
// cradle serial frame (fictional serial), and the same frame with its payload masked to `*`, both computed by hand from the algorithm
// (independent script). The device advertises MEP + SPP + the colour-id UUID
// `d908aab5-7a90-4cbe-8641-86a553db012a` (galaxyBudsConfig.js:80 prefix, id 0x012A, Buds Pro),
// c7d169b.
#[tokio::test(start_paused = true)]
async fn galaxy_link_on_spp_uses_the_galaxy_scrubber() {
    use dc_protocol::model::{GALAXY_MEP_UUID, SPP_UUID, Uuid128};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let cradle: Vec<u8> = vec![
        0xfd, 0x17, 0x00, 0xcd, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x52, 0x31, 0x39, 0x30, 0x41, 0x42,
        0x43, 0x44, 0x45, 0x46, 0x47, 0x38, 0xe5, 0xdd,
    ];
    let mut masked = vec![0xfd, 0x17, 0x00, 0xcd];
    masked.extend([0x2a; 20]);
    masked.extend([0xd2, 0x68, 0xdd]);
    let id_uuid = Uuid128([
        0xd9, 0x08, 0xaa, 0xb5, 0x7a, 0x90, 0x4c, 0xbe, 0x86, 0x41, 0x86, 0xa5, 0x53, 0xdb, 0x01,
        0x2a,
    ]);
    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x09]);
    let device = PairedDevice {
        addr,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![GALAXY_MEP_UUID, SPP_UUID, id_uuid],
        connected: true,
        identity_known: true,
    };
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: cradle,
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service: SPP_UUID })
        .await
        .unwrap();
    // The link ends after its one chunk; draining it lets the tap finish.
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, masked);
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
}

// derived-upstream: soundcoreSocket.js _handleState :133-171 and the Liberty-4-NC.js serial offset
// 16..32, c7d169b: the fixture state frame (fictional serial `3947FICTION00001`) and the same frame
// with the serial masked to `*`, the checksum recomputed by an independent script. The device
// advertises SPP and the Liberty 4 NC vendor UUID `0cf12d31-fac3-4553-bd80-d6832e7b3947`.
#[tokio::test(start_paused = true)]
async fn soundcore_link_uses_the_soundcore_scrubber() {
    use dc_protocol::model::{SPP_UUID, Uuid128};
    use dc_protocol::soundcore::models::vendor_uuid;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let hex = |s: &str| -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    };
    let state = hex(
        "09 ff 00 00 01 01 01 a9 00 00 01 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 33 39 34 37 46 49 43 54 49 4f 4e 30 30 30 30 31 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 d5",
    );
    let masked = hex(
        "09 ff 00 00 01 01 01 a9 00 00 01 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff ff 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 a0",
    );
    let profile: Uuid128 = vendor_uuid([0x39, 0x47]);
    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x09]);
    let device = PairedDevice {
        addr,
        name: Some("Soundcore Liberty 4 NC".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID, profile],
        connected: true,
        identity_known: true,
    };
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: state,
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service: profile })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, masked);
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
}

// derived-upstream: boseBudsSocket.js _encodeBose :104-114 (header fn hi, fn lo, operator, len),
// _parseAllBTDevices :1098-1123 (a count byte then 6-byte addresses), c7d169b, computed by hand:
// a battery status (`02 02`, 75 %, kept) and a paired-device list (`04 04`, payload zeroed). The
// device advertises the Bose and SPP UUIDs and the modalias of product 4072 (fictional address).
#[tokio::test(start_paused = true)]
async fn bose_link_uses_the_bose_scrubber() {
    use dc_protocol::model::{BOSE_UUID, SPP_UUID};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let battery = [0x02, 0x02, 0x03, 0x04, 0x4b, 0, 0, 0];
    let list = [0x04, 0x04, 0x03, 0x07, 0x01, 0x02, 0, 0, 0xaa, 0, 0x01];
    let mut masked = battery.to_vec();
    masked.extend([0x04, 0x04, 0x03, 0x07]);
    masked.extend([0; 7]);
    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0b]);
    let device = PairedDevice {
        addr,
        name: Some("Pocket Buds".to_owned()),
        modalias: Some("bluetooth:v009Ep4072d0100".to_owned()),
        uuids: vec![BOSE_UUID, SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [battery.to_vec(), list.to_vec()].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service: SPP_UUID })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, masked);
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
}

// rule D7: the A100 connects on the serial port UUID, so its name and services pick the scrubber. An
// unknown message (here with text) is zeroed; the other scrubbers would keep or drop it.
#[tokio::test(start_paused = true)]
async fn a100_link_uses_its_own_scrubber() {
    use dc_protocol::cambridge::models::QUALCOMM_UUIDS;
    use dc_protocol::model::SPP_UUID;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0c]);
    let device = PairedDevice {
        addr,
        name: Some("Melomania A100".to_owned()),
        modalias: None,
        uuids: [&[SPP_UUID][..], &QUALCOMM_UUIDS].concat(),
        connected: true,
        identity_known: true,
    };
    let head = [0xff, 3, 0, 2, 0x0b, 0x9e, 1, 5];
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&head[..], b"S1"].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service: SPP_UUID })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, [&head[..], &[0, 0]].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
}

// rule D7: a Xiaomi link is known by its service and gets its own scrubber. The name in a target
// info reply (frame 293 of thetriu/OpenXia docs/auth-validation-results.md:380-392, derived-doc)
// is zeroed and the firmware, ids and batteries the app reads pass.
#[tokio::test(start_paused = true)]
async fn xiaomi_link_uses_its_own_scrubber() {
    use dc_protocol::xiaomi::models::XIAOMI_UUID;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0d]);
    let device = PairedDevice {
        addr,
        name: None,
        modalias: None,
        uuids: vec![XIAOMI_UUID],
        connected: true,
        identity_known: true,
    };
    let head = [
        0xfe, 0xdc, 0xba, 0x04, 0x02, 0x00, 0x36, 0x00, 0x02, 0x12, 0x00,
    ];
    let tail = [
        0x05, 0x01, 0x20, 0x22, 0x20, 0x22, 0x02, 0x02, 0x0a, 0x05, 0x03, 0x27, 0x17, 0x50, 0x9b,
        0x02, 0x04, 0x01, 0x02, 0x05, 0x00, 0x03, 0x06, 0x02, 0x02, 0x04, 0x07, 0xe4, 0xff, 0x64,
        0x02, 0x0d, 0x01, 0xef,
    ];
    let name = b"Redmi Buds 6 Play";
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&head[..], name, &tail].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let service = XIAOMI_UUID;
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    // Every attribute the app does not read is zeroed: the name, and kinds 02, 04, 05, 06, 0D.
    let mut masked_tail = tail;
    for at in [8, 17, 20, 23, 24, 32] {
        masked_tail[at] = 0;
    }
    assert_eq!(bytes, [&head[..], &[0; 17], &masked_tail].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
}

// rule D7: a Sennheiser link is known by its service and gets its own scrubber. The name of a
// paired phone (`1501`) is zeroed; the model id and battery the app reads pass.
#[tokio::test(start_paused = true)]
async fn sennheiser_link_uses_its_own_scrubber() {
    use dc_protocol::sennheiser::models::SENNHEISER_UUID;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0e]);
    let device = PairedDevice {
        addr,
        name: Some("MOMENTUM 4".to_owned()),
        modalias: None,
        uuids: vec![SENNHEISER_UUID],
        connected: true,
        identity_known: true,
    };
    let mut kept = vec![0xff, 3, 0, 6, 0x04, 0x95, 0x13, 0x06];
    kept.extend(b"M4AEBT");
    kept.extend([0xff, 3, 0, 1, 0x04, 0x95, 0x07, 0x03, 0x5a]);
    let phone = [0xff, 3, 0, 5, 0x04, 0x95, 0x15, 0x01];
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&kept[..], &phone, b"Alice"].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let service = SENNHEISER_UUID;
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, [&kept[..], &phone, &[0; 5]].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
}

// rule D7: a vivo link is known by its service and gets its own scrubber. The list of paired devices
// (`8249`) is zeroed; the battery the app reads passes.
#[tokio::test(start_paused = true)]
async fn vivo_link_uses_its_own_scrubber() {
    use dc_protocol::vivo::models::VIVO_UUID;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x10]);
    let device = PairedDevice {
        addr,
        name: Some("vivo TWS 4".to_owned()),
        modalias: None,
        uuids: vec![VIVO_UUID],
        connected: true,
        identity_known: true,
    };
    let battery = [0xff, 3, 0, 5, 0, 0x1b, 0x82, 7, 0, 0x64, 0x5f, 0xff, 0];
    let paired = [0xff, 3, 0, 5, 0, 0x1b, 0x82, 0x49];
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&battery[..], &paired, b"Alice"].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let service = VIVO_UUID;
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, [&battery[..], &paired, &[0; 5]].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
}

// rule D7: an L2CAP link is an AirPods one and gets its own scrubber, packet by packet. The device
// info packet (`1D`: name and serial numbers) keeps only its header.
#[tokio::test(start_paused = true)]
async fn an_airpods_link_uses_its_own_scrubber() {
    use dc_protocol::airpods::models::{AAP_PSM, AIRPODS_UUID};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0f]);
    let device = PairedDevice {
        addr,
        name: Some("AirPods Pro".to_owned()),
        modalias: Some("bluetooth:v004Cp2014d0000".to_owned()),
        uuids: vec![AIRPODS_UUID],
        connected: true,
        identity_known: true,
    };
    let header = [0x04, 0, 0x04, 0, 0x1d, 0];
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&header[..], b"Alice\0SN123\0"].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let mut link = tapped
        .open(addr, LinkProfile::L2cap { psm: AAP_PSM })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, [&header[..], &[0; 12]].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
}

// rule D7: a microphone packet (type `58`) is never printed whole, neither by `dcx --trace-frames` (the plain
// sink) nor in a recording, while the session still gets it as it came. Synthetic, `A5` stands for sound;
// the header is derived-doc: librepods-org/librepods pull request 655, commit
// 99b0e580a93f2a26647f89816895ca1e5f70a3ec, `linux-rust/src/bluetooth/aacp_audio.rs:4-20`, read 2026-12-22.
#[tokio::test(start_paused = true)]
async fn no_sink_ever_sees_microphone_sound() {
    use dc_protocol::airpods::models::{AAP_PSM, AIRPODS_UUID};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};
    type Make = fn(Box<dyn Fn(&FrameRecord) + Send + Sync>) -> FrameSink;

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0f]);
    let header = [0x04, 0, 0x04, 0, 0x58, 0, 0x01, 0];
    let packet = [&header[..], &[0xa5; 90]].concat();
    for make in [(|f| FrameSink::new(f)) as Make, |f| FrameSink::masked(f)] {
        let inner: ReplayTransport = Arc::new(OneChunk {
            device: PairedDevice {
                addr,
                name: Some("AirPods Pro".to_owned()),
                modalias: Some("bluetooth:v004Cp2014d0000".to_owned()),
                uuids: vec![AIRPODS_UUID],
                connected: true,
                identity_known: true,
            },
            incoming: packet.clone(),
        });
        let records = Arc::new(Mutex::new(Vec::new()));
        let sink_records = Arc::clone(&records);
        let sink = make(Box::new(move |r| {
            sink_records.lock().unwrap().push(r.clone());
        }));
        let tapped = testing::tapped(inner, sink, [7; 32]);
        let mut link = tapped
            .open(addr, LinkProfile::L2cap { psm: AAP_PSM })
            .await
            .unwrap();
        assert_eq!(link.rx.recv().await, Some(packet.clone()));
        while link.rx.recv().await.is_some() {}
        tokio::time::sleep(Duration::from_millis(10)).await;
        let seen = records.lock().unwrap().clone();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].bytes, [&header[..], &[0; 90]].concat());
        assert_eq!(seen[0].masked, 1);
        assert!(!recording_line(&seen[0]).contains("a5"));
    }
}

/// A transport whose paired list can change between listings; its link delivers `incoming`.
struct Relisted {
    device: Mutex<dc_transport::PairedDevice>,
    incoming: Vec<u8>,
}

impl dc_transport::Transport for Relisted {
    fn paired_devices(
        &self,
    ) -> dc_transport::BoxFuture<
        '_,
        Result<Vec<dc_transport::PairedDevice>, dc_transport::TransportError>,
    > {
        Box::pin(async move { Ok(vec![self.device.lock().unwrap().clone()]) })
    }

    fn open(
        &self,
        _addr: dc_transport::BtAddr,
        _profile: dc_transport::LinkProfile,
    ) -> dc_transport::BoxFuture<'_, Result<dc_transport::Link, dc_transport::TransportError>> {
        Box::pin(async move {
            let (in_tx, in_rx) = tokio::sync::mpsc::channel(4);
            let (out_tx, _out_rx) = tokio::sync::mpsc::channel(4);
            in_tx.send(self.incoming.clone()).await.unwrap();
            Ok(dc_transport::Link {
                rx: in_rx,
                tx: out_tx,
            })
        })
    }

    fn forget(
        &self,
        _addr: dc_transport::BtAddr,
    ) -> dc_transport::BoxFuture<'_, Result<(), dc_transport::TransportError>> {
        Box::pin(async { Err(dc_transport::TransportError::NotPaired) })
    }

    fn events(&self) -> tokio::sync::mpsc::Receiver<dc_transport::TransportEvent> {
        tokio::sync::mpsc::channel(1).1
    }
}

// derived-upstream: same cradle serial frame, masked form and Buds Pro colour-id UUID as
// `galaxy_link_on_spp_uses_the_galaxy_scrubber` (galaxyBudsSocket.js _parseCradleSerial
// :241-247, galaxyBudsConfig.js:80, c7d169b). Final-review I1: the device is listed as Galaxy,
// then re-listed with the colour-id UUID gone and a new name (the manager keeps the Galaxy kind
// while a supervisor runs, so it reopens the link as Galaxy); the tap must still scrub as Galaxy.
#[tokio::test(start_paused = true)]
async fn a_galaxy_device_relisted_without_a_match_is_still_recorded_masked() {
    use dc_protocol::model::{GALAXY_MEP_UUID, SPP_UUID, Uuid128};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let cradle: Vec<u8> = vec![
        0xfd, 0x17, 0x00, 0xcd, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x52, 0x31, 0x39, 0x30, 0x41, 0x42,
        0x43, 0x44, 0x45, 0x46, 0x47, 0x38, 0xe5, 0xdd,
    ];
    let mut masked = vec![0xfd, 0x17, 0x00, 0xcd];
    masked.extend([0x2a; 20]);
    masked.extend([0xd2, 0x68, 0xdd]);
    let id_uuid = Uuid128([
        0xd9, 0x08, 0xaa, 0xb5, 0x7a, 0x90, 0x4c, 0xbe, 0x86, 0x41, 0x86, 0xa5, 0x53, 0xdb, 0x01,
        0x2a,
    ]);
    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x09]);
    let listed = PairedDevice {
        addr,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![GALAXY_MEP_UUID, SPP_UUID, id_uuid],
        connected: true,
        identity_known: true,
    };
    let inner = Arc::new(Relisted {
        device: Mutex::new(listed.clone()),
        incoming: cradle,
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner.clone(), sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    *inner.device.lock().unwrap() = PairedDevice {
        name: Some("Renamed".to_owned()),
        uuids: vec![SPP_UUID],
        ..listed
    };
    tapped.paired_devices().await.unwrap();
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service: SPP_UUID })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, masked);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
}

// our rule (specified behaviour): the protocol line follows the model line, and only when given
#[test]
fn recording_header_with_protocol_line() {
    let text = recording_header_with(Some("WH-1000XM5"), RecordedFrom::Device, Some(PROTOCOL_V2));
    let fixture = parse(&text).unwrap();
    assert_eq!(fixture.header_value("protocol"), Some("v2"));
    let model = text.find("# model: WH-1000XM5\n").unwrap();
    assert!(
        text[model..].starts_with("# model: WH-1000XM5\n# protocol: v2\n"),
        "{text}"
    );
    let none = recording_header_with(Some("WH-1000XM4"), RecordedFrom::Device, None);
    assert_eq!(parse(&none).unwrap().header_value("protocol"), None);
    assert_eq!(
        none,
        recording_header(Some("WH-1000XM4"), RecordedFrom::Device)
    );
}

// derived-doc: plan Task 9 policy (a link on the Maestro UUID is a Pixel link): the software
// info from the buds carries a serial next to its version; the recording keeps the version and
// stars the rest. Frames are laid out per googleBudsProtocol.js (c7d169b) by an independent script;
// the serial and name are fictional.
#[tokio::test(start_paused = true)]
async fn pixel_link_uses_the_pixel_scrubber() {
    use dc_protocol::model::GOOGLE_MAESTRO_UUID;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let info = |hex: &str| -> Vec<u8> {
        hex.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    };
    let received = info(
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 44 fa 99 71 2a 1b 0a 09 0a 07 31 2e 32 2e 33 30 30 12 0e 0a 0c 53 4e 2d 41 42 43 31 32 33 58 59 5a 30 00 38 ff ff ff ff 0f ae 3d af 46 7e",
    );
    let masked = info(
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 44 fa 99 71 2a 1b 0a 09 0a 07 31 2e 32 2e 33 30 30 12 0e 0a 0c 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 30 00 38 ff ff ff ff 0f af a6 c6 b7 7e",
    );
    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x09]);
    let device = PairedDevice {
        addr,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![GOOGLE_MAESTRO_UUID],
        connected: true,
        identity_known: true,
    };
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: received,
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let mut link = tapped
        .open(
            addr,
            LinkProfile::Rfcomm {
                service: GOOGLE_MAESTRO_UUID,
            },
        )
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, masked);
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
}

// rule D7: an Edifier link is its GATT link and gets its own scrubber. A now playing frame (50,
// which carries song titles) has its payload zeroed and its sum made again; the device state the
// app reads passes. observed: the device state is the X5 Pro's (BudsLink pull request 76,
// 2026-08-17); the now playing frame is built from its layout with a title of ours.
#[tokio::test(start_paused = true)]
async fn edifier_link_uses_its_own_scrubber() {
    use dc_protocol::edifier::models::{EDIFIER_UUID, MANUFACTURER, NOTIFY, WRITE};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0f]);
    let device = PairedDevice {
        addr,
        name: Some("EDIFIER X5 Pro".to_owned()),
        modalias: None,
        uuids: vec![EDIFIER_UUID],
        connected: true,
        identity_known: true,
    };
    let state = [
        0xbb, 0xec, 0xf2, 0x00, 0x06, 0xa6, 0xc1, 0xc1, 0xa5, 0xa6, 0xb4, 0xc6,
    ];
    let playing = [0xbb, 0xec, 0x50, 0x00, 0x02, 0xc4, 0xc7, 0x84];
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&state[..], &playing].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let profile = LinkProfile::Gatt {
        claim: dc_protocol::address::AddressClaim::Starts(MANUFACTURER),
        service: None,
        notify: NOTIFY,
        write: WRITE,
        asides: &[],
        discover: true,
    };
    let mut link = tapped.open(addr, profile).await.unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    let masked = [0xbb, 0xec, 0x50, 0x00, 0x02, 0xa5, 0xa5, 0x43];
    assert_eq!(bytes, [&state[..], &masked].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
}

// rule D7: a JBL link gets the JBL scrubber: the name and the paired address in the device information
// are replaced, and a payload the app does not read (a serial number) is zeroed. derived-doc: the
// layouts of docs/jbl-id-audit.md, with a name, an address and a number of ours.
#[tokio::test(start_paused = true)]
async fn jbl_link_uses_its_own_scrubber() {
    use dc_protocol::jbl::models::{NOTIFY, PEER_NAME_SUFFIX, WRITE};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x0f]);
    let device = PairedDevice {
        addr,
        name: Some("JBL Tune Flex 2".to_owned()),
        modalias: None,
        uuids: Vec::new(),
        connected: true,
        identity_known: true,
    };
    let info = |name: &[u8; 16], last: u8| {
        let mut frame = vec![0xaa, 0x12, 0x1d];
        frame.extend(name);
        frame.extend([0x0e, 0x21, 0x00, 0x64, last, 0, 0, 0, 0, 0x02, 3, 5, 0]);
        frame
    };
    let serial = [0xaa, 0x94, 0x04, 0x02, 0x41, 0x42, 0x43];
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&info(b"Priya's Buds....", 0x0f)[..], &serial].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let profile = LinkProfile::GattNamed {
        suffix: PEER_NAME_SUFFIX,
        notify: NOTIFY,
        write: WRITE,
        discover: true,
    };
    let mut link = tapped.open(addr, profile).await.unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    // The recording's own address, so that the recording still replays.
    let zeroed = [0xaa, 0x94, 0x04, 0, 0, 0, 0];
    assert_eq!(
        bytes,
        [&info(b"****************", 0x01)[..], &zeroed].concat()
    );
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 2);
}

// rule D7: a Huawei link is on the serial port service, which any maker may use, so the name picks its
// scrubber. The battery report passes; a frame this app does not read (2B 31, the names of the user's
// other devices) has its fields zeroed and its CRC made again. provenance: observed by others: the
// battery frame is librebuds c7b0833 test-vectors/round2/battery.jsonl; the other is built from the
// frame layout with a name of ours.
#[tokio::test(start_paused = true)]
async fn huawei_link_uses_its_own_scrubber() {
    use dc_protocol::huawei::frame::crc;
    use dc_protocol::model::SPP_UUID;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x10]);
    let device = PairedDevice {
        addr,
        name: Some("HUAWEI FreeBuds 5".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let battery = [
        0x5a, 0x00, 0x14, 0x00, 0x01, 0x08, 0x01, 0x01, 0x64, 0x02, 0x03, 0x64, 0x64, 0x59, 0x03,
        0x03, 0x00, 0x00, 0x00, 0x04, 0x02, 0x14, 0x0a, 0xa5, 0x88,
    ];
    let framed = |name: &[u8; 5]| {
        let mut raw = vec![0x5a, 0x00, 0x0a, 0x00, 0x2b, 0x31, 0x09, 0x05];
        raw.extend(name);
        let sum = crc(&raw).to_be_bytes();
        raw.extend(sum);
        raw
    };
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&battery[..], &framed(b"phone")].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let profile = LinkProfile::Rfcomm { service: SPP_UUID };
    let mut link = tapped.open(addr, profile).await.unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, [&battery[..], &framed(&[0; 5])].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
    assert_eq!(seen.iter().map(|r| r.unmasked).sum::<u32>(), 0);
}

// rule D7: a Jabra link is a serial port one and gets its own scrubber, by the device's name. The
// answer with the earbuds' name (`02 00`) has its payload zeroed; the noise mode the app reads
// passes. derived-doc: Kindleshard/unofficial-jabra-elite-8-active `jabra-protocol-notes.md`
// L119-L132 (cb19218), with a name of ours.
#[tokio::test(start_paused = true)]
async fn jabra_link_uses_its_own_scrubber() {
    use dc_protocol::model::SPP_UUID;
    use dc_transport::{BtAddr, LinkProfile, PairedDevice};

    let addr = BtAddr([0x02, 0, 0, 0, 0, 0x10]);
    let device = PairedDevice {
        addr,
        name: Some("Jabra Elite 10".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let mode = [0x09, 0x04, 0x05, 0xc7, 0x13, 0xbe, 0x04];
    let name = [0x09, 0x04, 0x06, 0xcb, 0x02];
    let inner: ReplayTransport = Arc::new(OneChunk {
        device,
        incoming: [&mode[..], &name, b"\0Alice"].concat(),
    });
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink_records = Arc::clone(&records);
    let sink =
        FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
    let tapped = testing::tapped(inner, sink, [7; 32]);
    tapped.paired_devices().await.unwrap();
    let service = SPP_UUID;
    let mut link = tapped
        .open(addr, LinkProfile::Rfcomm { service })
        .await
        .unwrap();
    while link.rx.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(10)).await;
    let seen = records.lock().unwrap().clone();
    let bytes: Vec<u8> = seen.iter().flat_map(|r| r.bytes.clone()).collect();
    assert_eq!(bytes, [&mode[..], &name, &[0; 6]].concat());
    assert_eq!(seen.iter().map(|r| r.masked).sum::<u32>(), 1);
}
