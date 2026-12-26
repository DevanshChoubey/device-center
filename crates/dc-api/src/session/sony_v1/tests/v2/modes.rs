//! The listening modes a v2 snapshot offers: what the write path accepts for the type in the
//! device's own T1 function list, and nothing for a type it does not write.

use super::write::adaptive_session;
use super::*;

async fn modes_of(text: &str, model: &'static ModelEntry) -> &'static [ListeningMode] {
    let mut h = start_v2(text, model, None).await;
    hosts_done(&mut h).await.listening_modes
}

// derived-upstream: sonySocketV2.js _getCurrentState :1421-1434 (the T1 id picks the type: 6b is
// 17, 68 is 15) and setAmbientSoundControl :413-450 (17 has on and ambient, 15 adds the wind
// byte), BudsLink c7d169b. The XM5 stream lists 6b, the WF-1000XM5 stream 68.
#[tokio::test(start_paused = true)]
async fn the_devices_own_list_decides_the_modes() {
    use ListeningMode::{Ambient, NoiseCancelling, Off, Wind};
    assert_eq!(
        modes_of(XM5_INIT, xm5()).await,
        [NoiseCancelling, Ambient, Off]
    );
    assert_eq!(
        modes_of(WF_INIT, wf()).await,
        [NoiseCancelling, Wind, Ambient, Off]
    );
}

// provenance: ours (rule A2): the WH-1000XM6's type 19 is written, and its modes are offered from
// the reply to 66 19 on, which carries the bytes a write sends back. So are the WF-1000XM6's since
// 2026-12-25 and the LinkBuds Fit's since 2026-12-26 (`dc_protocol::sony::rests_on`); a WF-1000XM5 with the same list offers none.
#[tokio::test(start_paused = true)]
async fn the_xm6_models_offer_their_modes_and_another_does_not() {
    use ListeningMode::{Ambient, NoiseCancelling, Off};
    let mut h = start_v2(&xm6_init(), model("WH-1000XM6"), None).await;
    let s = hosts_done(&mut h).await;
    assert_eq!(s.listening_modes, [NoiseCancelling, Ambient, Off]);
    assert_eq!(crate::sony::refuses_listening(&s), None);
    for (name, modes) in [
        ("WH-1000XM6", 3),
        ("WF-1000XM6", 3),
        ("LinkBuds Fit", 3),
        ("WF-1000XM5", 0),
    ] {
        let mut session = adaptive_session(model(name));
        assert!(session.state.borrow().listening_modes.is_empty(), "{name}");
        session.apply_payload(
            MessageType::Command1,
            &[0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00],
        );
        assert_eq!(
            session.state.borrow().listening_modes.len(),
            modes,
            "{name}"
        );
        // A sensitivity no source names cannot be sent back, so nothing is offered again.
        session.apply_payload(
            MessageType::Command1,
            &[0x69, 0x19, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x03],
        );
        assert!(session.state.borrow().listening_modes.is_empty(), "{name}");
    }
}

// our rules A10 and H3: a type whose write is not ported (19, adaptive ambient) or a list without
// noise control offers no mode, so a front end draws no control for it.
#[tokio::test(start_paused = true)]
async fn no_mode_is_offered_that_would_be_refused() {
    assert_eq!(modes_of(streams::XM5_ASM_NA, xm5()).await, []);
    assert_eq!(modes_of(streams::XM5_NO_ASM, xm5()).await, []);
}
