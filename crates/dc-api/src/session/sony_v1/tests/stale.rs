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
