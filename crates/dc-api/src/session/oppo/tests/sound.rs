//! The hearing profile switch and the custom equalizer list: read at the end of the init, the
//! switch changed only on a row whose owner line names it. The change of a curve: `curve`.
//!
//! The switch read `010D 01 0B` and write `0403 0B <01|00>` are derived-private: PN-OPPO-372 (id
//! `0B` also realme-buds-control protocol.py L79, `PairFree` PROTOCOL.md L201); the list read `0122`
//! with no payload and its layout are PN-OPPO-368 (BudsLink opoBudsSocket.js:706-708, :656-703).
//! The bitmaps are captures used for the bits they carry (see `nord3`); every reply is synthetic,
//! laid out by hand from those notes.

use dc_protocol::oppo::guard::{CAPS_NOT_READ, NO_SWITCH_SET};
use dc_protocol::oppo::models::Feature;

use super::nord3::{AIR7_PRO_BITMAP, nord3_with};
use super::*;
use crate::oppo::{
    CUSTOM_EQ_BANDS_NOT_KNOWN, CUSTOM_EQ_CAPS_NOT_READ, CUSTOM_EQ_NOT_LISTED, CustomBand,
    CustomCurve, CustomPreset, OppoSetting,
};

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

fn set_at(command: u16, payload: &[u8], ack: &[u8], at: u64) -> Step {
    let mut s = step(command, payload, ack);
    s.at = Some(at);
    s
}

/// [`CUSTOM_LIST`] as it reads: one preset, id 4, "C", not selected, -6 to 6, 62 Hz -6 and
/// 16000 Hz +6.
fn custom_c() -> Vec<CustomPreset> {
    vec![CustomPreset {
        id: 4,
        name: "C".to_owned(),
        selected: false,
        min: -6,
        max: 6,
        bands: vec![
            CustomBand { hz: 62, gain: -6 },
            CustomBand { hz: 16000, gain: 6 },
        ],
    }]
}

async fn write(
    script: &Script,
    setting: OppoSetting,
) -> (Harness, Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    write_text(&script.text(), setting).await
}

