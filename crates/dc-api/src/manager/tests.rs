//! Unit tests of the device manager's private parts: backoff, configuration and first listing.

use super::*;
use dc_core::{LinkState, ReadError, Reading};
use dc_transport::PairedDevice;

use dc_transport::TransportEvent;

#[test]
fn backoff_repeats_the_last_delay() {
    let config = ManagerConfig::new([0; 32]);
    let delays: Vec<u64> = (0..7).map(|i| config.backoff_ms(i)).collect();
    assert_eq!(
        delays,
        vec![1000, 2000, 5000, 10_000, 30_000, 30_000, 30_000]
    );
    let empty = ManagerConfig {
        reconnect_backoff_ms: Vec::new(),
        ..config
    };
    assert_eq!(empty.backoff_ms(0), 1000);
}

// our rule D9 (specified behaviour, no busy reconnect loop): every delay is at least
// MIN_BACKOFF_MS, 100 ms, whatever the configuration says
#[test]
fn backoff_is_never_below_100_ms() {
    let config = ManagerConfig {
        reconnect_backoff_ms: vec![0, 99, 100, 250],
        ..ManagerConfig::new([0; 32])
    };
    let delays: Vec<u64> = (0..5).map(|i| config.backoff_ms(i)).collect();
    assert_eq!(delays, vec![100, 100, 100, 250, 250]);
    let zero = ManagerConfig {
        reconnect_backoff_ms: vec![0],
        ..config
    };
    assert_eq!(zero.backoff_ms(3), 100);
}

#[tokio::test]
async fn a_connected_v1_device_is_connecting_once_listed() {
    // `listed()` answers right after the first listing; a front end reading the devices then
    // must not see a connected device as not connected because its supervisor has not run
    // yet (rule A2). No await between the listing and the check: the supervisor cannot run.
    let device = dc_transport::PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some("Studio Cans".to_owned()),
        // derived-upstream: cfg/WH-1000XM4.js modaliasPrefix 'v054Cp0D58', c7d169b
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        uuids: vec![dc_protocol::model::SONY_V1_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = Arc::new(dc_transport::RecordedTransport::new(
        device,
        dc_transport::parse("").unwrap(),
    ));
    let (manager, _task) = DeviceManager::build(
        Handle::current(),
        transport,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([0; 32]),
    );
    let mut supervisors = JoinSet::new();
    relist(&manager.shared, &mut supervisors, false, true)
        .await
        .unwrap();
    let devices = manager.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].model, Some("WH-1000XM4"));
    assert_eq!(devices[0].link, LinkState::Connecting);
    supervisors.abort_all();
}

// derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b: a Sony model with ambient sound control
// and wind noise reduction, so NC, Wind, Ambient, Off in that order.
#[tokio::test]
async fn xm4_snapshot_brand_and_modes() {
    let device = dc_transport::PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some("Studio Cans".to_owned()),
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        uuids: vec![dc_protocol::model::SONY_V1_UUID],
        connected: false,
        identity_known: true,
    };
    let transport = Arc::new(dc_transport::RecordedTransport::new(
        device,
        dc_transport::parse("").unwrap(),
    ));
    let (manager, _task) = DeviceManager::build(
        Handle::current(),
        transport,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([0; 32]),
    );
    let mut supervisors = JoinSet::new();
    relist(&manager.shared, &mut supervisors, false, true)
        .await
        .unwrap();
    let devices = manager.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].brand, Some(dc_core::Brand::Sony));
    assert_eq!(
        devices[0].listening_modes,
        &[
            crate::ListeningMode::NoiseCancelling,
            crate::ListeningMode::Wind,
            crate::ListeningMode::Ambient,
            crate::ListeningMode::Off
        ]
    );
    supervisors.abort_all();
}

#[test]
fn config_debug_hides_the_key() {
    let text = format!("{:?}", ManagerConfig::new([0xab; 32]));
    assert!(!text.contains("171") && !text.contains("ab"), "{text}");
}

/// A recorded device whose listing fails on demand, as `bluez.rs` does while the adapter is
/// unpowered or missing.
struct FailingList {
    inner: dc_transport::RecordedTransport,
    error: Mutex<Option<TransportError>>,
}

