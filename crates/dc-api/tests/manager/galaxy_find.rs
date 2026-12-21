//! Find my earbuds on Galaxy Buds through the device manager: `set` never starts it, so neither does
//! the control channel; only `find_earbuds` with a confirmation for this device and
//! [`FIND_EFFECT`] does (rule A4).

use dc_api::oppo::{FIND_NEEDS_CONFIRMATION, FindAction};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{
    ApiError, Confirmation, FIND_EFFECT, FORGET_EFFECT, GalaxySetting, Setting, WriteOutcome,
};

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
