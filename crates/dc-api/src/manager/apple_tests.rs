//! Device Center's link to AirPods where it is opened only when a person chose it (macOS). The
//! system is a transport that counts opens and can refuse or close them.

// provenance: behaviour defined here (owner's safeguard, 2026-12-30).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use dc_core::Reading;
use dc_protocol::airpods::models::{AIRPODS_MODELS, AIRPODS_UUID};
use dc_transport::{Link, LinkProfile, PairedDevice, TransportEvent};
use tokio::time::sleep;

use super::*;
use crate::apple_link::{AppleLink, NOT_CHOSEN};

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 7]);

type DeviceEnd = (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>);

/// What the next opens answer.
#[derive(Default)]
struct Script {
    refuse: bool,
    /// The device's end of each link that is open: dropping it closes the link.
    ends: Vec<DeviceEnd>,
}

#[derive(Default)]
struct Mac {
    opens: AtomicUsize,
    script: Mutex<Script>,
    events: Mutex<Option<mpsc::Sender<TransportEvent>>>,
}

impl Mac {
    fn opens(&self) -> usize {
        self.opens.load(Ordering::SeqCst)
    }

    /// Closes every link from the device's side.
    fn drop_links(&self) {
        self.script.lock().unwrap().ends.clear();
    }

    /// Links whose host side is still open.
    fn open_links(&self) -> usize {
        let script = self.script.lock().unwrap();
        script
            .ends
            .iter()
            .filter(|(to_host, _)| !to_host.is_closed())
            .count()
    }
}

impl Transport for Mac {
    fn paired_devices(
        &self,
    ) -> dc_transport::BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        let model = AIRPODS_MODELS
            .iter()
            .find(|m| m.name == "AirPods Pro 2nd Gen");
        let product = model.unwrap().product_id;
        Box::pin(async move {
            Ok(vec![PairedDevice {
                addr: ADDR,
                name: Some("AirPods".to_owned()),
                modalias: Some(format!("bluetooth:v004Cp{product:04X}d0000")),
                uuids: vec![AIRPODS_UUID],
                connected: true,
                identity_known: true,
            }])
        })
    }

    fn open(
        &self,
        _addr: BtAddr,
        _profile: LinkProfile,
    ) -> dc_transport::BoxFuture<'_, Result<Link, TransportError>> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        let mut script = self.script.lock().unwrap();
        let answer = if script.refuse {
            Err(TransportError::ConnectionRefused)
        } else {
            let (to_host, rx) = mpsc::channel(16);
            let (tx, from_host) = mpsc::channel(16);
            script.ends.push((to_host, from_host));
            Ok(Link { rx, tx })
        };
        Box::pin(async move { answer })
    }

    fn forget(&self, _addr: BtAddr) -> dc_transport::BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async { Err(TransportError::NotOnThisPlatform) })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(4);
        *self.events.lock().unwrap() = Some(tx);
        rx
    }
}

async fn wait() {
    sleep(Duration::from_secs(120)).await;
}

async fn manager(mac: &Arc<Mac>, asks: bool, dir: Option<std::path::PathBuf>) -> DeviceManager {
    let config = ManagerConfig {
        asks_before_apples_link: asks,
        apple_link_dir: dir,
        ..ManagerConfig::new([0; 32])
    };
    let manager = DeviceManager::start_on(
        &Handle::current(),
        Arc::clone(mac) as Arc<dyn Transport>,
        Clock::system(),
        Arc::new(|| {}),
        config,
    );
    sleep(Duration::from_secs(1)).await;
    manager
}

fn the(manager: &DeviceManager) -> DeviceSnapshot {
    manager.devices().remove(0)
}

fn link(manager: &DeviceManager) -> Option<AppleLink> {
    the(manager).airpods.unwrap().link
}

