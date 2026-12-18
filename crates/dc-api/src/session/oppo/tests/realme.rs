//! realme Buds T300: a later realme row with the flat noise tree (Off bit 0, Transparency bit 1,
//! noise cancelling bit 3), realme Link's four presets at ids 0 to 3, and the switches `06 1B`.
//!
//! derived-private: PN-OPPO-120 (id `062412`, `ancModes`, `eqPresets` 101/0, 102/1, 103/2, 104/3,
//! `statusQuery` `05 06 1B`, `spatialToggle`), PN-OPPO-138 (owner line: noise control, low latency,
//! 3D audio, equalizer among others), PN-OPPO-142 (the four presets are Balanced, Deep Bass, Vocal and
//! Clear Bass at 0 to 3), PN-OPPO-103 (with `spatialToggle`, 3D audio is switch `1B` whatever the
//! bitmap), PN-OPPO-18 (game mode is `06` or `28` by a bitmap this app does not read), PN-OPPO-11
//! (product id `00 <id LE>`), PN-OPPO-12 (a SET is the slot's bit), PN-OPPO-13 (with no children a
//! report is the mode's own bit), PN-OPPO-16 (the preset id is the `0x0406` id), PN-OPPO-22 (the
//! switch read and write). The replies are laid out by hand from those; no byte was copied from our
//! encoder.

use dc_protocol::oppo::models::{Feature, NoiseMode, OppoEqPreset};

use super::*;
use crate::oppo::OppoSetting;

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

/// The ids we ask for, in `statusQuery` order.
const T300_IDS: [u8; 2] = [0x06, 0x1B];

impl Script {
    /// A Buds T300 (`062412`, reply `00 12 24 06`): noise cancelling (bit 3, `08`), preset id 2
    /// (Vocal), game mode off and 3D audio on.
    fn t300() -> Self {
        Self::head("Realme Buds T300", [0x12, 0x24, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(t300_switches(1))
            .push_step(step(0x010F, &[], &[0x00, 0x02]))
            .with_gestures()
    }
}

/// The switch read, with 3D audio at `spatial` and game mode off.
fn t300_switches(spatial: u8) -> Step {
    let pairs = [(0x06, 0), (0x1B, spatial)];
    step(0x010D, &feature_request(&T300_IDS), &feature_reply(&pairs))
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
fn t300_script_asks_the_typed_out_frames() {
    // 0x0103 product id reply, then the 0x010D read of two ids, seq 7.
    let text = Script::t300().text();
    assert!(text.contains("# model: Realme Buds T300\n"));
    assert!(text.contains("in aa 0b 00 00 03 81 03 04 00 00 12 24 06"));
    assert!(text.contains("out aa 0a 00 00 0d 01 07 03 00 02 06 1b"));
}

#[tokio::test(start_paused = true)]
async fn t300_is_recognised_as_realme_and_read() {
    let mut h = start(&Script::t300().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds T300"));
    assert_eq!(brand_of(&s), Some(Brand::Realme));
    let o = oppo(&s);
    // bit 3 is noise cancelling, with no levels on this tree
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::NoiseCancelling { level: None }, snapshot_at(110))
    );
    // preset id 2 is Vocal (realme Link's Clear Vocals)
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(150))
    );
    assert_eq!(o.game_mode, confirmed(false, snapshot_at(130)));
    assert_eq!(o.spatial_audio, confirmed(true, snapshot_at(130)));
    assert!(matches!(
        &o.in_ear_detection,
        Reading::Unsupported { reason } if reason == "not on Buds T300"
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn t300_transparency_sends_bit_1_and_confirms_on_it() {
    // SET slot 1 -> [01 01 02]; the earbuds report bit 1 -> [00 01 01 02]
    let script = Script::t300()
        .push_step(set_at(0x0404, &[1, 1, 2], &[0], 1000))
        .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 2]));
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
async fn t300_clear_bass_sends_id_3_and_confirms_on_it() {
    // 0406 [03] (slot 3, mode 104), then the preset read back as 3.
    let script = Script::t300()
        .push_step(set_at(0x0406, &[3], &[0], 1000))
        .push_step(step(0x010F, &[], &[0, 3]));
    let (h, outcome, s) = write(&script, OppoSetting::EqPreset(OppoEqPreset::ClearBass)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::ClearBass, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn t300_spatial_audio_off_is_confirmed_by_the_read_back() {
    // 0403 [1B 00], then the model's switch list again with `1B` off.
    let script = Script::t300()
        .push_step(set_at(0x0403, &[0x1B, 0], &[0], 1000))
        .push_step(t300_switches(0));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).spatial_audio, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn t300_game_mode_is_not_written() {
    let (h, outcome, _) = write(
        &Script::t300(),
        OppoSetting::Switch(Feature::GameMode, true),
    )
    .await;
    assert!(
        matches!(&outcome, Err(ApiError::NotSupported { reason }) if reason.contains("only reads")),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

impl Script {
    /// A Buds Wireless 3 with the private notes' id (`050812`, reply `00 12 08 05`; derived-private:
    /// PN-OPPO-147): the flat tree, noise cancelling on (bit 3), preset id 0, switches `06 11 1B`.
    fn wireless3_050812() -> Self {
        let pairs = [(0x06, 0), (0x11, 1), (0x1B, 1)];
        Self::head("Realme Buds Wireless 3", [0x12, 0x08, 0x05])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06, 0x11, 0x1B]),
                &feature_reply(&pairs),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x00]))
            .with_gestures()
    }
}

