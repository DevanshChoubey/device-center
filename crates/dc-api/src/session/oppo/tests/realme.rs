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

use dc_core::DeviceClass;
use dc_protocol::oppo::guard::{
    CAPS_DISPUTED, CAPS_NOT_READ, FIND_CAPS_NOT_READ, FIND_NOT_NAMED, NO_FIND, NO_SWITCH_SET,
};
use dc_protocol::oppo::models::{AncLevel, Feature, NoiseMode, OppoEqPreset};

use super::nord3::{AIR7_PRO_BITMAP, BUDS4_BITMAP};
use super::*;
use crate::SettingsSupport;
use crate::oppo::{FindAction, OppoSetting, SPEAKER_NOT_SUPPORTED};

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
        matches!(&outcome, Err(ApiError::NotSupported { reason }) if *reason == "the earbuds have not said yet how they switch it, so Device Center only shows it"),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

impl Script {
    /// A Buds Wireless 3 with the private notes' id (`050812`, reply `00 12 08 05`; derived-private:
    /// PN-OPPO-147): the flat tree, noise cancelling on (bit 3), preset id 0, switches `06 11 1B`.
    fn wireless3_050812() -> Self {
        let pairs = [(0x06, 0), (0x11, 1), (0x1B, 1), (0x1D, 0)];
        Self::head("Realme Buds Wireless 3", [0x12, 0x08, 0x05])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06, 0x11, 0x1B, 0x1D]),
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
            &feature_request(&[0x06, 0x11, 0x1B, 0x1D]),
            &feature_reply(&[(0x06, 0), (0x11, 1), (0x1B, 0), (0x1D, 0)]),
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

    /// A Buds T01 (`064412`, reply `00 12 44 06`): switch `06`, then the preset (id 1, not named).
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
    // provenance: derived-upstream: PairFree data/oneplus/realme.json calls id 1 Bass Boost+, the
    // private notes Balanced (PN-OPPO-114): the id is shown, not a name.
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::Unknown(1), snapshot_at(NAMED_AT + 90))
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

// The rest of what the OnePlus and OPPO rows' sessions are checked for, on confirmed realme rows. The
// bitmaps are captures of other models, used for the bits they carry (see `nord3`); every reply is
// synthetic, laid out by hand from the notes each test names.

/// `script` with `bitmap` as the handshake answer.
fn with_bitmap(mut script: Script, bitmap: &[u8]) -> Script {
    script.reply(0x0100, bitmap);
    script
}

