//! Find my earbuds on Galaxy Buds through the device manager: `set` never starts it, so neither does
//! the control channel; only `find_earbuds` with a confirmation for this device and
//! [`FIND_EFFECT`] does (rule A4).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dc_api::oppo::{FIND_NEEDS_CONFIRMATION, FindAction};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{
    ApiError, Confirmation, DeviceSnapshot, FIND_EFFECT, FORGET_EFFECT, FindSound, GalaxySetting,
    Setting, WriteOutcome,
};
use dc_protocol::model::{GALAXY_MEP_UUID, SPP_UUID};
use dc_transport::{PairedDevice, RecordedTransport, parse};
use tokio::time::sleep;

use super::helpers::*;

// provenance: derived-upstream, the init of `fixtures/buds_pro_init_derived.txt` (BudsLink c7d169b)
// with the wear byte 0x22, both earbuds idle (GalaxyBudsEarDetectionState); then the start 0xA0 and
// the stop 0xA1 without a payload (BudsLink a7fce99 galaxyBudsSocket.js:889-899; GalaxyBudsClient
// 9896f5e SppMessageEnums.cs:190-191; Gadgetbridge a0948ee GalaxyBudsProtocol.java:321-324) and the
// earbuds' own 0xA1 (GalaxyBudsClient SppMessageReceiver.cs:79-80). CRCs by an independent script.
const FIND: &str = "# provenance: derived-upstream\n# model: Galaxy Buds Pro\n\
# address: 02:00:00:00:00:01\n# name: Pocket Buds\n\
0 out fd 03 00 61 87 7c dd\n\
40 in fd 28 00 61 09 00 48 41 01 00 22 28 00 03 00 21 02 00 00 00 00 00 00 00 00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 ef 94 dd\n\
41 out fd 06 00 88 01 01 22 da 58 dd\n\
41 out fd 03 00 26 a4 44 dd\n\
1000 out fd 03 00 a0 ea b5 dd\n\
2000 out fd 03 00 a1 cb a5 dd\n\
2100 in fd 03 00 a1 cb a5 dd\n";

fn find(action: FindAction) -> Setting {
    Setting::Galaxy(GalaxySetting::Find(action))
}

#[tokio::test(start_paused = true)]
async fn only_a_confirmed_find_rings_galaxy_buds() {
    let h = start(testing::recorded(FIND, ReplayOptions::default()).unwrap());
    h.at(1000).await;
    let s = h.devices()[0].clone();
    assert_eq!(
        h.manager().set(&s.id, find(FindAction::Start)).poll(),
        Some(Err(ApiError::NotSupported {
            reason: FIND_NEEDS_CONFIRMATION
        }))
    );
    let forget = Confirmation::shown(&s, FORGET_EFFECT);
    assert_eq!(
        h.manager().find_earbuds(&s.id, forget).poll(),
        Some(Err(ApiError::InvalidValue {
            what: "confirmation"
        }))
    );
    // The replay takes one start and then the stop: another start, or none, would break the stop.
    let confirmed = Confirmation::shown(&s, FIND_EFFECT);
    assert_eq!(
        answer(&h.manager().find_earbuds(&s.id, confirmed)).await,
        Ok(WriteOutcome::NotConfirmed)
    );
    assert_eq!(
        answer(&h.manager().set(&s.id, find(FindAction::Stop))).await,
        Ok(WriteOutcome::Confirmed)
    );
}

/// The same earbuds on a transport that says what the manager asked the OS for.
fn earbuds() -> Arc<Scripted> {
    earbuds_that(FIND)
}