fn noise_reason(manager: &DeviceManager) -> Option<String> {
    match the(manager).airpods.unwrap().noise_control {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_opened_until_the_person_chooses_it() {
    let mac = Arc::new(Mac::default());
    let manager = manager(&mac, true, None).await;
    wait().await;
    assert_eq!(mac.opens(), 0);
    assert_eq!(link(&manager), Some(AppleLink::Off));
    assert_eq!(noise_reason(&manager).as_deref(), Some(NOT_CHOSEN));
    assert!(matches!(
        the(&manager).link,
        dc_core::LinkState::Connected { .. }
    ));
    let id = the(&manager).id;
    let refused = manager
        .set(
            &id,
            crate::Setting::Airpods(crate::airpods::AirpodsSetting::NoiseControl(
                crate::airpods::NoiseMode::Off,
            )),
        )
        .wait();
    assert_eq!(refused, Err(ApiError::Refused { reason: NOT_CHOSEN }));

    manager.set_apple_link(&id, true);
    wait().await;
    assert_eq!(mac.opens(), 1);
    assert_eq!(link(&manager), Some(AppleLink::On));
    assert_eq!(noise_reason(&manager), None);
}

#[tokio::test(start_paused = true)]
async fn a_refused_link_is_tried_once_more_and_then_left_until_asked_again() {
    let mac = Arc::new(Mac::default());
    mac.script.lock().unwrap().refuse = true;
    let manager = manager(&mac, true, None).await;
    let id = the(&manager).id;
    manager.set_apple_link(&id, true);
    wait().await;
    wait().await;
    assert_eq!(mac.opens(), 2);
    let Some(AppleLink::Stopped(why)) = link(&manager) else {
        panic!("{:?}", link(&manager));
    };
    assert!(why.contains("refused"), "{why}");
    assert_eq!(noise_reason(&manager), Some(why));

    mac.script.lock().unwrap().refuse = false;
    manager.set_apple_link(&id, true);
    wait().await;
    assert_eq!((mac.opens(), link(&manager)), (3, Some(AppleLink::On)));
}

#[tokio::test(start_paused = true)]
async fn a_link_that_closes_twice_is_not_opened_a_third_time() {
    let mac = Arc::new(Mac::default());
    let manager = manager(&mac, true, None).await;
    let id = the(&manager).id;
    manager.set_apple_link(&id, true);
    wait().await;
    mac.drop_links();
    wait().await;
    assert_eq!(mac.opens(), 2, "one more try");
    mac.drop_links();
    wait().await;
    wait().await;
    assert_eq!(mac.opens(), 2);
    assert!(matches!(link(&manager), Some(AppleLink::Stopped(_))));
}

#[tokio::test(start_paused = true)]
async fn turning_it_off_closes_our_link_and_opens_no_other() {
    let mac = Arc::new(Mac::default());
    let manager = manager(&mac, true, None).await;
    let id = the(&manager).id;
    manager.set_apple_link(&id, true);
    wait().await;
    assert_eq!(mac.open_links(), 1);
    manager.set_apple_link(&id, false);
    wait().await;
    assert_eq!((mac.open_links(), mac.opens()), (0, 1));
    assert_eq!(link(&manager), Some(AppleLink::Off));
    assert_eq!(noise_reason(&manager).as_deref(), Some(NOT_CHOSEN));
}

#[tokio::test(start_paused = true)]
async fn the_choice_is_remembered_for_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let first = Arc::new(Mac::default());
    let m = manager(&first, true, Some(dir.path().to_owned())).await;
    let kept = m.set_apple_link(&the(&m).id, true);
    tokio::task::spawn_blocking(move || kept.wait())
        .await
        .unwrap()
        .unwrap();
    let ended = m.shutdown();
    tokio::task::spawn_blocking(move || ended.wait())
        .await
        .unwrap()
        .unwrap();
    let second = Arc::new(Mac::default());
    let m = manager(&second, true, Some(dir.path().to_owned())).await;
    wait().await;
    assert_eq!((second.opens(), link(&m)), (1, Some(AppleLink::On)));
}

#[tokio::test(start_paused = true)]
async fn where_the_system_does_not_talk_to_them_itself_the_link_opens_by_itself() {
    let mac = Arc::new(Mac::default());
    let manager = manager(&mac, false, None).await;
    wait().await;
    assert_eq!((mac.opens(), link(&manager)), (1, None));
    assert_eq!(noise_reason(&manager), None);
    let id = the(&manager).id;
    let answer = manager.set_apple_link(&id, false);
    assert!(matches!(
        tokio::task::spawn_blocking(move || answer.wait())
            .await
            .unwrap(),
        Err(ApiError::NotSupported { .. })
    ));
    assert!(matches!(
        the(&manager).airpods.unwrap().noise_control,
        Reading::Error(_)
    ));
}
