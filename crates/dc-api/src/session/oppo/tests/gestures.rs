//! Gestures: the table read at the end of the init, and one gesture of one bud changed (rule H5).
//!
//! The table layout, the read with no payload and the write of one entry per button are
//! derived-private: PN-OPPO-248; the Buds 4 table is its capture. The other tables are synthetic
//! inputs of that layout. The Air 7 is a confirmed model whose owner names gestures
//! (derived-private: PN-OPPO-252); its handshake answer here is the realme Buds Air7 Pro's captured
//! bitmap, used for its bit 3 (hakimifr/realme-buds tests/test_real_capture.py:17-19, b8122f9).

use dc_core::ReadError;
use dc_protocol::oppo::guard::{NO_GESTURE_SET, NOT_CONFIRMED};

use super::nord3::AIR7_PRO_BITMAP;
use super::*;
use crate::oppo::{GestureAction, OppoSetting, Side};
use dc_protocol::oppo::gestures::Gesture;

const LEFT_DOUBLE_PLAY: OppoSetting =
    OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::PlayPause);

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

fn gesture(s: &DeviceSnapshot, side: Side, g: Gesture) -> &Reading<WriteState<GestureAction>> {
    oppo(s).gestures.get(side, g)
}

/// The synthetic table with the left double tap set to `function`.
fn table_with_left_double(function: u8) -> Vec<[u8; 4]> {
    SYNTHETIC_TABLE
        .iter()
        .map(|e| {
            if e[..3] == [0x01, 0x01, 0x02] {
                [0x01, 0x01, 0x02, function]
            } else {
                *e
            }
        })
        .collect()
}

/// An Air 7 whose handshake answer lists gesture changes (bit 3).
fn air7_bit3() -> Script {
    let mut script = Script::air7();
    script.reply(0x0100, &AIR7_PRO_BITMAP);
    script
}

/// The left double tap set to play/pause at 1 s: `0401 01 01 01 02 01`, acknowledged with `00`.
fn set_left_double_play() -> Step {
    let mut set = step(0x0401, &[0x01, 0x01, 0x01, 0x02, 0x01], &[0x00]);
    set.at = Some(1000);
    set
}

fn read_back(function: u8) -> Step {
    step(
        0x0108,
        &[],
        &gesture_reply(&table_with_left_double(function)),
    )
}

/// What the write ended with. Nothing but the script's requests went out.
async fn write(
    script: &Script,
    setting: OppoSetting,
) -> (Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    let s = h.state.borrow().clone();
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    (outcome, s)
}

// The captured Buds 4 table: left double tap game mode (`11`), both holds the noise cycle (`08`),
// the other taps none; the on-call group's entries are not gestures.
#[tokio::test(start_paused = true)]
async fn buds4_gestures_are_read_from_the_table() {
    let mut h = start(BUDS4, None).await;
    let s = h.init_done().await;
    let at = snapshot_at(190);
    assert_eq!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        &confirmed(GestureAction::GameMode, at)
    );
    assert_eq!(
        gesture(&s, Side::Right, Gesture::DoubleTap),
        &confirmed(GestureAction::None, at)
    );
    assert_eq!(
        gesture(&s, Side::Left, Gesture::SingleTap),
        &confirmed(GestureAction::None, at)
    );
    for side in Side::ALL {
        assert_eq!(
            gesture(&s, side, Gesture::LongPress),
            &confirmed(GestureAction::NoiseControlCycle, at)
        );
        assert_eq!(
            gesture(&s, side, Gesture::TripleTap),
            &confirmed(GestureAction::None, at)
        );
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The Air 7 has no single tap (PN-OPPO-301's row has no gesture 1 or 16): its entry in the
// synthetic table is not shown.
#[tokio::test(start_paused = true)]
async fn a_gesture_the_model_lacks_stays_unsupported() {
    let mut h = start(AIR7, None).await;
    let s = h.init_done().await;
    assert!(matches!(
        gesture(&s, Side::Left, Gesture::SingleTap),
        Reading::Unsupported { reason } if reason == "not on Buds Air 7"
    ));
    assert_eq!(
        gesture(&s, Side::Right, Gesture::TripleTap),
        &confirmed(GestureAction::PreviousTrack, snapshot_at(190))
    );
}

// Local design: a reply with no entries is no table; each gesture is not reported, and nothing can
// be written from it.
#[tokio::test(start_paused = true)]
async fn an_empty_table_reports_nothing_and_writes_nothing() {
    let mut script = air7_bit3();
    script.reply(0x0108, &[0x00, 0x00]);
    let (outcome, s) = write(&script, LEFT_DOUBLE_PLAY).await;
    assert_eq!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        &Reading::Error(ReadError::NotReported)
    );
    assert!(
        matches!(outcome, Err(ApiError::StateUnknown { .. })),
        "{outcome:?}"
    );
}

// Local design: two buttons of one gesture with different functions are no value.
#[tokio::test(start_paused = true)]
async fn entries_that_disagree_are_no_value() {
    let mut table = SYNTHETIC_TABLE.to_vec();
    table.push([0x02, 0x02, 0x02, 0x01]);
    let mut script = Script::air7();
    script.reply(0x0108, &gesture_reply(&table));
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert!(matches!(
        gesture(&s, Side::Right, Gesture::DoubleTap),
        Reading::Error(ReadError::InvalidValue { raw: 0x0601, .. })
    ));
    assert_eq!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        &confirmed(GestureAction::NextTrack, snapshot_at(190))
    );
}

