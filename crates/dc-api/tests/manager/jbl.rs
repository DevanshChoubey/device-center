//! JBL devices through the manager: their own control link, and Fast Pair when that link is not
//! there or is not shown to be this device's.
//!
//! derived-doc: the frames are those of `fixtures/jbl_live_770nc_init_derived.txt` and
//! the `fixtures/gfps_*_init_derived.txt`, whose headers name their sources.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use dc_api::jbl::{Equalizer, JblSetting, NoiseMode, settable_modes};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, DeviceSnapshot, Setting, SettingsSupport, WriteOutcome, json};
use dc_core::{Brand, LinkState, Part, Reading, WriteState};
use dc_protocol::model::{GFPS_UUID, Uuid128};
use dc_transport::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, RecordedTransport, Transport,
    TransportError, TransportEvent, parse,
};
use tokio::sync::mpsc;

use crate::helpers::*;

const LIVE: &str = include_str!("../fixtures/jbl_live_770nc_init_derived.txt");
/// The frames of the Fast Pair fixtures for headphones (one battery byte) that answer about noise
/// control.
const FAST_PAIR: &str = "# provenance: derived-upstream\n\
                         20 in 03 01 00 03 aa bb cc\n\
                         25 in 03 03 00 01 d2\n\
                         26 out 08 11 00 00\n\
                         60 in 08 13 00 04 01 e8 e8 08\n";
const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const NOISE_OFF: Setting = Setting::Jbl(JblSetting::NoiseControl(NoiseMode::Off));

/// A paired Live 770NC with a control link and a Fast Pair one.
struct Jbl {
    control: Result<RecordedTransport, TransportError>,
    fast_pair: RecordedTransport,
    uuids: Vec<Uuid128>,
    /// Every open: the control link with whether it could discover, or Fast Pair (`None`).
    opens: Mutex<Vec<Option<bool>>>,
    /// When each open was made, in ms.
    times: Mutex<Vec<u128>>,
    start: tokio::time::Instant,
    /// How the control opens after the first one fail; each later one succeeds.
    later: Mutex<VecDeque<TransportError>>,
}

fn replay(text: &str) -> RecordedTransport {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("JBL Live 770NC".to_owned()),
        modalias: None,
        uuids: Vec::new(),
        connected: true,
        identity_known: true,
    };
    RecordedTransport::new(device, parse(text).unwrap())
}

fn jbl(control: Result<&str, TransportError>, uuids: Vec<Uuid128>) -> Arc<Jbl> {
    Arc::new(new(control.map(replay), uuids, Vec::new()))
}

fn new(
    control: Result<RecordedTransport, TransportError>,
    uuids: Vec<Uuid128>,
    later: Vec<TransportError>,
) -> Jbl {
    Jbl {
        control,
        fast_pair: replay(FAST_PAIR),
        uuids,
        opens: Mutex::new(Vec::new()),
        times: Mutex::new(Vec::new()),
        start: tokio::time::Instant::now(),
        later: Mutex::new(later.into()),
    }
}

/// One whose control link works and drops after `drops_ms`; the later opens fail as `later` says.
fn dropping(drops_ms: u64, uuids: Vec<Uuid128>, later: Vec<TransportError>) -> Arc<Jbl> {
    Arc::new(new(Ok(replay(LIVE).disconnect_at(drops_ms)), uuids, later))
}

impl Jbl {
    fn opens(&self) -> Vec<Option<bool>> {
        self.opens.lock().unwrap().clone()
    }

    /// Every open with its time.
    fn timed(&self) -> Vec<(u128, Option<bool>)> {
        let times = self.times.lock().unwrap().clone();
        times.into_iter().zip(self.opens()).collect()
    }

    fn set_connected(&self, connected: bool) {
        self.fast_pair.set_connected(connected);
        if let Ok(control) = &self.control {
            control.set_connected(connected);
        }
    }
}

