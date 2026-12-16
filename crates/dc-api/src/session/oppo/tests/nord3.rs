//! `OnePlus` Nord Buds 3: an added row with a flat noise tree (noise cancelling bit 0, Off bit 1,
//! Transparency bit 2) and presets numbered 3 to 5.
//!
//! derived-private: PN-OPPO-4 (id `065014`, the flat `ancModes`, `eqPresets` 11/3, 14/4, 12/5,
//! `statusQuery` `05 0B 11 06 1B 1D`), PN-OPPO-11 (product id `00 <id LE>`), PN-OPPO-12 (a SET is the
//! slot's bit), PN-OPPO-13 (with no children a report is the parent's bit), PN-OPPO-15 (the report
//! is a little-endian number), PN-OPPO-22 (the switch read). The replies are laid out by hand from
//! those; no byte was copied from our encoder.

use dc_protocol::oppo::models::{Feature, NoiseMode, OppoEqPreset};

use super::*;
use crate::oppo::OppoSetting;

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

/// The ids we ask for, in `statusQuery` order.
const NORD3_IDS: [u8; 4] = [0x11, 0x06, 0x1b, 0x1d];

impl Script {
    /// A Nord Buds 3 (`065014`, reply `00 14 50 06`): Off (bit 1, `02`), preset id 3 (Balanced),
    /// every switch on.
    fn nord3() -> Self {
        let pairs: Vec<(u8, u8)> = NORD3_IDS.iter().map(|id| (*id, 1)).collect();
        Self::head("OnePlus Nord Buds 3", [0x14, 0x50, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x02]))
            .push_step(step(
                0x010D,
                &feature_request(&NORD3_IDS),
                &feature_reply(&pairs),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x03]))
    }
}

fn set_at(command: u16, payload: &[u8], ack: &[u8], at: u64) -> Step {
    let mut s = step(command, payload, ack);
    s.at = Some(at);
    s
}

async fn write(
    script: &Script,
    setting: OppoSetting,
) -> (Harness, Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    let s = h.state.borrow().clone();
    (h, outcome, s)
}

#[test]
fn nord3_script_asks_the_typed_out_frames() {
    // 0x0103 product id reply, then the 0x010D read of four ids, seq 7.
    let text = Script::nord3().text();
    assert!(text.contains("# model: OnePlus Nord Buds 3\n"));
    assert!(text.contains("in aa 0b 00 00 03 81 03 04 00 00 14 50 06"));
    assert!(text.contains("out aa 0c 00 00 0d 01 07 05 00 04 11 06 1b 1d"));
}

#[tokio::test(start_paused = true)]
async fn nord3_is_recognised_and_read() {
    let mut h = start(&Script::nord3().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Nord Buds 3"));
    assert_eq!(brand_of(&s), Some(Brand::OnePlus));
    let o = oppo(&s);
    // bit 1 is Off on this tree (on Buds 4 it is noise cancelling)
    assert_eq!(o.noise_control, confirmed(NoiseMode::Off, snapshot_at(110)));
    // preset id 3 is Balanced on this model
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Balanced, snapshot_at(150))
    );
    assert_eq!(o.game_mode, confirmed(true, snapshot_at(130)));
    assert_eq!(o.spatial_audio, confirmed(true, snapshot_at(130)));
    assert_eq!(o.dynamic_bass, confirmed(true, snapshot_at(130)));
    assert_eq!(o.dual_connection, confirmed(true, snapshot_at(130)));
    assert!(matches!(
        &o.in_ear_detection,
        Reading::Unsupported { reason } if reason == "not on Nord Buds 3"
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord3_noise_cancelling_sends_bit_0_and_confirms_on_it() {
    // SET slot 0 -> [01 01 01]; the earbuds report bit 0 -> [00 01 01 01]
    let script = Script::nord3()
        .push_step(set_at(0x0404, &[1, 1, 1], &[0], 1000))
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 1]));
    let nc = NoiseMode::NoiseCancelling { level: None };
    let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(nc)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).noise_control, confirmed(nc, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord3_game_mode_is_written() {
    // 0403 [06 00], then the switch read answers 06 = 0
    let pairs: Vec<(u8, u8)> = NORD3_IDS
        .iter()
        .map(|id| (*id, u8::from(*id != 0x06)))
        .collect();
    let script = Script::nord3()
        .push_step(set_at(0x0403, &[0x06, 0], &[0], 1000))
        .push_step(step(
            0x010D,
            &feature_request(&NORD3_IDS),
            &feature_reply(&pairs),
        ));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::GameMode, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).game_mode, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord3_equalizer_and_bass_boost_are_not_written() {
    for setting in [
        OppoSetting::EqPreset(OppoEqPreset::Bass),
        OppoSetting::Switch(Feature::DynamicBass, false),
    ] {
        let (h, outcome, _) = write(&Script::nord3(), setting).await;
        assert!(
            matches!(&outcome, Err(ApiError::NotSupported { reason }) if reason.contains("only reads")),
            "{outcome:?}"
        );
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}
