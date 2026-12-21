//! [`gfps_can_set`] answers as the session does: same report, same refusal, nothing sent.

use super::ordering::{rig, settled};
use super::*;
use crate::{GfpsSetting, gfps_can_set};

// derived-upstream: gfpsSocket.js:_parseData :129-149 (byte 1 is what the device offers, byte 2 what it
// accepts now), c7d169b; the flags are our synthetic inputs. The errors are the ones `writes.rs` and
// `confirm.rs` already expect of the session
#[tokio::test(start_paused = true)]
async fn the_gate_refuses_what_the_session_refuses() {
    use AncState::{Adaptive, NoiseCancelling, Off, Transparency};
    let refused = || {
        Err(ApiError::Refused {
            reason: "the device does not allow this change right now; it may have to be worn",
        })
    };
    let absent = |feature| {
        Err(ApiError::FeatureNotOnModel {
            feature,
            model: "Fast Pair device",
        })
    };
    // offers off, transparency and noise cancelling (a8), accepts off and transparency now (a0)
    let mut r = rig().await;
    r.receive(raw(&Frame {
        group: 0x08,
        code: 0x13,
        payload: vec![0x01, 0xa8, 0xa0, 0x20],
    }))
    .await;
    let s = r.snapshot();
    let ask = |target| gfps_can_set(&s, GfpsSetting::NoiseControl(target));
    assert_eq!(ask(Off), Ok(()));
    assert_eq!(ask(Transparency), Ok(()));
    assert_eq!(ask(NoiseCancelling), refused());
    assert_eq!(ask(Adaptive), absent("adaptive noise control"));
    assert_eq!(
        ask(AncState::Unknown(0x01)),
        Err(ApiError::InvalidValue {
            what: "noise control state"
        })
    );
    for target in [NoiseCancelling, Adaptive, AncState::Unknown(0x01)] {
        let answer = settled(r.set(target).await).expect("refused at once");
        assert_eq!(answer.map(drop), ask(target), "{target:?}");
        assert_eq!(r.sent(), None, "nothing is sent for {target:?}");
    }
    // one the gate allows is sent
    assert!(settled(r.set(Transparency).await).is_none());
    assert!(r.sent().is_some());
}

// our rule A1: with no report there is nothing to build a change on
#[test]
fn nothing_reported_is_not_known() {
    let s = gfps_snapshot(DeviceId::from_bytes(ID), None);
    assert_eq!(
        gfps_can_set(&s, GfpsSetting::NoiseControl(AncState::Off)),
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
}