impl Transport for Jbl {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            let mut devices = self.fast_pair.paired_devices().await?;
            for device in &mut devices {
                device.uuids.clone_from(&self.uuids);
            }
            Ok(devices)
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let control = match profile {
                LinkProfile::GattNamed { discover, .. } => Some(discover),
                LinkProfile::Rfcomm { service } => {
                    assert_eq!(service, GFPS_UUID);
                    None
                }
                LinkProfile::L2cap { .. } | LinkProfile::Gatt { .. } => panic!("{profile:?}"),
            };
            self.times
                .lock()
                .unwrap()
                .push(self.start.elapsed().as_millis());
            let first = {
                let mut opens = self.opens.lock().unwrap();
                opens.push(control);
                opens.len() == 1
            };
            if control.is_some() && !first {
                let failure = self.later.lock().unwrap().pop_front();
                if let Some(error) = failure {
                    return Err(error);
                }
            }
            match (control, &self.control) {
                (None, _) => self.fast_pair.open(addr, profile).await,
                (Some(_), Ok(link)) => link.open(addr, profile).await,
                (Some(_), Err(error)) => Err(error.clone()),
            }
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.fast_pair.forget(addr)
    }

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.fast_pair.connect(addr)
    }

    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.fast_pair.disconnect(addr)
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.fast_pair.events()
    }
}

fn read_by_fast_pair(s: &DeviceSnapshot) -> bool {
    s.gfps
        .as_ref()
        .is_some_and(|g| g.noise_control.value().is_some())
}

fn refused(s: &DeviceSnapshot) -> Option<&str> {
    s.jbl.as_ref()?.link_refused.as_deref()
}

/// The device as it is read over Fast Pair: listed as the model, with the reason, and with the
/// readings Fast Pair gives.
async fn falls_back(transport: Arc<Jbl>, why: &str) -> Harness {
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    let s = h.first("Fast Pair readings", read_by_fast_pair).await;
    assert_eq!(refused(&s), Some(why));
    assert_eq!(
        (s.model, s.brand),
        (Some("JBL Live 770NC"), Some(Brand::Jbl))
    );
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(s.parts, &[Part::Single]);
    assert!(s.battery[0].reading.value().is_some());
    let j = s.jbl.as_ref().unwrap();
    assert!(matches!(&j.noise_control, Reading::Unsupported { reason } if reason == why));
    assert!(matches!(&j.equalizer, Reading::Unsupported { reason } if reason == why));
    let answer = answer(&h.manager().set(&s.id, NOISE_OFF)).await;
    assert_eq!(
        answer,
        Err(ApiError::NotSupported {
            reason: "the JBL control link is not in use, so this setting cannot be changed now"
        })
    );
    // docs/json.md: Fast Pair's readings, and why the control link is not used
    let text: serde_json::Value = serde_json::from_str(&json::device(&s)).unwrap();
    let readings = &text["device"]["readings"];
    assert_eq!(readings["jbl_control_link"]["reason"], why);
    assert_eq!(readings["fast_pair_model_id"]["state"], "live");
    assert!(readings.get("equalizer").is_none(), "{readings}");
    assert_eq!(h.manager().protocol_header(&s.id), Some("gfps"));
    h
}

#[tokio::test(start_paused = true)]
async fn the_control_link_is_used_when_it_is_this_devices() {
    let transport = jbl(
        Ok(&format!(
            "{LIVE}3000 out aa 91 01 13\n3100 in aa 91 07 12 01 00 02 00 03 00\n"
        )),
        vec![GFPS_UUID],
    );
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    let s = h
        .first("the first reads", |s| {
            s.jbl
                .as_ref()
                .is_some_and(|j| j.low_volume_equalizer.value().is_some())
        })
        .await;
    assert_eq!(
        (s.model, s.brand),
        (Some("JBL Live 770NC"), Some(Brand::Jbl))
    );
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert!(s.gfps.is_none());
    assert_eq!(refused(&s), None);
    assert_eq!(settable_modes(&s).len(), 4);
    assert_eq!(h.manager().protocol_header(&s.id), None);
    h.at(3000).await;
    assert_eq!(
        answer(&h.manager().set(&s.id, NOISE_OFF)).await,
        Ok(WriteOutcome::Confirmed)
    );
    let s = h.devices().remove(0);
    let j = s.jbl.as_ref().unwrap();
    assert_eq!(
        j.noise_control.value(),
        Some(&WriteState::Confirmed(NoiseMode::Off))
    );
    assert_eq!(
        j.equalizer.value(),
        Some(&WriteState::Confirmed(Equalizer::Bass))
    );
    let text: serde_json::Value = serde_json::from_str(&json::device(&s)).unwrap();
    assert_eq!(text["device"]["maker"], "jbl");
    assert_eq!(text["device"]["readings"]["noise_control"]["value"], "off");
    assert_eq!(text["device"]["readings"]["equalizer"]["value"], "bass");
    assert_eq!(
        text["device"]["readings"]["spatial_sound"]["value"],
        "music"
    );
    assert_eq!(
        text["device"]["readings"]["noise_cancelling_level"]["state"],
        "unsupported"
    );
    assert_eq!(transport.opens(), [Some(true)]);
}

