//! Writes that depend on the current value refuse a value that is not current.

use super::*;
use crate::session::sony_v1::Session;

/// A session on a fresh link of [`INIT`] whose snapshot holds `equalizer`, not yet run.
async fn session_with(equalizer: Reading<WriteState<Equalizer>>) -> Session {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: None,
        uuids: vec![SONY_V1_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(INIT).unwrap());
    let link = transport
        .open(
            ADDR,
            LinkProfile::Rfcomm {
                service: SONY_V1_UUID,
            },
        )
        .await
        .unwrap();
    let mut snapshot = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Studio Cans".to_owned()),
        Some(xm4().name),
        Some(xm4().class),
    );
    snapshot.equalizer = equalizer;
    let (state, _) = watch::channel(snapshot);
    let (_commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    Session::new(link, xm4(), Clock::fixed(ms(0)), state, rx)
}

// our rule A2 (specified behaviour): the bands are stored under the current preset
// (derived-upstream: sonyDevice.js:_setEqualizerCustomBands, c7d169b); a preset from the
// previous link is not current, so it is not used to build the write
#[tokio::test(start_paused = true)]
async fn eq_bands_refuse_a_stale_preset() {
    let stale = Reading::Value {
        value: WriteState::Confirmed(Equalizer {
            preset: EqPreset::Custom1,
            bands: [0; 6],
        }),
        freshness: Freshness::Stale { since: ms(0) },
    };
    let session = session_with(stale).await;
    assert_eq!(
        session.prepare(Setting::EqBands([1; 6])).map(|_| ()),
        Err(ApiError::StateUnknown {
            feature: "equalizer"
        })
    );
    let current = Reading::Value {
        value: WriteState::Confirmed(Equalizer {
            preset: EqPreset::Custom1,
            bands: [0; 6],
        }),
        freshness: snapshot_at(0),
    };
    let session = session_with(current).await;
    assert!(session.prepare(Setting::EqBands([1; 6])).is_ok());
}

/// Whether `r` is what a reading shows on a link that has not answered it yet.
fn not_read_yet<T>(r: &Reading<T>) -> bool {
    matches!(r, Reading::Error(ReadError::NotReadYet))
}

// our rules A1, A2 (specified behaviour): on a fresh link every reading is either unsupported
// or not read yet; none says "not connected" under a connected link. Fixture provenance:
// NO_REPLY (derived-upstream, sonySocketBase.js:waitForResponse, c7d169b)
#[tokio::test(start_paused = true)]
async fn new_link_readings_start_not_read_yet() {
    let mut h = start(NO_REPLY, xm4(), None).await;
    let s = h
        .until("session start", |s| {
            matches!(s.link, LinkState::Connected { .. })
        })
        .await;
    assert!(not_read_yet(&s.listening), "{:?}", s.listening);
    assert!(not_read_yet(&s.equalizer), "{:?}", s.equalizer);
    assert!(not_read_yet(&s.firmware), "{:?}", s.firmware);
    assert!(not_read_yet(&s.speak_to_chat), "{:?}", s.speak_to_chat);
    assert!(not_read_yet(&s.dsee), "{:?}", s.dsee);
    assert!(
        not_read_yet(&s.pause_when_taken_off),
        "{:?}",
        s.pause_when_taken_off
    );
    assert!(not_read_yet(&s.auto_power_off), "{:?}", s.auto_power_off);
    assert!(
        not_read_yet(&s.voice_notifications),
        "{:?}",
        s.voice_notifications
    );
    assert!(not_read_yet(&s.paired_hosts), "{:?}", s.paired_hosts);
    // Features the model lacks stay unsupported rather than not read yet.
    assert!(
        not_read_yet(&s.speak_to_chat_config),
        "{:?}",
        s.speak_to_chat_config
    );
    // No battery part is invented for a snapshot that had none.
    assert_eq!(s.battery, Vec::new());
}

// derived-upstream: the WF-SP800N init of buds.rs (both buds and the charging case report 0),
// whose frames are by hand from sonySocketV1.js:_parseBatteryStatus, c7d169b. Link 1 ends; link 2
// starts from link 1's snapshot and has not been answered yet, so no part says "not reported".
#[tokio::test(start_paused = true)]
async fn not_reported_does_not_survive_reconnect() {
    use super::buds::{CASE_0, DUAL_BOTH_0, buds_init, sp800n};
    let mut first = start(&buds_init(DUAL_BOTH_0, CASE_0), sp800n(), None).await;
    first.init_done().await;
    first.at(500).await;
    first.commands.send(SessionCommand::Close).await.unwrap();
    let (link1, _) = first.ended().await;
    // Link 1: left, right and the charging case were each answered "not reported".
    let parts: Vec<Part> = link1.battery.iter().map(|p| p.part).collect();
    assert_eq!(parts, vec![Part::Left, Part::Right, Part::Case]);
    assert!(
        link1
            .battery
            .iter()
            .all(|p| p.reading == Reading::Error(ReadError::NotReported)),
        "{:?}",
        link1.battery
    );

    let mut second = start_seeded(NO_REPLY, sp800n(), None, |_| link1).await;
    let s = second
        .until("session start", |s| {
            matches!(s.link, LinkState::Connected { .. })
        })
        .await;
    assert_eq!(
        s.battery,
        vec![
            PartReading {
                part: Part::Left,
                reading: Reading::Error(ReadError::NotReadYet),
            },
            PartReading {
                part: Part::Right,
                reading: Reading::Error(ReadError::NotReadYet),
            },
            PartReading {
                part: Part::Case,
                reading: Reading::Error(ReadError::NotReadYet),
            },
        ]
    );
}