/// The write is refused for `why` and nothing goes out for it.
async fn refused(script: &Script, setting: OppoSetting, why: &str) {
    let (h, outcome, _) = write(script, setting).await;
    assert!(
        matches!(&outcome, Err(ApiError::NotSupported { reason }) if *reason == why),
        "{setting:?}: {outcome:?}"
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: PN-OPPO-138 (the T300's owner line names low latency), PN-OPPO-18, PN-OPPO-245:
// game mode `06` is written where the link's bitmap has bit 7 and neither bit 41 nor 49 (the Air7
// Pro's capture): `0403 [06 01]`, then the switch read gives the new value.
#[tokio::test(start_paused = true)]
async fn t300_game_mode_is_written_where_the_bitmap_settles_it() {
    let script = with_bitmap(Script::t300(), &AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x06, 1], &[0], 1000))
        .push_step(step(
            0x010D,
            &feature_request(&T300_IDS),
            &feature_reply(&[(0x06, 1), (0x1B, 1)]),
        ));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::GameMode, true)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).game_mode, confirmed(true, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The Buds 4's capture has bit 41 set, so the switch is disputed; a bitmap with bit 7 clear lists no
// switch changes; a handshake refused with a status gives no bitmap. Nothing goes out in any case.
#[tokio::test(start_paused = true)]
async fn t300_game_mode_is_refused_where_the_bitmap_does_not_settle_it() {
    let mut no_bit7 = AIR7_PRO_BITMAP;
    no_bit7[1] &= !0x80;
    let cases: [(&[u8], &str); 3] = [
        (&BUDS4_BITMAP, CAPS_DISPUTED),
        (&no_bit7, NO_SWITCH_SET),
        (&[0x01], CAPS_NOT_READ),
    ];
    for (bitmap, why) in cases {
        refused(
            &with_bitmap(Script::t300(), bitmap),
            OppoSetting::Switch(Feature::GameMode, true),
            why,
        )
        .await;
    }
}

// derived-private: PN-OPPO-103, PN-OPPO-105: on a realme model with `spatialToggle` 3D audio is switch
// `1B` whatever the bitmap says. The Air7 Pro's capture has bit 47 set, which refuses it on the Nord
// Buds 3 (`nord3_spatial_audio_follows_the_bitmap`) and must not here.
#[tokio::test(start_paused = true)]
async fn t300_spatial_audio_is_written_whatever_the_bitmap_says() {
    let script = with_bitmap(Script::t300(), &AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x1B, 0], &[0], 1000))
        .push_step(t300_switches(0));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).spatial_audio, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: PN-OPPO-138 (the T300's line names find my earbuds), PN-OPPO-420 (`0400 <01|00>`,
// acknowledged with `00`), PN-OPPO-421 (bit 5). The T200 Lite's line leaves find out (PN-OPPO-137).
#[tokio::test(start_paused = true)]
async fn find_is_sent_to_a_named_realme_row_and_to_no_other() {
    for (action, byte) in [(FindAction::Start, 1), (FindAction::Stop, 0)] {
        let script = with_bitmap(Script::t300(), &AIR7_PRO_BITMAP).push_step(set_at(
            0x0400,
            &[byte],
            &[0],
            1000,
        ));
        let (h, outcome, _) = write(&script, OppoSetting::Find(action)).await;
        assert_eq!(outcome, Ok(WriteOutcome::Confirmed), "{action:?}");
        h.at(9000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
    let mut no_bit5 = AIR7_PRO_BITMAP;
    no_bit5[1] &= !0x20;
    let start = OppoSetting::Find(FindAction::Start);
    refused(&with_bitmap(Script::t300(), &no_bit5), start, NO_FIND).await;
    refused(&Script::t300(), start, FIND_CAPS_NOT_READ).await;
    refused(
        &with_bitmap(Script::t200_lite(), &AIR7_PRO_BITMAP),
        start,
        FIND_NOT_NAMED,
    )
    .await;
}

/// The T310's switch ids: `statusQuery` "05 06 09 11 1B 1D", then `1A` for `windMode`
/// (derived-private: PN-OPPO-121, PN-OPPO-143).
const T310_IDS: [u8; 6] = [0x06, 0x09, 0x11, 0x1B, 0x1D, 0x1A];

/// The T310's switch read: all on but game mode, wind noise reduction at `wind`, dual connection at
/// `dual`.
fn t310_switches(wind: u8, dual: u8) -> Step {
    let pairs = T310_IDS.map(|id| match id {
        0x06 => (id, 0),
        0x11 => (id, dual),
        0x1A => (id, wind),
        _ => (id, 1),
    });
    step(0x010D, &feature_request(&T310_IDS), &feature_reply(&pairs))
}

impl Script {
    /// A Buds T310 (`063C12`, reply `00 12 3C 06`; derived-private: PN-OPPO-121): the level tree
    /// without Smart, noise cancelling Medium (slot 4, `10`), preset id 1 (Deep Bass).
    fn t310() -> Self {
        Self::head("Realme Buds T310", [0x12, 0x3C, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x10]))
            .push_step(t310_switches(1, 1))
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            .with_gestures()
    }

    /// A Buds T200 Lite (`065052`, reply `00 52 50 06`; derived-private: PN-OPPO-119): no noise
    /// control, switches `06 11`, preset id 0 (Balanced).
    pub(super) fn t200_lite() -> Self {
        Self::head("Realme Buds T200 Lite", [0x52, 0x50, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06, 0x11]),
                &feature_reply(&[(0x06, 0), (0x11, 1)]),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x00]))
            .with_gestures()
    }

    /// A Buds Air 3 Neo (`061812`, reply `00 12 18 06`; derived-private: PN-OPPO-106): no noise
    /// control or preset of ours, so the session asks for the battery and game mode (`06`, on).
    fn air3_neo() -> Self {
        Self::head("Realme Buds Air 3 Neo", [0x12, 0x18, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x06]),
                &feature_reply(&[(0x06, 1)]),
            ))
            .with_gestures()
    }
}

const fn level(level: AncLevel) -> NoiseMode {
    NoiseMode::NoiseCancelling { level: Some(level) }
}