// Two rows are named Buds Wireless 3. The earbuds that report `050812` get that row: two buds and a
// case, its switches, and a 3D audio write (its owner line names 3D audio, PN-OPPO-148), which
// BudsLink's `200005` row would refuse (it only reads).
#[tokio::test(start_paused = true)]
async fn wireless3_050812_is_its_own_row_and_takes_a_write() {
    let mut h = start(&Script::wireless3_050812().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds Wireless 3"));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(
        crate::oppo::model(&s).map(|m| m.product_id),
        Some(0x05_0812)
    );
    assert_eq!(oppo(&s).product_id, Some(0x05_0812));
    assert_eq!(oppo(&s).spatial_audio, confirmed(true, snapshot_at(130)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let script = Script::wireless3_050812()
        .push_step(set_at(0x0403, &[0x1B, 0], &[0], 1000))
        .push_step(step(
            0x010D,
            &feature_request(&[0x06, 0x11, 0x1B]),
            &feature_reply(&[(0x06, 0), (0x11, 1), (0x1B, 0)]),
        ));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).spatial_audio, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The realme Buds T100, T110 and T01 answer with their own sequence number, not ours, and send `04` in
// the control byte (derived-private: PN-OPPO-144, PN-OPPO-150: a capture-backed note; no byte of a
// capture is in the notes, so the frames are laid out from that description). Pairing a reply by its
// command alone is what a public client does for every model (realme-buds-control, MIT,
// e0952011a13e, buds/device.py:190); this app does it only for these three models.
impl Script {
    /// A Buds T110 (`062812`, reply `00 12 28 06`): battery, then the switch `06` (game mode off).
    fn t110() -> Self {
        Self::head("Realme Buds T110", [0x12, 0x28, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06]),
                &feature_reply(&[(0x06, 0)]),
            ))
            .with_own_seq()
            .with_gestures()
    }

    /// A Buds T100 by its second id (`061412`, reply `00 12 14 06`): switches `06 09`.
    fn t100_second_id() -> Self {
        Self::head("Realme Buds T100", [0x12, 0x14, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06, 0x09]),
                &feature_reply(&[(0x06, 1), (0x09, 0)]),
            ))
            .with_own_seq()
            .with_gestures()
    }

    /// A Buds T01 (`064412`, reply `00 12 44 06`): switch `06`, then the preset (id 1, Balanced).
    fn t01() -> Self {
        Self::head("Realme Buds T01", [0x12, 0x44, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06]),
                &feature_reply(&[(0x06, 0)]),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            .with_own_seq()
            .with_gestures()
    }
}

/// The handshake and register replies carry the earbuds' number before any model is known, so the
/// session waits them out (5 s and 0.5 s): the product id goes out at 5.5 s.
const NAMED_AT: i64 = 5500;

#[test]
fn own_seq_replies_carry_another_number_and_control_04() {
    // product id request seq 3; the reply carries 83 and control 04
    let text = Script::t110().text();
    assert!(text.contains("out aa 07 00 00 03 01 03 00 00\n"));
    assert!(text.contains("in aa 0b 04 00 03 81 83 04 00 00 12 28 06"));
}

#[tokio::test(start_paused = true)]
async fn t110_answering_with_its_own_seq_is_recognised_and_read() {
    let mut h = start(&Script::t110().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds T110"));
    assert_eq!(
        *part_battery(&s, Part::Left),
        Reading::Value {
            value: battery(80, false),
            freshness: snapshot_at(NAMED_AT + 50)
        }
    );
    assert_eq!(
        oppo(&s).game_mode,
        confirmed(false, snapshot_at(NAMED_AT + 70))
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn t100_second_id_answering_with_its_own_seq_is_read() {
    let mut h = start(&Script::t100_second_id().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds T100"));
    let o = oppo(&s);
    assert_eq!(o.game_mode, confirmed(true, snapshot_at(NAMED_AT + 70)));
    assert_eq!(
        o.vocal_enhancement,
        confirmed(false, snapshot_at(NAMED_AT + 70))
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn t01_answering_with_its_own_seq_reads_its_preset() {
    let mut h = start(&Script::t01().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds T01"));
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::Balanced, snapshot_at(NAMED_AT + 90))
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The rule is the three models': a realme row that echoes our number (the T300) still drops a
// battery reply that carries another.
#[tokio::test(start_paused = true)]
async fn a_model_that_echoes_our_seq_still_drops_a_reply_with_another() {
    let mut script = Script::t300();
    script.step_mut(0x0106).reply_seq = 0x86;
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds T300"));
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Before the model is known only a product id that names one of the three is taken with another
// number: a T300's product id reply with another number is dropped, and the model stays unknown.
#[tokio::test(start_paused = true)]
async fn a_product_id_of_a_model_that_echoes_is_not_taken_with_another_number() {
    let mut again = step(0x0103, &[], &[]);
    again.reply = None;
    again.at = Some(5060);
    let mut script = Script::head("Realme Buds T300", [0x12, 0x24, 0x06])
        .push_step(again)
        .with_gestures();
    script.step_mut(0x0103).reply_seq = 0x83;
    let mut h = start(&script.text(), None).await;
    let s = h
        .until("no reply", |s| {
            s.oppo
                .as_ref()
                .is_some_and(|o| o.noise_control == Reading::Error(ReadError::NoReply))
        })
        .await;
    assert_eq!(s.model, Some(dc_protocol::oppo::models::FAMILY_LABEL));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
