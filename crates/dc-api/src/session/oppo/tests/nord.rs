//! `OnePlus` Nord Buds 4 and Nord Buds 4 Pro: the two rows taken from `QuickBuds`.
//!
//! derived-upstream: `spizganed/QuickBuds`, commit 3f8e25c1fc953fd3683fa88a00d6a5ba7d28bf08,
//! app/src/main/assets/models.json :136 (066814) and :140 (067014) ([VENDOR]: ids, `ancModes`,
//! `eqPresets`, `statusQuery`), docs/OPPO-PROTOCOL.md (frame layout section 2, product id :316,
//! noise reply :657 and push :482, report bits :690-700, all [CAPTURE] on Buds 4; the 0x0406 preset
//! id :966, [VENDOR]; the Pro's noise bits :687 and switch ids :917, [FIRMWARE]) and core/src/cmd.rs
//! (`anc_set` :84-91, `eq_select` :108, `features` :75). The replies are laid out by hand from
//! those; no byte was copied from our encoder.

use dc_core::ReadError;
use dc_protocol::oppo::models::{AncLevel, Feature, NoiseMode, OppoEqPreset};

use super::*;
use crate::oppo::OppoSetting;

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

fn unsupported<T>(r: &Reading<T>, reason: &str) -> bool {
    matches!(r, Reading::Unsupported { reason: got } if got == reason)
}

/// The Nord Buds 4 ids we ask for, in `statusQuery` order.
const NORD4_IDS: [u8; 4] = [0x04, 0x11, 0x1b, 0x1d];
/// The Nord Buds 4 Pro ids we ask for.
const NORD4_PRO_IDS: [u8; 5] = [0x04, 0x11, 0x18, 0x1b, 0x1d];