// derived-private: PN-OPPO-121, PN-OPPO-13: a report is the level's own bit; slot 4 is Medium.
#[tokio::test(start_paused = true)]
async fn t310_reads_its_level_and_every_switch() {
    let mut h = start(&Script::t310().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds T310"));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    let o = oppo(&s);
    assert_eq!(
        o.noise_control,
        confirmed(level(AncLevel::Mid), snapshot_at(110))
    );
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::DeepBass, snapshot_at(150))
    );
    for (feature, on) in [
        (Feature::GameMode, false),
        (Feature::VocalEnhancement, true),
        (Feature::DualConnection, true),
        (Feature::SpatialAudio, true),
        (Feature::DynamicBass, true),
        (Feature::WindNoise, true),
    ] {
        assert_eq!(
            o.switch(feature),
            &confirmed(on, snapshot_at(130)),
            "{feature:?}"
        );
    }
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: PN-OPPO-121 (Deep is slot 3, Light slot 2), PN-OPPO-12, PN-OPPO-13: `0404 [01 01
// 08]` and `[01 01 04]`, each confirmed by its own bit. The T310 has no Smart: it is refused.
#[tokio::test(start_paused = true)]
async fn t310_levels_send_their_bit_and_smart_is_refused() {
    for (want, bit) in [(AncLevel::High, 0x08), (AncLevel::Low, 0x04)] {
        let script = Script::t310()
            .push_step(set_at(0x0404, &[1, 1, bit], &[0], 1000))
            .push_step(step(0x010C, &[1, 1], &[0, 1, 1, bit]));
        let (h, outcome, s) = write(&script, OppoSetting::NoiseControl(level(want))).await;
        assert_eq!(outcome, Ok(WriteOutcome::Confirmed), "{want:?}");
        assert_eq!(
            oppo(&s).noise_control,
            confirmed(level(want), snapshot_at(1030))
        );
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
    let smart = OppoSetting::NoiseControl(level(AncLevel::Auto));
    let (h, outcome, _) = write(&Script::t310(), smart).await;
    assert!(outcome.is_err(), "{outcome:?}");
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: PN-OPPO-139 (the T310's line names wind noise reduction), PN-OPPO-143 (`1A`).
#[tokio::test(start_paused = true)]
async fn t310_wind_noise_off_is_confirmed_by_the_read_back() {
    let script = Script::t310()
        .push_step(set_at(0x0403, &[0x1A, 0], &[0], 1000))
        .push_step(t310_switches(0, 1));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::WindNoise, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).wind_noise, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: PN-OPPO-139 (the T310's line names dual connection): `0403 [11 00]` on a link whose
// bitmap lists switch changes, then the device list again; refused with no bitmap.
#[tokio::test(start_paused = true)]
async fn t310_dual_connection_is_switched_where_the_bitmap_lists_switch_changes() {
    let off = OppoSetting::Switch(Feature::DualConnection, false);
    let script = with_bitmap(Script::t310(), &AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x11, 0], &[0], 1000))
        .push_step(t310_switches(1, 0))
        .push_step(step(0x0112, &[], &HOSTS_LIST));
    let (h, outcome, s) = write(&script, off).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).dual_connection,
        confirmed(false, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    refused(&Script::t310(), off, CAPS_NOT_READ).await;
}

// Two public sources open voice boost and dynamic sound on the T310 (`guard::TWO_SOURCES`): an owner wrote `09` and `1D`
// off and on and read each back (pnagasaisamith/sammy-buds-ai 8d16c0d,
// `test-runs/2026-12-15_campaign-1/REPORT.md` L72 and L75). Here the earbuds go on reporting them on: not confirmed.
#[tokio::test(start_paused = true)]
async fn t310_voice_boost_and_dynamic_sound_need_the_read_back() {
    for (feature, id) in [
        (Feature::VocalEnhancement, 0x09),
        (Feature::DynamicBass, 0x1D),
    ] {
        let still_on = t310_switches(1, 1);
        let script = Script::t310()
            .push_step(set_at(0x0403, &[id, 0], &[0], 1000))
            .push_step(still_on);
        let (_h, outcome, s) = write(&script, OppoSetting::Switch(feature, false)).await;
        assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed), "{feature:?}");
        assert!(
            matches!(
                oppo(&s).switch(feature),
                Reading::Value {
                    value: WriteState::NotConfirmed {
                        last_confirmed: true,
                        ..
                    },
                    ..
                }
            ),
            "{feature:?}"
        );
    }
}

