//! Earbuds that never name their model, through the device manager (device-center issue 207): a link
//! that delivers nothing is opened again, and the next one ends in the page by name.
//!
//! The working link is `fixtures/oppo_nord4_by_name_derived.txt` (its header says which frames are
//! the issue's); the times are the manager's own back-off.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use dc_api::Silence;
use dc_api::oppo::{NoiseMode, model, recognised_by_name};
use dc_core::{LinkState, Reading};
use dc_protocol::model::OPPO_UUID;
use dc_transport::{PairedDevice, RecordedTransport, Transport, parse};

use super::helpers::*;

const BY_NAME: &str = include_str!("../fixtures/oppo_nord4_by_name_derived.txt");

fn named(name: &str) -> Arc<Scripted> {
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![OPPO_UUID],
        connected: true,
        identity_known: true,
    };
    let scripted = Scripted::new(RecordedTransport::new(device, parse(BY_NAME).unwrap()), 0);
    *scripted.modalias.lock().unwrap() = None;
    Arc::new(scripted)
}

#[tokio::test(start_paused = true)]
async fn a_silent_first_link_is_opened_again_and_the_second_has_the_page() {
    let scripted = named("OnePlus Nord Buds 4");
    scripted.silent_opens.store(1, Ordering::SeqCst);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(8500).await;
    let s = h.devices().remove(0);
    assert!(
        matches!(s.link, LinkState::Reconnecting { .. }),
        "{:?}",
        s.link
    );
    // 8 s of nothing, then the first delay of the back-off
    h.at(9010).await;
    assert_eq!(scripted.opens(), vec![0, 9000]);
    assert!(matches!(
        h.devices().remove(0).silence,
        Silence::Silent { .. }
    ));
    h.at(17_000).await;
    let s = h.devices().remove(0);
    assert_eq!(s.silence, Silence::Answering);
    assert_eq!(model(&s), None);
    assert_eq!(recognised_by_name(&s).map(|m| m.name), Some("Nord Buds 4"));
    let noise = &s.oppo.as_ref().unwrap().noise_control;
    assert!(
        matches!(noise, Reading::Value { value, .. }
            if matches!(value.shown(), NoiseMode::NoiseCancelling { .. })),
        "{noise:?}"
    );
    // The model comes 20.5 s after that link opened: the same session goes on as the model's.
    h.at(31_000).await;
    let s = h.devices().remove(0);
    assert_eq!(model(&s).map(|m| m.name), Some("Nord Buds 4"));
    assert_eq!(recognised_by_name(&s), None);
    assert_eq!(scripted.opens().len(), 2);
}

// Nothing ever comes: each try says why, and the tries grow rare. None of them claims a value.
#[tokio::test(start_paused = true)]
async fn earbuds_that_stay_silent_are_shown_as_not_responding_whatever_their_name() {
    for name in ["OnePlus Nord Buds 4", "Studio Cans"] {
        let scripted = named(name);
        scripted.silent_opens.store(usize::MAX, Ordering::SeqCst);
        let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
        h.at(300_000).await;
        let opens = scripted.opens();
        assert!((4..=12).contains(&opens.len()), "{name}: {opens:?}");
        let mut silent = false;
        for t in (300_000..360_000).step_by(500) {
            h.at(t).await;
            let s = h.devices().remove(0);
            match s.link {
                LinkState::Connected { .. } => {
                    silent = true;
                    assert!(matches!(s.silence, Silence::Silent { .. }), "{name}: {t}");
                }
                LinkState::Lost { .. } | LinkState::Reconnecting { .. } => {}
                other @ (LinkState::Connecting | LinkState::NotConnected { .. }) => {
                    panic!("{name}: {t}: {other:?}")
                }
            }
            assert!(s.battery.iter().all(|p| p.reading.value().is_none()));
        }
        assert!(silent, "{name}");
    }
}