async fn write_text(
    text: &str,
    setting: OppoSetting,
) -> (Harness, Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    let mut h = start(text, None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    let s = h.state.borrow().clone();
    (h, outcome, s)
}

async fn no_byte_sent(h: Harness) {
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The Nord Buds 3 asks `0B` (PN-OPPO-4's `statusQuery`): read on its own after the gestures. Its
// bitmap lists custom curves (bit 34 of the Air7 Pro's capture) and the row has them
// (PN-OPPO-371): the list is read before it, as the earbuds report it.
#[tokio::test(start_paused = true)]
async fn the_hearing_profile_and_the_custom_list_are_read_at_the_end() {
    let script = nord3_with(&AIR7_PRO_BITMAP);
    let text = script.text();
    // `0122` seq 11 with no payload, then `010D 01 0B` seq 12.
    assert!(
        text.contains("200 out aa 07 00 00 22 01 0b 00 00\n"),
        "{text}"
    );
    assert!(
        text.contains("220 out aa 09 00 00 0d 01 0c 02 00 01 0b\n"),
        "{text}"
    );
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    let o = oppo(&s);
    assert_eq!(
        o.custom_eq,
        Reading::Value {
            value: custom_c(),
            freshness: snapshot_at(210)
        }
    );
    assert_eq!(o.hearing_profile, confirmed(false, snapshot_at(230)));
    // The row's own switches are as their read left them.
    assert_eq!(o.game_mode, confirmed(true, snapshot_at(130)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// No bitmap byte for bit 34 (the scripts' `00`, or another status): the list is not asked for. A
// bitmap with bit 34 clear: not asked for either, and the reason says the earbuds do not list it.
// A later link whose bitmap lists it reads it again.
#[tokio::test(start_paused = true)]
async fn the_custom_list_is_read_only_where_the_bitmap_lists_it() {
    let mut h = start(&Script::nord3().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).custom_eq,
        Reading::Unsupported {
            reason: CUSTOM_EQ_CAPS_NOT_READ.to_owned()
        }
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let mut h = start(&nord3_with(&[0x01]).text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).custom_eq,
        Reading::Unsupported {
            reason: CUSTOM_EQ_CAPS_NOT_READ.to_owned()
        }
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let mut clear = AIR7_PRO_BITMAP;
    clear[5] &= !0x04;
    let mut h = start(&nord3_with(&clear).text(), Some(2000)).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).custom_eq,
        Reading::Unsupported {
            reason: CUSTOM_EQ_NOT_LISTED.to_owned()
        }
    );
    let (earlier, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    let mut h = start_after(earlier, &nord3_with(&AIR7_PRO_BITMAP).text(), None).await;
    let s = h
        .until("the custom list", |s| {
            matches!(oppo(s).custom_eq, Reading::Value { .. })
        })
        .await;
    assert_eq!(
        oppo(&s).custom_eq,
        Reading::Value {
            value: custom_c(),
            freshness: snapshot_at(210)
        }
    );
}

// A row without the switch is not asked it; a model without custom curves is not asked the list,
// and says so (BudsLink's Buds Wireless 3 row `200005`: neither, no `0B` and no `customEqSupport` in
// deviceConfigs/RealmeBudsWireless3.js, c7d169b; no entry of the private notes has that id).
#[tokio::test(start_paused = true)]
async fn a_row_without_them_is_not_asked() {
    let mut h = start(WIRELESS3, None).await;
    let s = h.init_done().await;
    assert!(matches!(
        &oppo(&s).hearing_profile,
        Reading::Unsupported { reason } if reason == "not on Buds Wireless 3"
    ));
    assert!(matches!(
        &oppo(&s).custom_eq,
        Reading::Unsupported { reason } if reason.starts_with("not on ")
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// An answer to the switch read that lacks `0B`: the hearing profile is not reported; the row's
// other switches keep what their own read gave.
#[tokio::test(start_paused = true)]
async fn an_answer_without_0b_reports_only_the_hearing_profile_missing() {
    let mut script = Script::nord3();
    let last = script.steps.len() - 1;
    script.steps[last].reply = Some(vec![0x00, 0x00]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).hearing_profile,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(oppo(&s).spatial_audio, confirmed(true, snapshot_at(130)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The Nord Buds 3's owner line names the hearing profile (derived-private: PN-OPPO-9) and its
// bitmap lists switch changes (bit 7): SET `0403 0B 01`, then its own read, which reports it on.
#[tokio::test(start_paused = true)]
async fn the_hearing_profile_is_written_and_confirmed_by_its_read_back() {
    let script = nord3_with(&AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x0B, 0x01], &[0], 1000))
        .push_step(step(0x010D, &HEARING_QUERY, &[0x00, 0x01, 0x0B, 0x01]));
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::HearingProfile, true)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(oppo(&s).hearing_profile, confirmed(true, snapshot_at(1030)));
    // Nothing else changed: the read-back asked `0B` alone.
    assert_eq!(oppo(&s).game_mode, confirmed(true, snapshot_at(130)));
    no_byte_sent(h).await;
}

// A read-back that keeps reporting it off: asked again a second later, then not confirmed at 5 s,
// showing what the earbuds last reported. Nothing is written again.
#[tokio::test(start_paused = true)]
async fn a_hearing_profile_the_earbuds_do_not_report_is_not_confirmed() {
    let off = [0x00, 0x01, 0x0B, 0x00];
    let mut script = nord3_with(&AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x0B, 0x01], &[0], 1000))
        .push_step(step(0x010D, &HEARING_QUERY, &off));
    for at in [2030, 3040, 4050, 5060] {
        script = script.push_step(set_at(0x010D, &HEARING_QUERY, &off, at));
    }
    let (h, outcome, s) = write(&script, OppoSetting::Switch(Feature::HearingProfile, true)).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        oppo(&s).hearing_profile,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: true,
                last_confirmed: false,
            },
            freshness: snapshot_at(5070),
        }
    );
    no_byte_sent(h).await;
}

// Refused before any byte: no bitmap on the link, a bitmap without switch changes (bit 7 clear). The same where only
// the maker's own list opens it: the Buds Pro 2 and the Buds Ace 3 (`guard::official`).
#[tokio::test(start_paused = true)]
async fn the_hearing_profile_is_refused_where_the_link_does_not_list_it() {
    let on = OppoSetting::Switch(Feature::HearingProfile, true);
    let mut no_bit7 = AIR7_PRO_BITMAP;
    no_bit7[1] &= !0x80;
    let mut pro2 = Script::buds_pro_2();
    pro2.reply(0x0100, &no_bit7);
    let mut ace3 = Script::buds_ace3();
    ace3.reply(0x0100, &no_bit7);
    let cases: [(Script, &str); 5] = [
        (Script::nord3(), CAPS_NOT_READ),
        (nord3_with(&[0x01]), CAPS_NOT_READ),
        (nord3_with(&no_bit7), NO_SWITCH_SET),
        (pro2, NO_SWITCH_SET),
        (ace3, NO_SWITCH_SET),
    ];
    for (script, reason) in cases {
        let (h, outcome, s) = write(&script, on).await;
        assert!(
            matches!(&outcome, Err(ApiError::NotSupported { reason: r }) if *r == reason),
            "{outcome:?}"
        );
        // What the earbuds reported stays as it was.
        assert!(matches!(
            oppo(&s).hearing_profile,
            Reading::Value {
                value: WriteState::Confirmed(false),
                ..
            }
        ));
        no_byte_sent(h).await;
    }
}

// What the list shown already rules out sends no byte: a model without custom curves, no list read on
// this link, a preset not in it, another band count, a gain outside the preset's range, and a curve
// with other bands than its model has (the list here has two). The changes that are sent are in
// `curve`.
#[tokio::test(start_paused = true)]
async fn a_custom_curve_is_refused_before_any_byte() {
    let curve =
        |preset, gains: &[i8]| OppoSetting::CustomEq(CustomCurve::new(preset, gains).unwrap());
    let listed = nord3_with(&AIR7_PRO_BITMAP);
    let cases: [(Script, OppoSetting, ApiError); 6] = [
        (
            listed.clone(),
            curve(4, &[-6, 6]),
            ApiError::NotSupported {
                reason: CUSTOM_EQ_BANDS_NOT_KNOWN,
            },
        ),
        (
            Script::nord3(),
            curve(4, &[-6, 6]),
            ApiError::StateUnknown {
                feature: "custom equalizer",
            },
        ),
        (
            listed.clone(),
            curve(5, &[-6, 6]),
            ApiError::InvalidValue {
                what: "custom equalizer preset",
            },
        ),
        (
            listed.clone(),
            curve(4, &[0, 0, 0, 0, 0, 0]),
            ApiError::InvalidValue {
                what: "custom equalizer band count",
            },
        ),
        (
            listed.clone(),
            curve(4, &[-7, 0]),
            ApiError::InvalidValue {
                what: "custom equalizer gain",
            },
        ),
        (
            listed,
            curve(4, &[0, 7]),
            ApiError::InvalidValue {
                what: "custom equalizer gain",
            },
        ),
    ];
    for (script, setting, want) in cases {
        let (h, outcome, s) = write(&script, setting).await;
        assert_eq!(outcome, Err(want));
        // The list is what the earbuds reported, or still not read: nothing was changed.
        assert!(!matches!(
            oppo(&s).custom_eq,
            Reading::Value { ref value, .. } if *value != custom_c()
        ));
        no_byte_sent(h).await;
    }
    // A model without custom curves (the Buds Wireless 3), and an unconfirmed one (the Buds Ace 3),
    // where the maker's own list opens the change and the same checks decide.
    let (h, outcome, _) = write_text(WIRELESS3, curve(4, &[0])).await;
    assert!(
        matches!(
            outcome,
            Err(ApiError::FeatureNotOnModel {
                feature: "custom equalizer",
                ..
            })
        ),
        "{outcome:?}"
    );
    no_byte_sent(h).await;
    let mut ace3 = Script::buds_ace3();
    ace3.reply(0x0100, &AIR7_PRO_BITMAP);
    let (h, outcome, _) = write(&ace3, curve(4, &[-6, 6])).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_BANDS_NOT_KNOWN
        })
    );
    no_byte_sent(h).await;
}
