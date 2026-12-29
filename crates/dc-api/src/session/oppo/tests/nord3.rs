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
pub(super) const NORD3_IDS: [u8; 4] = [0x11, 0x06, 0x1b, 0x1d];

impl Script {
    /// A Nord Buds 3 (`065014`, reply `00 14 50 06`): Off (bit 1, `02`), preset id 3 (Balanced),
    /// every switch on.
    pub(super) fn nord3() -> Self {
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
            .with_gestures()
    }

    /// A Buds Pro 2 (`062014`, reply `00 14 20 06`; PN-OPPO-5): Off (report child slot 3, `08`), preset id 0, every
    /// switch on. Its owner line names neither gestures, the hearing profile nor dual connection (PN-OPPO-10), and no
    /// two public sources open them.
    pub(super) fn buds_pro_2() -> Self {
        let ids = [0x04, 0x11, 0x18, 0x06, 0x1D];
        let pairs: Vec<(u8, u8)> = ids.iter().map(|id| (*id, 1)).collect();
        Self::head("OnePlus Buds Pro 2", [0x14, 0x20, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(step(0x010D, &feature_request(&ids), &feature_reply(&pairs)))
            .push_step(step(0x010F, &[], &[0x00, 0x00]))
            .with_gestures()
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

// An owner heard presets 3, 4 and 5 (chiragverma11/melodyctl issue 1); 5 is Bass (PN-OPPO-4).
#[tokio::test(start_paused = true)]
async fn nord3_equalizer_sends_its_own_number_and_confirms_on_it() {
    let script = Script::nord3()
        .push_step(set_at(0x0406, &[0x05], &[0], 1000))
        .push_step(step(0x010F, &[], &[0x00, 0x05]))
        // The new preset has a bass of its own.
        .push_step(step(0x0124, &[], &BASS_ONE));
    let bass = OppoSetting::EqPreset(OppoEqPreset::Bass);
    let (h, outcome, s) = write(&script, bass).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        oppo(&s).eq_preset,
        confirmed(OppoEqPreset::Bass, snapshot_at(1030))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nord3_game_mode_is_not_written_before_the_link_says_how() {
    // provenance: derived-doc: design/mock/NOTES.md, "every other confirmed model" (the approved text).
    let why = "the earbuds have not said yet how they switch it, so Device Center only shows it";
    let game = OppoSetting::Switch(Feature::GameMode, false);
    let (h, outcome, _) = write(&Script::nord3(), game).await;
    assert!(
        matches!(&outcome, Err(ApiError::NotSupported { reason }) if *reason == why),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The handshake answer of a realme Buds Air7 Pro, captured (hakimifr/realme-buds
/// tests/test_real_capture.py:17-19, b8122f9): bit 7 set, bits 41 and 49 clear, bit 47 set.
pub(super) const AIR7_PRO_BITMAP: [u8; 9] = [0x00, 0xBF, 0x4F, 0x5A, 0xE6, 0x65, 0xDC, 0x40, 0x04];
/// The handshake answer of a `OnePlus` Buds 4, captured (derived-private: PN-OPPO-104): bits 7, 41
/// and 43 set, bits 47 and 49 clear.
pub(super) const BUDS4_BITMAP: [u8; 9] = [0x00, 0xFF, 0x77, 0x5A, 0xEA, 0x67, 0x0E, 0x20, 0x07];

/// The Nord Buds 3 exchange with `bitmap` as the handshake answer. The bitmaps are other models'
/// captures, used for the bits they carry; no Nord Buds 3 bitmap is published.
pub(super) fn nord3_with(bitmap: &[u8]) -> Script {
    let mut script = Script::nord3();
    script.reply(0x0100, bitmap);
    script
}

fn refused_with(outcome: &Result<WriteOutcome, ApiError>, want: &str) -> bool {
    matches!(outcome, Err(ApiError::NotSupported { reason }) if *reason == want)
}

// Since 2026-12-17, game mode `06` is written when the bitmap read on this link has
// bit 7 (`0403`) and neither bit 41 nor bit 49 (derived-private: PN-OPPO-18, PN-OPPO-245, PN-OPPO-247;
// Sony-Sound-Studio oneplus.rs :1195, docs/research/oneplus-heymelody.md :116). SET `0403 [06 00]`
// (realme-buds-control protocol.py L45, L76), then the switch read gives the new value.
#[tokio::test(start_paused = true)]
async fn nord3_game_mode_is_written_where_the_bitmap_settles_it() {
    let off: Vec<(u8, u8)> = NORD3_IDS
        .iter()
        .map(|id| (*id, u8::from(*id != 0x06)))
        .collect();
    let script = nord3_with(&AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x06, 0x00], &[0], 1000))
        .push_step(step(
            0x010D,
            &feature_request(&NORD3_IDS),
            &feature_reply(&off),
        ));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::GameMode, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).game_mode, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Bit 41 set (the Buds 4's capture), bit 49 set, or both: the bit is disputed, so nothing goes out.
// No bitmap (the handshake answered with another status): not read, nothing goes out.
#[tokio::test(start_paused = true)]
async fn nord3_game_mode_is_refused_where_the_bitmap_does_not_settle_it() {
    let mut bit49 = AIR7_PRO_BITMAP;
    bit49[7] |= 0x02;
    let mut both = BUDS4_BITMAP;
    both[7] |= 0x02;
    let cases: [(&[u8], &str); 4] = [
        (&BUDS4_BITMAP, dc_protocol::oppo::guard::CAPS_DISPUTED),
        (&bit49, dc_protocol::oppo::guard::CAPS_DISPUTED),
        (&both, dc_protocol::oppo::guard::CAPS_DISPUTED),
        (&[0x01], dc_protocol::oppo::guard::CAPS_NOT_READ),
    ];
    for (bitmap, reason) in cases {
        let (h, outcome, _) = write(
            &nord3_with(bitmap),
            OppoSetting::Switch(Feature::GameMode, false),
        )
        .await;
        assert!(refused_with(&outcome, reason), "{outcome:?}");
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// 3D audio `1B` is written where the bitmap has bit 7 and bit 43 and lacks bit 47 (the Buds 4's
// capture; derived-private: PN-OPPO-103, PN-OPPO-245; Sony-Sound-Studio oneplus.rs :422), and
// refused where it has bit 47 (the Air7 Pro's capture: 3D audio by type, `0422`, not sent).
#[tokio::test(start_paused = true)]
async fn nord3_spatial_audio_follows_the_bitmap() {
    let off: Vec<(u8, u8)> = NORD3_IDS
        .iter()
        .map(|id| (*id, u8::from(*id != 0x1b)))
        .collect();
    let script = nord3_with(&BUDS4_BITMAP)
        .push_step(set_at(0x0403, &[0x1b, 0x00], &[0], 1000))
        .push_step(step(
            0x010D,
            &feature_request(&NORD3_IDS),
            &feature_reply(&off),
        ));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::SpatialAudio, false)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).spatial_audio, confirmed(false, snapshot_at(1030)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let (h, outcome, _) = write(
        &nord3_with(&AIR7_PRO_BITMAP),
        OppoSetting::Switch(Feature::SpatialAudio, false),
    )
    .await;
    assert!(
        refused_with(&outcome, dc_protocol::oppo::guard::SPATIAL_BY_TYPE),
        "{outcome:?}"
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// Why game mode, 3D audio and dual connection are not changed on a link; `None` where they are.
type LinkAnswers = [Option<&'static str>; 3];

/// What the snapshot says a link's capabilities allow: game mode, 3D audio, then dual
/// connection.
fn link_answers(s: &DeviceSnapshot) -> Vec<(Feature, Option<&str>)> {
    oppo(s)
        .link_switches
        .iter()
        .map(|l| (l.feature, l.refused.as_deref()))
        .collect()
}

// A front end gets the answer a write gets on this link: the bitmaps and their outcomes are those of
// the tests above (the Air7 Pro's capture: game mode yes, 3D audio by type; the Buds 4's: the disputed
// bit 41, 3D audio yes); bit 7 is in both, so dual connection yes. With no bitmap nothing is said, and the reason is that the earbuds have not
// said it.
#[tokio::test(start_paused = true)]
async fn the_snapshot_says_what_the_links_capabilities_allow() {
    use crate::oppo::switch_refusal;
    use dc_protocol::oppo::guard::{CAPS_DISPUTED, CAPS_NOT_READ, SPATIAL_BY_TYPE};
    let model = crate::oppo::model_by_product_id(0x06_5014).unwrap();
    let cases: [(Script, Option<LinkAnswers>, LinkAnswers); 4] = [
        (
            nord3_with(&AIR7_PRO_BITMAP),
            Some([None, Some(SPATIAL_BY_TYPE), None]),
            [None, Some(SPATIAL_BY_TYPE), None],
        ),
        (
            nord3_with(&BUDS4_BITMAP),
            Some([Some(CAPS_DISPUTED), None, None]),
            [Some(CAPS_DISPUTED), None, None],
        ),
        // a status alone
        (
            Script::nord3(),
            Some([Some(CAPS_NOT_READ); 3]),
            [Some(CAPS_NOT_READ); 3],
        ),
        // another status: no answer at all
        (nord3_with(&[0x01]), None, [Some(CAPS_NOT_READ); 3]),
    ];
    for (script, on_link, shown) in cases {
        let mut h = start(&script.text(), None).await;
        let s = h.init_done().await;
        let answers: Vec<Option<&str>> = link_answers(&s).into_iter().map(|(_, r)| r).collect();
        assert_eq!(answers, on_link.map_or_else(Vec::new, Vec::from));
        let refusal = |s: &DeviceSnapshot, f| switch_refusal(s, model, f);
        assert_eq!(refusal(&s, Feature::GameMode).as_deref(), shown[0]);
        assert_eq!(refusal(&s, Feature::SpatialAudio).as_deref(), shown[1]);
        assert_eq!(refusal(&s, Feature::DualConnection).as_deref(), shown[2]);
        // the link's answer ends with the link (rules A1, A2)
        let mut lost = s.clone();
        super::super::values::stale(&mut lost, ms(9_000));
        assert_eq!(link_answers(&lost), []);
        assert_eq!(
            refusal(&lost, Feature::GameMode).as_deref(),
            Some(CAPS_NOT_READ)
        );
        let mut next = s;
        super::super::values::restart(&mut next, ms(9_000));
        assert_eq!(link_answers(&next), []);
    }
}

// The link opens nothing the guard's lists close: an unconfirmed model, but for what two public sources open there
// (`guard::two_sources` tests) or the maker's own list has (`guard::official` tests), and the Buds Pro 2's game mode,
// whose owner says that it does not work (PN-OPPO-10).
#[test]
fn the_link_answers_only_for_the_switches_left_to_it() {
    let caps = dc_protocol::oppo::bitmap::Capabilities::from_reply(&AIR7_PRO_BITMAP).unwrap();
    // Every one that has game mode or dual connection, but for the Nord Buds' and Buds N's game mode, which the list lacks.
    for model in crate::oppo::unconfirmed_models() {
        let asks = !crate::oppo::link_switches(model, Some(&caps)).is_empty();
        let has = model.has(Feature::GameMode) || model.has(Feature::DualConnection);
        let lacks = [0x06_1414, 0x06_1814].contains(&model.product_id);
        assert_eq!(asks, has && !lacks, "{}", model.name);
    }
    // The Enco X2's dual connection, which restarted a real pair, is not among them.
    let x2 = crate::oppo::model_by_product_id(0x06_3C10).unwrap();
    let asked: Vec<Feature> = crate::oppo::link_switches(x2, Some(&caps))
        .iter()
        .map(|l| l.feature)
        .collect();
    assert_eq!(asked, [Feature::GameMode]);
    let pro2 = crate::oppo::model_by_product_id(0x06_2014).unwrap();
    assert!(pro2.has(Feature::GameMode));
    let asked: Vec<Feature> = crate::oppo::link_switches(pro2, Some(&caps))
        .iter()
        .map(|l| l.feature)
        .collect();
    assert_eq!(asked, [Feature::DualConnection]);
    let nord3 = crate::oppo::model_by_product_id(0x06_5014).unwrap();
    assert!(nord3.has(Feature::DualConnection));
    let named: Vec<Feature> = crate::oppo::link_switches(nord3, Some(&caps))
        .iter()
        .map(|l| l.feature)
        .collect();
    assert_eq!(
        named,
        [
            Feature::GameMode,
            Feature::SpatialAudio,
            Feature::DualConnection
        ]
    );
    assert!(pro2.has(Feature::DualConnection));
}
