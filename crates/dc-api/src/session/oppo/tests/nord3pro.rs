//! `OnePlus` Nord Buds 3 Pro: Off is reported as `01`, the bit that sets it.
//!
//! provenance: observed, by third parties on their own earbuds: firmware 155.155, S1M0N38/opnb3p
//! `c034d1b`, `docs/wire.md` (Off reads `01`, Transparency `04`); chirag3082/nordbuds `4eba62d`,
//! `ProtocolTests.cs`. The other replies are laid out by hand.

use dc_protocol::oppo::models::NoiseMode;

use super::*;
use crate::oppo::OppoSetting;

/// The ids we ask for, in the row's order.
const IDS: [u8; 6] = [0x04, 0x11, 0x18, 0x06, 0x1b, 0x1d];

fn nord3pro() -> Script {
    let pairs: Vec<(u8, u8)> = IDS.iter().map(|id| (*id, 1)).collect();
    Script::head("OnePlus Nord Buds 3 Pro", [0x14, 0x44, 0x06])
        .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
        .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x04]))
        .push_step(step(0x010D, &feature_request(&IDS), &feature_reply(&pairs)))
        .push_step(step(0x010F, &[], &[0x00, 0x03]))
        .with_gestures()
}

#[tokio::test(start_paused = true)]
async fn transparency_is_read_and_off_is_confirmed_by_their_own_bits() {
    let mut off = step(0x0404, &[1, 1, 1], &[0]);
    off.at = Some(1000);
    let script = nord3pro()
        .push_step(off)
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 1]));
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Nord Buds 3 Pro"));
    assert_eq!(
        s.oppo.as_ref().unwrap().noise_control,
        confirmed(NoiseMode::Transparency, snapshot_at(110))
    );
    h.at(1000).await;
    let setting = OppoSetting::NoiseControl(NoiseMode::Off);
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        h.state.borrow().oppo.as_ref().unwrap().noise_control,
        confirmed(NoiseMode::Off, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