impl Transport for FailingList {
    fn paired_devices(
        &self,
    ) -> dc_transport::BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            let failure = self.error.lock().unwrap().clone();
            match failure {
                Some(error) => Err(error),
                None => self.inner.paired_devices().await,
            }
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: dc_transport::LinkProfile,
    ) -> dc_transport::BoxFuture<'_, Result<dc_transport::Link, TransportError>> {
        self.inner.open(addr, profile)
    }

    fn forget(&self, addr: BtAddr) -> dc_transport::BoxFuture<'_, Result<(), TransportError>> {
        self.inner.forget(addr)
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
}

/// A connected device with a Sony UUID and no modalias: `Kind::NeedsModalias`, which gets no
/// supervisor, so its link follows the listing alone.
fn unsupervised() -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some("Studio Cans".to_owned()),
        modalias: None,
        uuids: vec![dc_protocol::model::SONY_V1_UUID],
        connected: true,
        identity_known: true,
    }
}

struct Listed {
    manager: DeviceManager,
    transport: Arc<FailingList>,
    supervisors: Supervisors,
}

/// A manager that has listed `unsupervised()` once: shown connected.
async fn listed_connected() -> Listed {
    let transport = Arc::new(FailingList {
        inner: dc_transport::RecordedTransport::new(
            unsupervised(),
            dc_transport::parse("").unwrap(),
        ),
        error: Mutex::new(None),
    });
    let (manager, _task) = DeviceManager::build(
        Handle::current(),
        Arc::clone(&transport) as Arc<dyn Transport>,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([0; 32]),
    );
    let mut supervisors = JoinSet::new();
    relist(&manager.shared, &mut supervisors, false, true)
        .await
        .unwrap();
    let devices = manager.devices();
    assert_eq!(devices.len(), 1);
    assert!(matches!(devices[0].link, LinkState::Connected { .. }));
    Listed {
        manager,
        transport,
        supervisors,
    }
}

async fn fails_with(error: TransportError, expect_not_connected: bool) {
    let mut l = listed_connected().await;
    let mut events = l.manager.subscribe();
    *l.transport.error.lock().unwrap() = Some(error.clone());
    let result = relist(&l.manager.shared, &mut l.supervisors, false, true).await;
    // the error still reaches the caller
    assert_eq!(result, Err(ApiError::Transport(error.to_string())));
    let devices = l.manager.devices();
    assert_eq!(devices.len(), 1, "the device stays listed");
    if expect_not_connected {
        assert!(
            matches!(
                devices[0].link,
                LinkState::NotConnected { last_seen: Some(_) }
            ),
            "{:?}",
            devices[0].link
        );
        assert_eq!(
            devices[0].listening,
            Reading::Error(ReadError::ModelNotRecognised)
        );
        // announced like any other change
        let event = tokio::time::timeout(std::time::Duration::from_secs(5), events.recv()).await;
        assert!(matches!(event, Ok(Some(DeviceEvent::Changed(id))) if id == devices[0].id));
    } else {
        assert!(
            matches!(devices[0].link, LinkState::Connected { .. }),
            "a listing error that is not an adapter error is no evidence of a disconnect: {:?}",
            devices[0].link
        );
        tokio::task::yield_now().await;
        assert!(events.try_recv().is_err(), "no change is announced");
    }
    l.supervisors.abort_all();
}

#[tokio::test]
async fn adapter_off_marks_unsupervised_connected_devices_not_connected() {
    fails_with(TransportError::AdapterOff, true).await;
}

#[tokio::test]
async fn adapter_missing_marks_unsupervised_connected_devices_not_connected() {
    fails_with(TransportError::AdapterMissing, true).await;
}

#[tokio::test]
async fn other_listing_errors_touch_no_entry() {
    for error in [
        TransportError::NotPaired,
        TransportError::NotConnected,
        TransportError::ProfileBusy,
        TransportError::Timeout,
        TransportError::Os("D-Bus hiccup".to_owned()),
        // A refusal says the OS will not tell us, not that the radio is off (m3 S0).
        TransportError::Unsupported {
            reason: "no classic Bluetooth",
        },
        TransportError::PermissionDenied,
    ] {
        fails_with(error, false).await;
    }
}