const NO_LINK: &str = "no JBL control link was found; close the JBL app on your phone, then \
                       reconnect the device to try again";

#[tokio::test(start_paused = true)]
async fn without_a_control_link_the_device_is_read_over_fast_pair() {
    let transport = jbl(Err(TransportError::ServiceNotFound), vec![GFPS_UUID]);
    let mut h = falls_back(Arc::clone(&transport), NO_LINK).await;
    assert_eq!(transport.opens(), [Some(true), None]);

    // A new connection tries the control link again, and says nothing of the last one meanwhile.
    transport.set_connected(false);
    h.first("gone", |s| !matches!(s.link, LinkState::Connected { .. }))
        .await;
    h.at(60_000).await;
    transport.set_connected(true);
    transport.connect(ADDR).await.unwrap();
    h.first("read again", |s| {
        transport.opens().len() == 4 && read_by_fast_pair(s)
    })
    .await;
    assert_eq!(transport.opens()[2..], [Some(true), None]);
}

// Behaviour defined here, on the coordinator's decision of 2026-12-22. `BlueZ` forgets how strongly
// it hears an address when discovery stops (bluez `fc302ab` src/adapter.c `discovery_cleanup`), so
// a dropped link is opened again on the address it had (discover: false), and only then by one more
// discovery. BudsLink `socketByGatt.js` (c7d169b) discovers again as well, on its second and third
// attempts.
#[tokio::test(start_paused = true)]
async fn a_control_link_that_worked_and_dropped_is_found_again() {
    let transport = dropping(70_000, vec![GFPS_UUID], vec![TransportError::Timeout]);
    let h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    h.at(72_000).await;
    let s = h.devices().remove(0);
    assert!(
        matches!(s.link, LinkState::Reconnecting { .. }),
        "{:?}",
        s.link
    );
    assert_eq!(refused(&s), None);
    h.at(80_000).await;
    assert_eq!(
        transport.timed(),
        [(0, Some(true)), (71_000, Some(false)), (73_000, Some(true))]
    );
    let s = h.devices().remove(0);
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert!(s.gfps.is_none());
    assert!(
        s.jbl
            .as_ref()
            .is_some_and(|j| j.equalizer.value().is_some())
    );
}

#[tokio::test(start_paused = true)]
async fn a_lost_control_link_gets_one_discovery_and_not_within_60_s_of_the_last() {
    // The 60 s are the coordinator's decision of 2026-12-22: discovery can disturb the audio.
    let gone = vec![TransportError::ServiceNotFound; 20];
    let transport = dropping(10_000, vec![GFPS_UUID], gone.clone());
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    let s = h.first("Fast Pair readings", read_by_fast_pair).await;
    assert_eq!(refused(&s), Some(NO_LINK));
    let opens = transport.timed();
    let discoveries: Vec<u128> = opens
        .iter()
        .filter(|(_, o)| *o == Some(true))
        .map(|(at, _)| *at)
        .collect();
    assert_eq!(discoveries.len(), 2, "{opens:?}");
    assert!(discoveries[1] >= 60_000, "{opens:?}");
    let last: Vec<_> = opens[opens.len() - 2..].iter().map(|(_, o)| *o).collect();
    assert_eq!(last, [Some(true), None], "{opens:?}");
    assert!(
        opens[1..opens.len() - 2]
            .iter()
            .all(|(_, o)| *o == Some(false)),
        "{opens:?}"
    );
    let count = opens.len();
    h.at(600_000).await;
    assert_eq!(transport.opens().len(), count, "Fast Pair stays");

    // Without Fast Pair the reason is shown after the same discovery.
    let transport = dropping(10_000, Vec::new(), gone);
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    h.first("refused", |s| refused(s) == Some(NO_LINK)).await;
    let opens = transport.opens();
    assert_eq!(opens.iter().filter(|o| **o == Some(true)).count(), 2);
    assert_eq!(opens.last(), Some(&Some(true)), "{opens:?}");
    h.at(1_200_000).await;
    assert_eq!(transport.opens(), opens);
}