#[tokio::test(start_paused = true)]
async fn a_gesture_change_is_confirmed_by_the_table_read_back() {
    let script = air7_bit3()
        .push_step(set_left_double_play())
        .push_step(read_back(0x01));
    let (outcome, s) = write(&script, LEFT_DOUBLE_PLAY).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        &confirmed(GestureAction::PlayPause, snapshot_at(1030))
    );
}

// The acknowledgement alone confirms nothing: the read-back still says next track, so the change is not
// confirmed (`dc_core::WriteState`: an answer with the old value), next track is what the earbuds
// still have, and the SET is not sent again.
#[tokio::test(start_paused = true)]
async fn an_acknowledged_gesture_the_table_does_not_show_is_not_confirmed() {
    let mut script = air7_bit3()
        .push_step(set_left_double_play())
        .push_step(read_back(0x06));
    // asked again a second after each answer with another value, until 5 s have passed
    for t in [2040, 3060, 4080, 5100] {
        let mut again = read_back(0x06);
        again.at = Some(t);
        script = script.push_step(again);
    }
    let (outcome, s) = write(&script, LEFT_DOUBLE_PLAY).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert!(matches!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: GestureAction::PlayPause,
                last_confirmed: GestureAction::NextTrack,
            },
            ..
        }
    ));
}

// A table nobody asked for while the write waits (here with the asked-for value) is dropped: it
// neither confirms the write nor changes the reading.
#[tokio::test(start_paused = true)]
async fn an_unasked_table_confirms_nothing() {
    let mut set = set_left_double_play();
    set.reply = None;
    let mut script = air7_bit3().push_step(set);
    let mut silent = read_back(0x01);
    silent.reply = None;
    silent.at = Some(3000);
    script = script.push_step(silent);
    let unasked = gesture_reply(&table_with_left_double(0x01));
    script.pushes.push((1500, raw(0x8108, 0x7E, &unasked)));
    let (outcome, s) = write(&script, LEFT_DOUBLE_PLAY).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert!(matches!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        Reading::Value {
            value: WriteState::NotConfirmed { .. },
            ..
        }
    ));
}

// Refused before a byte goes out: nothing but the init is in the script.
#[tokio::test(start_paused = true)]
async fn refusals_send_nothing() {
    let not_offered = OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::VolumeUp);
    let (outcome, _) = write(&air7_bit3(), not_offered).await;
    assert!(
        matches!(
            outcome,
            Err(ApiError::InvalidValue {
                what: "gesture action"
            })
        ),
        "{outcome:?}"
    );
    let unknown =
        OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::Unknown(0x04));
    let (outcome, _) = write(&air7_bit3(), unknown).await;
    assert!(
        matches!(outcome, Err(ApiError::InvalidValue { .. })),
        "{outcome:?}"
    );
    let single = OppoSetting::Gesture(Side::Left, Gesture::SingleTap, GestureAction::PlayPause);
    let (outcome, _) = write(&air7_bit3(), single).await;
    assert!(
        matches!(
            outcome,
            Err(ApiError::FeatureNotOnModel {
                feature: "single tap",
                ..
            })
        ),
        "{outcome:?}"
    );
    // the script's handshake answer carries an empty bitmap; then the Air 7 Pro's with bit 3 cleared
    let (outcome, _) = write(&Script::air7(), LEFT_DOUBLE_PLAY).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: NO_GESTURE_SET
        })
    );
    let mut no_bit3 = AIR7_PRO_BITMAP;
    no_bit3[1] &= !0x08;
    // The table is not read on this link; the custom equalizer list (bit 34) is.
    let mut script = without_gesture_read(Script::air7());
    script.reply(0x0100, &no_bit3);
    let (outcome, _) = write(&script, LEFT_DOUBLE_PLAY).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: NO_GESTURE_SET
        })
    );
    // The Buds Pro 2, which only the maker's own list opens: the same bit.
    let mut pro2 = without_gesture_read(Script::buds_pro_2());
    pro2.reply(0x0100, &no_bit3);
    let (outcome, _) = write(&pro2, LEFT_DOUBLE_PLAY).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: NO_GESTURE_SET
        })
    );
}