fn earbuds_that(text: &str) -> Arc<Scripted> {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Galaxy Buds Pro".to_owned()),
        modalias: None,
        uuids: vec![GALAXY_MEP_UUID, SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let inner = RecordedTransport::new(device, parse(text).unwrap());
    let scripted = Scripted::new(inner, 0);
    *scripted.modalias.lock().unwrap() = None;
    Arc::new(scripted)
}

fn sound(s: &DeviceSnapshot) -> FindSound {
    s.galaxy.as_ref().unwrap().find
}

/// A manager whose earbuds were told to ring at 1000 ms.
async fn ringing(t: &Arc<Scripted>) -> (Harness, DeviceSnapshot) {
    let h = start(t.clone());
    h.at(1000).await;
    let s = h.devices().first().unwrap().clone();
    let confirmed = Confirmation::shown(&s, FIND_EFFECT);
    let sent = answer(&h.manager().find_earbuds(&s.id, confirmed)).await;
    assert_eq!(sent, Ok(WriteOutcome::NotConfirmed));
    assert!(matches!(
        sound(h.devices().first().unwrap()),
        FindSound::Sent { .. }
    ));
    // The scripted answer to the stop comes at 2100 ms, inside the second the app waits.
    h.at(2000).await;
    (h, s)
}

// The OS takes the link from under the session, which then cannot stop them: they are told to stop,
// and say they did, before the OS is asked. `Quiet` needs the earbuds' 0xA1, which the replay gives
// only after the one stop was written.
#[tokio::test(start_paused = true)]
async fn a_disconnect_stops_the_sound_first() {
    let t = earbuds();
    let (h, s) = ringing(&t).await;
    let _ticket = h.manager().disconnect(&s.id);
    for _ in 0..3000 {
        if !t.link_calls().is_empty() {
            break;
        }
        sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(t.link_calls().len(), 1, "the OS was asked once");
    assert_eq!(sound(&h.devices()[0]), FindSound::Quiet);
    assert_eq!(t.inner.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_forget_stops_the_sound_first() {
    let t = earbuds();
    let (h, s) = ringing(&t).await;
    let _ticket = h
        .manager()
        .forget(&s.id, Confirmation::shown(&s, FORGET_EFFECT));
    for _ in 0..3000 {
        if t.forget_calls.load(Ordering::SeqCst) > 0 {
            break;
        }
        assert_eq!(h.devices().len(), 1, "still paired while the stop goes out");
        sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(t.forget_calls.load(Ordering::SeqCst), 1);
    assert_eq!(t.inner.mismatches(), Vec::<String>::new());
    // The stop went out: the start alone would leave it at the start.
    if let Some(s) = h.devices().first() {
        assert_eq!(sound(s), FindSound::Quiet);
    }
}

// Quitting the app: the session stops them as it closes.
#[tokio::test(start_paused = true)]
async fn a_shutdown_stops_the_sound_first() {
    let t = earbuds();
    let (mut h, _) = ringing(&t).await;
    let asked = h.now_ms();
    let manager = h.manager.take().unwrap();
    assert_eq!(answer(&manager.shutdown()).await, Ok(()));
    // It waited for the earbuds' 0xA1, which follows the scripted stop: with nothing to stop the
    // link closes at once.
    assert!(h.now_ms() > asked + 50, "{} {asked}", h.now_ms());
    assert_eq!(t.inner.mismatches(), Vec::<String>::new());
}

// The last chance to stop them: a disconnect, a forget and a quit each send one more stop after one
// that was not confirmed. The replay answers only that one.
// provenance: the coordinator's ruling of 2026-12-21; the frames are those above.
#[tokio::test(start_paused = true)]
async fn a_stop_that_was_not_confirmed_is_sent_once_more_before_the_link_goes() {
    for action in ["disconnect", "forget", "quit"] {
        let t = earbuds_that(&FIND.replace("2100 in", "10000 out fd 03 00 a1 cb a5 dd\n10100 in"));
        let (mut h, s) = ringing(&t).await;
        let stop = h.manager().set(&s.id, find(FindAction::Stop));
        assert_eq!(answer(&stop).await, Ok(WriteOutcome::NotConfirmed));
        assert!(matches!(
            h.devices()[0].find_sound(),
            FindSound::StopNotConfirmed { .. }
        ));
        h.at(10_000).await;
        match action {
            "disconnect" => {
                let _ticket = h.manager().disconnect(&s.id);
                h.at(11_500).await;
                assert_eq!(t.link_calls().len(), 1);
                assert_eq!(h.devices()[0].find_sound(), FindSound::Quiet);
            }
            "forget" => {
                let forget = Confirmation::shown(&s, FORGET_EFFECT);
                let _ticket = h.manager().forget(&s.id, forget);
                h.at(10_050).await;
                assert_eq!(t.forget_calls.load(Ordering::SeqCst), 0, "it waits first");
                h.at(11_500).await;
                assert_eq!(t.forget_calls.load(Ordering::SeqCst), 1);
            }
            _ => {
                let manager = h.manager.take().unwrap();
                assert_eq!(answer(&manager.shutdown()).await, Ok(()));
                let now = h.now_ms();
                assert!((10_100..11_000).contains(&now), "{now}");
            }
        }
        assert_eq!(t.inner.mismatches(), Vec::<String>::new(), "{action}");
    }
}

// provenance: the coordinator's ruling of 2026-12-22: with both back in the case the sound is no longer
// shown once their stop is given up, but it may go on, so the last chance is still taken. The push is
// the 0x60 of `session/galaxy/tests/find.rs` with the wear byte 0x33 (BudsLink c7d169b, 3 is the case).
#[tokio::test(start_paused = true)]
async fn a_disconnect_stops_a_sound_that_only_the_case_hid() {
    let t = earbuds_that(&FIND.replace(
        "2000 out fd 03 00 a1 cb a5 dd\n2100 in",
        "2000 in fd 0b 00 60 00 47 41 00 00 33 28 00 87 00 dd\n2000 out fd 03 00 a1 cb a5 dd\n\
         10000 out fd 03 00 a1 cb a5 dd\n10100 in",
    ));
    let (h, s) = ringing(&t).await;
    h.at(10_000).await;
    assert_eq!(sound(&h.devices()[0]), FindSound::Quiet);
    let _ticket = h.manager().disconnect(&s.id);
    h.at(10_050).await;
    assert_eq!(t.link_calls().len(), 0, "it waits for the answer first");
    h.at(11_500).await;
    assert_eq!(t.link_calls().len(), 1);
    assert_eq!(t.inner.mismatches(), Vec::<String>::new());
}