impl Script {
    /// A Nord Buds 4 (`067014`, reply `00 14 70 06`): Off reported in one byte, Clear Vocals, then
    /// a push of Smart in two bytes.
    fn nord4() -> Self {
        let pairs: Vec<(u8, u8)> = NORD4_IDS.iter().map(|id| (*id, 1)).collect();
        let mut script = Self::head("OnePlus Nord Buds 4", [0x14, 0x70, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(step(
                0x010D,
                &feature_request(&NORD4_IDS),
                &feature_reply(&pairs),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x01]));
        script
            .pushes
            .push((900, raw(0x0204, 0, &[3, 1, 1, 0x80, 0x00])));
        script
    }

    /// A Nord Buds 4 Pro (`066814`, reply `00 14 68 06`): Transparency, preset id 1 (Bass on this
    /// model).
    fn nord4_pro() -> Self {
        let pairs: Vec<(u8, u8)> = NORD4_PRO_IDS.iter().map(|id| (*id, 0)).collect();
        Self::head("OnePlus Nord Buds 4 Pro", [0x14, 0x68, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x00, 0x01]))
            .push_step(step(
                0x010D,
                &feature_request(&NORD4_PRO_IDS),
                &feature_reply(&pairs),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
    }
}

/// A SET step answered by `ack`, sent at `at`.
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
fn nord_scripts_ask_the_typed_out_frames() {
    // 0x0103 product id read, then the 0x010D read of the Nord Buds 4 ids (count 4), seq 7.
    let text = Script::nord4().text();
    assert!(text.contains("# model: OnePlus Nord Buds 4\n"));
    assert!(text.contains("in aa 0b 00 00 03 81 03 04 00 00 14 70 06"));
    assert!(text.contains("out aa 0c 00 00 0d 01 07 05 00 04 04 11 1b 1d"));
}

#[tokio::test(start_paused = true)]
async fn nord4_reads() {
    let mut h = start(&Script::nord4().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Nord Buds 4"));
    assert_eq!(brand_of(&s), Some(Brand::OnePlus));
    let o = oppo(&s);
    // report bit 3 (Off's child) in one byte
    assert_eq!(o.noise_control, confirmed(NoiseMode::Off, snapshot_at(110)));
    // preset id 1 is Clear Vocals on this model (models.json :140 {mode 14, slot 1})
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(150))
    );
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(130)));
    assert_eq!(o.spatial_audio, confirmed(true, snapshot_at(130)));
    assert_eq!(o.dynamic_bass, confirmed(true, snapshot_at(130)));
    assert_eq!(o.dual_connection, confirmed(true, snapshot_at(130)));
    assert!(unsupported(&o.game_mode, "not on Nord Buds 4"));
    assert!(unsupported(&o.high_res, "not on Nord Buds 4"));
    assert!(unsupported(&o.bass_level, "not on Nord Buds 4"));
    // the push at 900: Smart (bit 7) in two bytes
    let s = h
        .until("the noise push", |s| {
            matches!(
                oppo(s).noise_control,
                Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                }
            )
        })
        .await;
    assert_eq!(
        oppo(&s).noise_control,
        confirmed(
            NoiseMode::NoiseCancelling {
                level: Some(AncLevel::Auto)
            },
            live_at(900)
        )
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord4_pro_reads() {
    let mut h = start(&Script::nord4_pro().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Nord Buds 4 Pro"));
    assert_eq!(brand_of(&s), Some(Brand::OnePlus));
    let o = oppo(&s);
    // report bit 8 (Transparency's child), two bytes
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::Transparency, snapshot_at(110))
    );
    // preset id 1 is Bass on the Pro (models.json :136 {mode 12, slot 1})
    assert_eq!(o.eq_preset, confirmed(OppoEqPreset::Bass, snapshot_at(150)));
    assert_eq!(o.high_res, confirmed(false, snapshot_at(130)));
    assert!(unsupported(&o.game_mode, "not on Nord Buds 4 Pro"));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord4_transparency_confirms_on_the_reported_bit() {
    // SET slot 2 -> [01 01 04]; the earbuds report bit 8 -> [00 01]
    let script = Script::nord4()
        .push_step(set_at(0x0404, &[1, 1, 4], &[0], 1000))
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 0, 1]));
    let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(NoiseMode::Transparency)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).noise_control,
        confirmed(NoiseMode::Transparency, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord4_read_back_of_the_set_bit_is_not_a_confirmation() {
    // Local design: [04] is the SET bit (Transparency's parent slot). QuickBuds would read it as
    // Transparency (AncModes.kt :64); this table names only the report children OPPO-PROTOCOL.md
    // :690-700 lists, so it is an invalid value and the write is not confirmed.
    let script = Script::nord4()
        .push_step(set_at(0x0404, &[1, 1, 4], &[0], 1000))
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 4]));
    let (_h, outcome, s) = write(&script, OppoSetting::NoiseControl(NoiseMode::Transparency)).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        oppo(&s).noise_control,
        Reading::Error(ReadError::InvalidValue {
            what: "noise control",
            raw: 4
        })
    );
}

#[tokio::test(start_paused = true)]
async fn nord4_pro_bass_preset_sends_its_own_id() {
    // Bass is slot 1 on the Pro: 0406 [01]
    let script = Script::nord4_pro()
        .push_step(set_at(0x0406, &[1], &[0], 1000))
        .push_step(step(0x010F, &[], &[0, 1]));
    let (h, outcome, s) = write(&script, OppoSetting::EqPreset(OppoEqPreset::Bass)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::Bass, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord4_game_mode_and_bass_switch_are_not_written() {
    let (h, outcome, _) = write(
        &Script::nord4(),
        OppoSetting::Switch(Feature::GameMode, true),
    )
    .await;
    assert_eq!(
        outcome,
        Err(ApiError::FeatureNotOnModel {
            feature: "game mode",
            model: "Nord Buds 4"
        })
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    let (h, outcome, _) = write(
        &Script::nord4(),
        OppoSetting::Switch(Feature::DynamicBass, false),
    )
    .await;
    assert!(
        matches!(outcome, Err(ApiError::NotSupported { reason }) if reason.contains("Nord Buds 4")),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
