//! Unit tests of the manager's backoff, configuration and first listing.

use super::*;
use dc_core::LinkState;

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
