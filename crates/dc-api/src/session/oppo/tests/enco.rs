//! OPPO Enco Free2: an OPPO-branded row with the flat noise tree (noise cancelling bit 0, Off bit
//! 1, Transparency bit 2), one preset of ours (Clear Vocals, id 2) and the switches `04 11 06`.
//!
//! derived-private: PN-OPPO-48 (the brand is written `OPPO`), PN-OPPO-68 (id `062010`, `ancModes`,
//! `eqPresets` 1/0, 2/1, 3/2, 4/3, `statusQuery` `05 04 0B 0C 11 06`), PN-OPPO-91 (owner line),
//! PN-OPPO-95 (mode 3 is Clear Vocals), PN-OPPO-11 (product id `00 <id LE>`), PN-OPPO-12 (a SET is
//! the slot's bit), PN-OPPO-13 (with no children a report is the parent's bit), PN-OPPO-22 (the
//! switch read and write). The replies are laid out by hand from those; no byte was copied from our
//! encoder.

use dc_protocol::oppo::models::{Feature, NoiseMode, OppoEqPreset};

use super::*;
use crate::oppo::OppoSetting;

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

/// The ids we ask for, in `statusQuery` order.
const FREE2_IDS: [u8; 3] = [0x04, 0x11, 0x06];

impl Script {
    /// An Enco Free2 (`062010`, reply `00 10 20 06`): Off (bit 1, `02`), preset id 2 (Clear
    /// Vocals), every switch on.
    fn free2() -> Self {
        Self::head("OPPO Enco Free2", [0x10, 0x20, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x02]))
            .push_step(free2_switches(1))
            .push_step(step(0x010F, &[], &[0x00, 0x02]))
            .with_gestures()
    }
}