// Two public sources open the T200 Lite's equalizer (`guard::TWO_SOURCES`): "Clear Vocals" is 2 in
// Omega-Destroyer/PairFree 629c134, `data/oneplus/realme.json` L4944-L4974.
#[tokio::test(start_paused = true)]
async fn t200_lite_equalizer_is_changed_and_read_back() {
    let preset = OppoSetting::EqPreset(OppoEqPreset::Vocal);
    let script = Script::t200_lite()
        .push_step(set_at(0x0406, &[2], &[0], 1000))
        .push_step(step(0x010F, &[], &[0, 2]));
    let (h, outcome, s) = write(&script, preset).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: PN-OPPO-106: the row has the battery and game mode (`guard::TWO_SOURCES`), and a change of anything
// else is refused before any byte. Its presets have no name here, so its equalizer is not said to be missing.
#[tokio::test(start_paused = true)]
async fn air3_neo_reads_the_battery_and_game_mode_and_writes_nothing_else() {
    let vocal = OppoSetting::EqPreset(OppoEqPreset::Vocal);
    let (h, outcome, _) = write(&Script::air3_neo(), vocal).await;
    let not_ported = "this model's equalizer presets are not supported yet";
    assert_eq!(outcome, Err(ApiError::NotSupported { reason: not_ported }));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let transparency = OppoSetting::NoiseControl(NoiseMode::Transparency);
    let (h, outcome, s) = write(&Script::air3_neo(), transparency).await;
    assert!(
        matches!(
            &outcome,
            Err(ApiError::NotSupported { .. } | ApiError::FeatureNotOnModel { .. })
        ),
        "{outcome:?}"
    );
    assert_eq!(s.model, Some("Buds Air 3 Neo"));
    assert_eq!(oppo(&s).game_mode.value().map(|v| *v.shown()), Some(true));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert!(matches!(
        &oppo(&s).noise_control,
        Reading::Unsupported { reason } if reason == "not on Buds Air 3 Neo"
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The realme speakers: product id reply bytes and name (derived-private: PN-OPPO-153; the id is
/// little-endian, PN-OPPO-11).
const SPEAKERS: [([u8; 3], &str); 3] = [
    ([0x4B, 0x07, 0x49], "Cobble Speaker"),
    ([0x66, 0xFD, 0xA5], "Brick Speaker"),
    ([0x75, 0x0A, 0xC7], "Pocket Speaker"),
];

async fn speaker(pid: [u8; 3]) -> (Harness, DeviceSnapshot) {
    let mut h = start(&Script::head("Realme speaker", pid).text(), None).await;
    let s = h
        .until("the firmware", |s| s.firmware.value().is_some())
        .await;
    (h, s)
}

fn assert_speaker(s: &DeviceSnapshot, name: &str) {
    assert_eq!((s.model, s.brand), (Some(name), Some(Brand::Realme)));
    // Never drawn or named as earbuds, and no battery part is promised.
    assert_eq!(s.class, Some(DeviceClass::Other));
    assert_eq!(s.settings, SettingsSupport::NotSupported);
    assert!(s.parts.is_empty() && s.battery.is_empty());
    assert_eq!(crate::oppo::model(s), None);
    let why = |r: &Reading<WriteState<bool>>| matches!(r, Reading::Unsupported { reason } if reason == SPEAKER_NOT_SUPPORTED);
    assert!(Feature::ALL.iter().all(|f| why(oppo(s).switch(*f))));
}

// A speaker is named by the product id it reports. The script has the head every device of this
// family gets before its id is known (handshake, subscription, product id, version) and no more, so a
// battery or settings request would be a mismatch; a battery push is not applied, and a change is
// refused with why.
#[tokio::test(start_paused = true)]
async fn a_speaker_is_named_and_asked_for_nothing_more() {
    for (pid, name) in SPEAKERS {
        let mut script = Script::head("Realme speaker", pid);
        script.pushes.push((900, raw(0x0204, 0, &[1, 1, 1, 0x47])));
        let mut h = start(&script.text(), None).await;
        let s = h
            .until("the firmware", |s| s.firmware.value().is_some())
            .await;
        assert_speaker(&s, name);
        h.at(1000).await;
        assert_speaker(&h.state.borrow().clone(), name);
        for setting in [
            OppoSetting::EqPreset(OppoEqPreset::Balanced),
            OppoSetting::Switch(Feature::GameMode, true),
            OppoSetting::Find(FindAction::Start),
        ] {
            let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
            assert_eq!(
                outcome,
                Err(ApiError::NotSupported {
                    reason: SPEAKER_NOT_SUPPORTED
                })
            );
        }
        h.at(120_000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// With no link it is still that speaker, and still not supported rather than "not connected".
#[tokio::test(start_paused = true)]
async fn a_speaker_stays_named_when_it_is_not_connected() {
    let (_h, mut s) = speaker(SPEAKERS[0].0).await;
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    assert_speaker(&s, "Cobble Speaker");
    assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
}

// What a speaker's snapshot says is not left on a later link that names earbuds, or no model.
#[tokio::test(start_paused = true)]
async fn earbuds_named_on_a_later_link_are_earbuds_again() {
    let (_h, s) = speaker(SPEAKERS[0].0).await;
    let mut h = start_after(s.clone(), &Script::t300().text(), None).await;
    let t300 = h.until("the T300", |s| s.model == Some("Buds T300")).await;
    assert_eq!(t300.class, Some(DeviceClass::Earbuds));
    assert_eq!(t300.settings, SettingsSupport::CliOnly);

    let mut h = start_after(s, &Script::unlisted().text(), None).await;
    let unlisted = h.until("no model", |s| s.model == Some(FAMILY_LABEL)).await;
    assert_eq!(unlisted.class, Some(DeviceClass::Earbuds));
    assert_eq!(unlisted.settings, SettingsSupport::CliOnly);
}

/// A Buds Air 5 (`062012`, reply `00 12 20 06`): the switches `04 06 09 1A`, auto answer `08` and dynamic bass `1D`; `answered` is
/// what the earbuds say.
fn air5(answered: &[(u8, u8)]) -> Script {
    Script::head("Realme Buds Air 5", [0x12, 0x20, 0x06])
        .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
        .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
        .push_step(air5_switches(answered))
        .push_step(step(0x010F, &[], &[0x00, 0x01]))
        .with_gestures()
}

fn air5_switches(answered: &[(u8, u8)]) -> Step {
    let asked = [0x04, 0x06, 0x09, 0x1A, 0x08, 0x1D];
    step(0x010D, &feature_request(&asked), &feature_reply(answered))
}

/// As a real Buds Air 5 reported them (rorcoder999/budtune 3c1c12f, `docs/protocol-vectors/air5-realmelink-capture1.jsonl`
/// line 14: `04 01`, `06 00`, `08 00`, `09 01`, `1A 01`, `1D 01`), with auto answer at `answer`.
const fn air5_said(answer: u8) -> [(u8, u8); 6] {
    [
        (0x06, 0),
        (0x04, 1),
        (0x08, answer),
        (0x09, 1),
        (0x1A, 1),
        (0x1D, 1),
    ]
}

// The same recording, lines 1172 and 1175: realme Link writes `0403 [08 01]` and `[08 00]`, each answered with `00`.
// The change counts when the read after it says so.
#[tokio::test(start_paused = true)]
async fn air5_auto_answer_is_read_changed_and_read_back() {
    let script = air5(&air5_said(0))
        .push_step(set_at(0x0403, &[0x08, 1], &[0], 1000))
        .push_step(air5_switches(&air5_said(1)));
    let on = OppoSetting::Switch(Feature::AutoAnswer, true);
    let (h, outcome, s) = write(&script, on).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).auto_answer, confirmed(true, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    // Earbuds that take the change and go on reporting it off: not confirmed.
    let script = air5(&air5_said(0))
        .push_step(set_at(0x0403, &[0x08, 1], &[0], 1000))
        .push_step(air5_switches(&air5_said(0)));
    let (_, outcome, _) = write(&script, on).await;
    assert!(
        !matches!(outcome, Ok(WriteOutcome::Confirmed)),
        "{outcome:?}"
    );
}

// The private notes say that some earbuds never report auto answer (PN-OPPO-145): then it is no value, and no change goes out.
#[tokio::test(start_paused = true)]
async fn auto_answer_that_is_not_reported_is_not_changed() {
    let silent = air5(&[(0x04, 1), (0x06, 0), (0x09, 1), (0x1A, 1)]);
    let on = OppoSetting::Switch(Feature::AutoAnswer, true);
    let (h, outcome, s) = write(&silent, on).await;
    assert_eq!(oppo(&s).auto_answer, Reading::Error(ReadError::NotReported));
    assert!(
        matches!(outcome, Err(ApiError::StateUnknown { .. })),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