// An unconfirmed model's gestures are read; the Buds Ace 3's (PN-OPPO-168) are changed as the maker's own list has
// them, and a hold that only cycles or picks noise control there is not in it (`guard::official`).
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_models_gestures_are_changed_only_as_the_makers_list_has_them() {
    let mut script = Script::buds_ace3();
    script.reply(0x0100, &AIR7_PRO_BITMAP);
    let hold = OppoSetting::Gesture(Side::Left, Gesture::LongPress, GestureAction::GameMode);
    let (outcome, s) = write(&script, hold).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: NOT_CONFIRMED
        })
    );
    assert!(matches!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        Reading::Value {
            value: WriteState::Confirmed(GestureAction::NextTrack),
            ..
        }
    ));
}

// The earbuds refuse the change (status `02`): the write ends with that, and nothing is read back.
#[tokio::test(start_paused = true)]
async fn a_refused_gesture_change_says_so() {
    let mut set = set_left_double_play();
    set.reply = Some(vec![0x02]);
    let script = air7_bit3().push_step(set);
    let (outcome, _) = write(&script, LEFT_DOUBLE_PLAY).await;
    let Err(ApiError::Refused { reason }) = outcome else {
        panic!("{outcome:?}");
    };
    assert!(reason.contains("refused the change"), "{reason}");
}

// The Nord Buds 3's hold cycles noise control (PN-OPPO-9 names gestures; its row's hold is gesture
// 27): it is read and never written, even to an action a tap offers.
#[tokio::test(start_paused = true)]
async fn a_hold_that_cycles_noise_control_is_only_read() {
    let script = super::nord3::nord3_with(&AIR7_PRO_BITMAP);
    let hold = OppoSetting::Gesture(Side::Left, Gesture::LongPress, GestureAction::None);
    let (outcome, s) = write(&script, hold).await;
    assert!(
        matches!(outcome, Err(ApiError::NotSupported { reason }) if reason.contains("cycles noise control")),
        "{outcome:?}"
    );
    assert!(matches!(
        gesture(&s, Side::Left, Gesture::LongPress),
        Reading::Value {
            value: WriteState::Confirmed(GestureAction::NoiseControlCycle),
            ..
        }
    ));
}

// Voice assistant's byte is disputed, and a disputed byte is never written: (BudsLink `04`; the capture,
// the maker's table and hakimifr/realme-buds `03`), so it is refused before a byte goes out, with
// a reason that says so. The Air 7's double tap lists it (581 has bit 1).
// No byte goes out: the script has no `0401` step, and `write` asserts the transport saw no frame
// the script lacks (`RecordedTransport::mismatches`).
#[tokio::test(start_paused = true)]
async fn voice_assistant_is_refused_as_disputed() {
    let va = OppoSetting::Gesture(
        Side::Left,
        Gesture::DoubleTap,
        GestureAction::VoiceAssistant,
    );
    let (outcome, _) = write(&air7_bit3(), va).await;
    assert!(
        matches!(outcome, Err(ApiError::NotSupported { reason }) if reason.contains("not confirmed on this model yet, so Device Center does not set it")),
        "{outcome:?}"
    );
}

