//! The listening modes a v2 snapshot offers: what the write path accepts for the type in the
//! device's own T1 function list, and nothing for a type it does not write.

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

// our rules A10 and H3: a type whose write is not ported (19, adaptive ambient) or a list without
// noise control offers no mode, so a front end draws no control for it.
#[tokio::test(start_paused = true)]
async fn no_mode_is_offered_that_would_be_refused() {
    assert_eq!(modes_of(streams::XM5_ASM_NA, xm5()).await, []);
    assert_eq!(modes_of(streams::XM5_NO_ASM, xm5()).await, []);
}