/// A Sony v1 device (`Kind::SonyV1`), listed not connected so no supervisor starts; the test then
/// marks it refused as a supervisor ending with `Exit::Refused` would.
async fn listed_refused() -> Listed {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some("Studio Cans".to_owned()),
        // derived-upstream: deviceConfigs/WH-1000XM4.js modaliasPrefix 'v054Cp0D58', c7d169b;
        // d0C00 is a test input
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        uuids: vec![dc_protocol::model::SONY_V1_UUID],
        connected: true,
        identity_known: true,
    };
    let inner = dc_transport::RecordedTransport::new(device, dc_transport::parse("").unwrap());
    inner.set_connected(false);
    let transport = Arc::new(FailingList {
        inner,
        error: Mutex::new(None),
    });
    let (manager, _task) = DeviceManager::build(
        Handle::current(),
        Arc::clone(&transport) as Arc<dyn Transport>,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([0; 32]),
    );
    let mut supervisors = JoinSet::new();
    relist(&manager.shared, &mut supervisors, false, true)
        .await
        .unwrap();
    {
        let mut devices = manager.shared.devices();
        let entry = devices.values_mut().next().unwrap();
        assert!(matches!(entry.kind, Kind::SonyV1 { .. }));
        assert!(!entry.supervised);
        entry.refused = Some(Refusal::Permission);
        entry.control = Control::Refused(Refusal::Permission);
        entry.state.send_modify(|s| {
            s.link = LinkState::Connected {
                since: dc_core::Timestamp::from_millis(0),
            };
        });
    }
    Listed {
        manager,
        transport,
        supervisors,
    }
}

// Merge of main (0.1.0) into m3: the adapter going off ends a refused device's connection, so
// the refusal ends with it (S0: a refusal never outlives the connection it described).
#[tokio::test]
async fn adapter_off_ends_a_refusal_while_events_are_open() {
    let mut l = listed_refused().await;
    *l.transport.error.lock().unwrap() = Some(TransportError::AdapterOff);
    let result = relist(&l.manager.shared, &mut l.supervisors, false, true).await;
    assert!(result.is_err());
    let devices = l.manager.shared.devices();
    let entry = devices.values().next().unwrap();
    assert_eq!(entry.refused, None);
    assert!(matches!(entry.control, Control::Idle));
    let s = entry.state.borrow();
    assert!(
        matches!(s.link, LinkState::NotConnected { last_seen: Some(_) }),
        "{:?}",
        s.link
    );
    assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
}

// With the event stream closed nothing would list the device again, so the refusal stays and no
// open can happen (S0 R2-2); the device still shows as not connected.
#[tokio::test]
async fn adapter_off_keeps_a_refusal_once_events_are_closed() {
    let mut l = listed_refused().await;
    *l.transport.error.lock().unwrap() = Some(TransportError::AdapterOff);
    let result = relist(&l.manager.shared, &mut l.supervisors, false, false).await;
    assert!(result.is_err());
    let devices = l.manager.shared.devices();
    let entry = devices.values().next().unwrap();
    assert_eq!(entry.refused, Some(Refusal::Permission));
    assert!(matches!(entry.control, Control::Refused(_)));
    assert!(matches!(
        entry.state.borrow().link,
        LinkState::NotConnected { last_seen: Some(_) }
    ));
}

// derived-doc: gap G123 (c), approved by the coordinator 2026-12-06: the Connection page asks for
// the address the system lists the device under, on request. 02:00:00:00:00:01 is the fictional
// address this test pairs (rule E8). An id that is not listed is refused.
#[tokio::test]
async fn address_answers_the_listed_address_on_request_only() {
    let device = dc_transport::PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some("Studio Cans".to_owned()),
        // derived-upstream: cfg/WH-1000XM4.js modaliasPrefix 'v054Cp0D58', c7d169b
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        uuids: vec![dc_protocol::model::SONY_V1_UUID],
        connected: false,
        identity_known: true,
    };
    let transport = Arc::new(dc_transport::RecordedTransport::new(
        device,
        dc_transport::parse("").unwrap(),
    ));
    let (manager, _task) = DeviceManager::build(
        Handle::current(),
        transport,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([0; 32]),
    );
    let mut supervisors = JoinSet::new();
    relist(&manager.shared, &mut supervisors, false, true)
        .await
        .unwrap();
    let id = manager.devices()[0].id;
    let address = manager.address(&id).unwrap();
    assert_eq!(address.text(), "02:00:00:00:00:01");
    // Not in the snapshot: neither its Debug output nor its JSON holds it.
    let snapshot = &manager.devices()[0];
    assert!(!format!("{snapshot:?}").contains("02:00:00:00:00:01"));
    assert!(!crate::json::device(snapshot).contains("02:00:00:00:00:01"));
    let other = crate::device_id::device_id(&[0; 32], BtAddr([2, 0, 0, 0, 0, 9]));
    assert!(matches!(
        manager.address(&other),
        Err(ApiError::DeviceUnknown)
    ));
    supervisors.abort_all();
}