// A model that ignores the gesture read. The battery and noise control are still
// published, and every gesture it has reads "no reply".
#[tokio::test(start_paused = true)]
async fn earbuds_that_ignore_the_gesture_read_still_publish_the_rest() {
    let mut script = Script::air7();
    script.no_reply(0x0108);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert!(matches!(
        part_battery(&s, Part::Left),
        Reading::Value { .. }
    ));
    assert!(matches!(oppo(&s).noise_control, Reading::Value { .. }));
    for side in Side::ALL {
        for g in [Gesture::DoubleTap, Gesture::TripleTap, Gesture::LongPress] {
            assert_eq!(
                gesture(&s, side, g),
                &Reading::Error(ReadError::NoReply),
                "{side:?} {g:?}"
            );
        }
    }
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// `script` without its gesture read.
fn without_gesture_read(mut script: Script) -> Script {
    let before = script.steps.len();
    script.steps.retain(|s| s.command != 0x0108);
    // The init's end moves up with it.
    let removed = before.saturating_sub(script.steps.len());
    script.custom_at = script.custom_at.map(|at| at.saturating_sub(removed));
    script.numbered()
}

// Where the bitmap read on this link has bit 3 clear, the table is not asked for, at
// init or refresh; the gestures say why. A handshake answer with no bitmap byte (the scripts' `00`)
// is no bitmap: the table is still read there (the other tests).
#[tokio::test(start_paused = true)]
async fn no_gesture_read_where_the_bitmap_lacks_bit_3() {
    let mut no_bit3 = AIR7_PRO_BITMAP;
    no_bit3[1] &= !0x08;
    let mut script = without_gesture_read(Script::air7());
    script.reply(0x0100, &no_bit3);
    let again: Vec<Step> = script
        .steps
        .iter()
        .filter(|s| {
            [
                0x0105, 0x0106, 0x010C, 0x010D, 0x010F, 0x012C, 0x0122, 0x0112,
            ]
            .contains(&s.command)
        })
        .cloned()
        .collect();
    for (i, mut s) in again.into_iter().enumerate() {
        s.at = (i == 0).then_some(1000);
        script = script.push_step(s);
    }
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert!(matches!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        Reading::Unsupported { reason } if reason.contains("do not list gestures")
    ));
    h.at(1000).await;
    h.refresh().await;
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A later link whose bitmap has bit 3 reads the table again: the earlier link's reason does not
// stay.
#[tokio::test(start_paused = true)]
async fn a_later_link_with_bit_3_reads_the_gestures_again() {
    let mut no_bit3 = AIR7_PRO_BITMAP;
    no_bit3[1] &= !0x08;
    let mut first = without_gesture_read(Script::air7());
    first.reply(0x0100, &no_bit3);
    let mut h = start(&first.text(), Some(2000)).await;
    h.init_done().await;
    let (earlier, _, _) = h.ended().await;
    let mut h = start_after(earlier, &air7_bit3().text(), None).await;
    // the earlier snapshot is already "settled", so wait for the table itself
    let s = h
        .until("the gesture table", |s| {
            matches!(
                gesture(s, Side::Left, Gesture::DoubleTap),
                Reading::Value {
                    value: WriteState::Confirmed(_),
                    freshness: Freshness::Snapshot { .. }
                }
            )
        })
        .await;
    assert_eq!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        &confirmed(GestureAction::NextTrack, snapshot_at(190))
    );
}

// A handshake answer with a non-zero status is no bitmap (`Capabilities::from_reply`
// is `None`), so the table is still read, and the gestures come from it.
#[tokio::test(start_paused = true)]
async fn the_gestures_are_read_where_the_handshake_gives_no_bitmap() {
    let mut script = Script::air7();
    script.reply(0x0100, &[0x01]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert!(matches!(
        gesture(&s, Side::Left, Gesture::DoubleTap),
        Reading::Value {
            value: WriteState::Confirmed(_),
            ..
        }
    ));
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A reported `0D` (switch device in the maker's table, `0A` in BudsLink: disputed)
// reads as an unnamed byte, as "function 0x0d" in dcx and `{"unknown": 13}` in JSON.
#[tokio::test(start_paused = true)]
async fn a_reported_0d_reads_as_an_unnamed_function() {
    let mut script = Script::air7();
    script.reply(0x0108, &gesture_reply(&table_with_left_double(0x0D)));
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    let left_double = gesture(&s, Side::Left, Gesture::DoubleTap);
    assert!(
        matches!(
            left_double,
            Reading::Value {
                value: WriteState::Confirmed(GestureAction::Unknown(0x0D)),
                ..
            }
        ),
        "{left_double:?}"
    );
    assert_eq!(GestureAction::Unknown(0x0D).name(), "function 0x0d");
}
