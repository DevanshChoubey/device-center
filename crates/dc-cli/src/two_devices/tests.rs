//! The question before two devices at once is turned off, on a scripted terminal: only a typed yes sends it.
//!
//! Provenance: the facts' layout is `dcx pair`'s; the effect is dc-api's (`bose_asks_first`, whose tests name its
//! sources). Snapshots are synthetic.

#![allow(clippy::unwrap_used, reason = "test helpers outside #[test] functions")]

use std::io;

use dc_api::DeviceManager;
use dc_api::bose::BoseSetting;

use super::*;
use crate::find::tests::{Fake, never, replayed};

const HEADPHONES: &str =
    include_str!("../../../dc-api/tests/fixtures/qc_ultra_headphones_init_derived.txt");

async fn headphones() -> (DeviceManager, DeviceSnapshot) {
    let (m, _) = replayed(HEADPHONES).await;
    let s = m.devices().first().cloned().unwrap();
    (m, s)
}

#[tokio::test(start_paused = true)]
async fn only_a_yes_turns_it_off() {
    let (_m, s) = headphones().await;
    let effect = effect(&s, Setting::Bose(BoseSetting::Multipoint(false))).unwrap();
    for (answer, sent) in [
        (Ok("y".to_owned()), true),
        (Ok("YES".to_owned()), true),
        (Ok(String::new()), false),
        (Ok("n".to_owned()), false),
        (Err(io::ErrorKind::UnexpectedEof.into()), false),
    ] {
        let mut t = Fake::answering(vec![answer]);
        assert_eq!(ask(&s, effect, &mut t, never()).await, sent);
        for fact in [
            "Device    Harbour Cans\n",
            "QuietComfort Ultra Headphones\n",
            "It disconnects the other device, and that can be this computer.\n",
            "Turn it off on Harbour Cans now? [y/N] ",
        ] {
            assert!(t.out.contains(fact), "{}", t.out);
        }
        assert_eq!(t.out.contains("Nothing was sent."), !sent);
    }
    let mut t = Fake::answering(vec![Ok("y".to_owned())]);
    let fired = Interrupt::new(std::future::ready(()));
    assert!(!ask(&s, effect, &mut t, fired).await, "Ctrl-C wins");
}

#[tokio::test(start_paused = true)]
async fn turning_it_on_is_not_asked() {
    let (_m, s) = headphones().await;
    for setting in [
        BoseSetting::Multipoint(true),
        BoseSetting::AutoAnswer(false),
    ] {
        assert_eq!(effect(&s, Setting::Bose(setting)), None);
    }
}