// Windows and macOS refuse Bluetooth LE links (dc-transport winrt.rs, iobluetooth.rs); a link that
// fails to open is not tried again and again.
#[tokio::test(start_paused = true)]
async fn a_control_link_that_cannot_be_opened_leaves_fast_pair() {
    const WINDOWS: &str = "Bluetooth LE (GATT) devices are not supported on Windows yet";
    let transport = jbl(
        Err(TransportError::Unsupported { reason: WINDOWS }),
        vec![GFPS_UUID],
    );
    falls_back(transport, WINDOWS).await;
    let transport = jbl(Err(TransportError::Timeout), vec![GFPS_UUID]);
    falls_back(
        transport,
        "the JBL control link could not be opened; reconnect the device to try again",
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_link_of_another_device_is_dropped_for_fast_pair() {
    const OTHER: &str = "the JBL control link that was found does not report this device's address";
    let other = LIVE.replace("01 00 00 00 00 02 04 09", "07 00 00 00 00 02 04 09");
    let transport = jbl(Ok(&other), vec![GFPS_UUID]);
    falls_back(Arc::clone(&transport), OTHER).await;
    let control = transport.control.as_ref().unwrap();
    assert_eq!(
        control.mismatches(),
        Vec::<String>::new(),
        "nothing was sent"
    );

    // Without Fast Pair the reason is on every reading, and the link is not opened again.
    let transport = jbl(Ok(&other), Vec::new());
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    let s = h.first("refused", |s| refused(s).is_some()).await;
    h.at(300_000).await;
    let s = h.devices().into_iter().find(|d| d.id == s.id).unwrap();
    assert!(s.gfps.is_none());
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert!(matches!(&s.firmware, Reading::Unsupported { reason } if reason == OTHER));
    assert!(matches!(
        &s.battery[0].reading,
        Reading::Unsupported { reason } if reason == OTHER
    ));
    assert_eq!(transport.opens(), [Some(true)]);
}

#[tokio::test(start_paused = true)]
async fn without_a_control_link_and_fast_pair_the_reason_is_shown() {
    let transport = jbl(Err(TransportError::ServiceNotFound), Vec::new());
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    let s = h.first("refused", |s| refused(s).is_some()).await;
    assert_eq!(refused(&s), Some(NO_LINK));
    assert!(matches!(&s.firmware, Reading::Unsupported { reason } if reason == NO_LINK));
    h.at(300_000).await;
    assert_eq!(transport.opens(), [Some(true)]);
}

// testing.rs: a JBL fixture presents the device by its name
#[tokio::test(start_paused = true)]
async fn a_jbl_fixture_replays() {
    for (text, model) in [
        (LIVE, "JBL Live 770NC"),
        (
            include_str!("../fixtures/jbl_tune_flex_2_init_derived.txt"),
            "JBL Tune Flex 2",
        ),
    ] {
        let transport = testing::recorded(text, ReplayOptions::default()).unwrap();
        let mut h = start(transport);
        let s = h
            .first("the first reads", |s| {
                s.jbl
                    .as_ref()
                    .is_some_and(|j| j.equalizer.value().is_some())
            })
            .await;
        assert_eq!(s.model, Some(model));
    }
}