/// The switch read, with in-ear detection at `wear` and the others on.
fn free2_switches(wear: u8) -> Step {
    let pairs = [(0x04, wear), (0x11, 1), (0x06, 1)];
    step(0x010D, &feature_request(&FREE2_IDS), &feature_reply(&pairs))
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
fn free2_script_asks_the_typed_out_frames() {
    // 0x0103 product id reply, then the 0x010D read of three ids, seq 7.
    let text = Script::free2().text();
    assert!(text.contains("# model: OPPO Enco Free2\n"));
    assert!(text.contains("in aa 0b 00 00 03 81 03 04 00 00 10 20 06"));
    assert!(text.contains("out aa 0b 00 00 0d 01 07 04 00 03 04 11 06"));
}

#[tokio::test(start_paused = true)]
async fn free2_is_recognised_as_oppo_and_read() {
    let mut h = start(&Script::free2().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Enco Free2"));
    assert_eq!(brand_of(&s), Some(Brand::Oppo));
    let o = oppo(&s);
    // bit 1 is Off on this tree
    assert_eq!(o.noise_control, confirmed(NoiseMode::Off, snapshot_at(110)));
    // preset id 2 is Clear Vocals on this model
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(150))
    );
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(130)));
    assert_eq!(o.dual_connection, confirmed(true, snapshot_at(130)));
    assert_eq!(o.game_mode, confirmed(true, snapshot_at(130)));
    assert!(matches!(
        &o.spatial_audio,
        Reading::Unsupported { reason } if reason == "not on Enco Free2"
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn free2_transparency_sends_bit_2_and_confirms_on_it() {
    // SET slot 2 -> [01 01 04]; the earbuds report bit 2 -> [00 01 01 04]
    let script = Script::free2()
        .push_step(set_at(0x0404, &[1, 1, 4], &[0], 1000))
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 4]));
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
async fn free2_in_ear_detection_off_is_confirmed_by_the_read_back() {
    // 0403 [04 00], then the model's switch list again with `04` off.
    let script = Script::free2()
        .push_step(set_at(0x0403, &[0x04, 0], &[0], 1000))
        .push_step(free2_switches(0));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::InEarDetection, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).in_ear_detection,
        confirmed(false, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn free2_equalizer_is_changed_and_game_mode_is_not() {
    // The Enco Free2's owner line does not name low latency (derived-private: PN-OPPO-91), so its game mode is
    // not left to the link.
    // provenance: derived-doc: design/mock/NOTES.md, "every other confirmed model" (the approved text).
    let why = "not confirmed on this model yet, so Device Center only shows it";
    let game = OppoSetting::Switch(Feature::GameMode, false);
    let (h, outcome, _) = write(&Script::free2(), game).await;
    assert!(
        matches!(&outcome, Err(ApiError::NotSupported { reason }) if *reason == why),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    // "Classic" is 0: Omega-Destroyer/PairFree 629c134, `data/oneplus/devices.json` L1622-L1643.
    let script = Script::free2()
        .push_step(set_at(0x0406, &[0], &[0], 1000))
        .push_step(step(0x010F, &[], &[0, 0]));
    let (h, outcome, _) = write(&script, OppoSetting::EqPreset(OppoEqPreset::Classic)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

impl Script {
    /// An Enco Buds (`062410`, reply `00 10 24 06`): no noise control, no preset of ours and no
    /// switch, so the session asks for the battery only (derived-private: PN-OPPO-64; game mode is
    /// left out, PN-OPPO-102).
    fn enco_buds() -> Self {
        Self::head("OPPO Enco Buds", [0x10, 0x24, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .with_gestures()
    }
}

// A row with nothing to set: the read settles on the battery alone (no 0x010C, 0x010D or 0x010F
// goes out), the settings show as not on the model, and a write is refused before any byte.
#[tokio::test(start_paused = true)]
async fn enco_buds_reads_the_battery_and_writes_nothing() {
    let mut h = start(&Script::enco_buds().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Enco Buds"));
    assert_eq!(brand_of(&s), Some(Brand::Oppo));
    let o = oppo(&s);
    assert!(matches!(
        &o.noise_control,
        Reading::Unsupported { reason } if reason == "not on Enco Buds"
    ));
    assert!(matches!(
        &o.eq_preset,
        Reading::Unsupported { reason } if reason == "not on Enco Buds"
    ));
    // The entry lists game mode `06`, whose push has its state in byte 3 here; left out on purpose
    // (derived-private: PN-OPPO-64, PN-OPPO-102): not ported yet, since 2026-12-17 (it read "not on
    // Enco Buds" before): the source lists it, so it is not missing.
    assert!(matches!(
        &o.game_mode,
        Reading::Unsupported { reason } if reason == "not supported yet"
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let (h, outcome, _) = write(
        &Script::enco_buds(),
        OppoSetting::Switch(Feature::GameMode, true),
    )
    .await;
    assert!(
        matches!(
            &outcome,
            Err(ApiError::NotSupported { .. } | ApiError::FeatureNotOnModel { .. })
        ),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// Rows that have an equalizer but no preset of ours (derived-private: PN-OPPO-187, PN-OPPO-210, PN-OPPO-211,
/// PN-OPPO-214, PN-OPPO-216, PN-OPPO-95; the realme two: Omega-Destroyer/PairFree 629c134,
/// `data/oneplus/realme.json` L10861-L10878 and L11154-L11171).
const EQ_NOT_PORTED: [&str; 7] = [
    "Enco X2",
    "Enco X3s",
    "Enco Free4 Dynaudio",
    "Enco Air5s（星光版）",
    "Enco Buds3s",
    "Buds Air 3",
    "Buds Air 3 Neo",
];

/// The reason the equalizer of those rows reads and is refused with.
const NOT_PORTED: &str = "this model's equalizer presets are not supported yet";

impl Script {
    /// An Enco X (`061410`, reply `00 10 14 06`): the light/deep noise tree reporting Off (`01`),
    /// in-ear detection and high-quality audio on; preset id 1 (derived-private: PN-OPPO-71).
    fn enco_x() -> Self {
        Self::head("OPPO Enco X", [0x10, 0x14, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x01]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x04, 0x18]),
                &feature_reply(&[(0x04, 1), (0x18, 1)]),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            .with_gestures()
    }
}

// Since 2026-12-17, an equalizer the model has is never shown as "not on <model>". These rows
// read it as unsupported because its presets are not ported yet, and `dcx set` refuses with
// the same words before any byte goes out.
#[test]
fn an_unported_equalizer_is_not_said_to_be_missing() {
    for name in EQ_NOT_PORTED {
        let model = dc_protocol::oppo::models::all_models()
            .find(|m| m.name == name)
            .unwrap();
        let o = crate::oppo::OppoReadings::for_model(Some(model), &ReadError::NotConnected);
        assert!(
            matches!(&o.eq_preset, Reading::Unsupported { reason } if reason == NOT_PORTED),
            "{name}: {:?}",
            o.eq_preset
        );
    }
}

// The names and numbers: Omega-Destroyer/PairFree 629c134, `data/oneplus/devices.json` L900-L917 (0 Default, 1
// Dynaudio Simple & Clear, 2 Dynaudio Warm & Soft). A change counts once the read says it.
#[tokio::test(start_paused = true)]
async fn enco_x_equalizer_is_read_by_name_and_changed() {
    let mut h = start(&Script::enco_x().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Enco X"));
    assert_eq!(
        oppo(&s).eq_preset.value().map(|v| *v.shown()),
        Some(OppoEqPreset::DynaudioSimpleClear)
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let warm = OppoSetting::EqPreset(OppoEqPreset::DynaudioWarmSoft);
    let script = Script::enco_x()
        .push_step(set_at(0x0406, &[2], &[0], 1000))
        .push_step(step(0x010F, &[], &[0, 2]));
    let (h, outcome, s) = write(&script, warm).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::DynaudioWarmSoft, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    // A preset of another model is refused before any byte.
    let other = OppoSetting::EqPreset(OppoEqPreset::Balanced);
    let (h, outcome, _) = write(&Script::enco_x(), other).await;
    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Real OPPO Enco Buds2 answer `0103` with `060C12`, the realme Buds Q2s' id (spizganed/QuickBuds 129430c,
// docs/OPPO-PROTOCOL.md L1113 and L1123; JASSIJAWA/oppo-enco-buds2-windows-dashboard 345bf5c, opov1_client.py L41).
// The exact Bluetooth name tells them apart; with any other name the id decides.
#[tokio::test(start_paused = true)]
async fn an_enco_buds2_that_answers_with_the_q2s_id_is_an_enco_buds2() {
    let buds2 = |name| {
        Script::head(name, [0x12, 0x0C, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06]),
                &feature_reply(&[(0x06, 0)]),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            // The gesture read of the Enco Buds2's row; the Q2s' has none.
            .push_step(step(0x0108, &[], &gesture_reply(&SYNTHETIC_TABLE)))
    };
    let named = |name: &'static str| {
        let script = buds2("OPPO Enco Buds2");
        let mut seed = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([7; 16]),
            Some(name.to_owned()),
            Some(crate::oppo::FAMILY_LABEL),
            Some(dc_core::DeviceClass::Earbuds),
        );
        crate::oppo::oppo_unreadable(&mut seed, &ReadError::NotConnected);
        async move { start_after(seed, &script.text(), None).await }
    };
    let mut h = named("OPPO Enco Buds2").await;
    let s = h.init_done().await;
    assert_eq!(
        (s.model, brand_of(&s)),
        (Some("Enco Buds2"), Some(Brand::Oppo))
    );
    assert_eq!(
        oppo(&s).eq_preset.value().map(|v| *v.shown()),
        Some(OppoEqPreset::BassBoost)
    );
    let h = named("My buds").await;
    h.at(1000).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        (s.model, brand_of(&s)),
        (Some("Buds Q2s"), Some(Brand::Realme))
    );
}
