//! The gestures of Huawei earbuds: asked for right before a change, and done only when the earbuds say the new value.
//!
//! provenance: the frames named `REAL_` are recorded ones of real earbuds (`OpenFreebuds` d362277 `test_gestures.py`); the others are
//! made in their layout, and which model has which gesture is `dc_protocol::huawei::gestures`.

use dc_protocol::huawei::gestures::{Ask, Row};

use super::*;
use crate::huawei::{GestureAction as A, Slot, gesture_no_way_back, settings_not_tried};

const SIX: &str = "HUAWEI FreeBuds 6i";
const REAL_ASK_TAPS: &str = "out 5a 00 07 00 01 20 01 00 02 00 e8 97";
/// Left play or pause, right next.
const REAL_TAPS: &str =
    "in 5a 00 17 00 01 20 01 01 01 02 01 02 03 05 01 07 02 00 ff 04 01 ff 06 02 00 ff cf 60";
const REAL_LEFT_NEXT: &str = "out 5a 00 06 00 01 1f 01 01 02 03 c1";
const REAL_LEFT_NEXT_ACK: &str = "in 5a 00 06 00 01 1f 03 01 00 4d e3";

/// The question, as the guard writes it.
pub(super) fn question(ask: Ask) -> String {
    let fields: &[(u8, &[u8])] = match ask {
        Ask::PinchOnce => &[(1, &[0]), (2, &[2])],
        Ask::PinchTwice => &[(1, &[1]), (2, &[2])],
        Ask::PinchThreeTimes => &[(1, &[2]), (2, &[2])],
        Ask::PinchHold => &[(1, &[3]), (2, &[0])],
        Ask::DoubleTap | Ask::TripleTap | Ask::Hold | Ask::Steps | Ask::Swipe => {
            &[(1, &[]), (2, &[])]
        }
    };
    made("out", ask.command(), fields)
}

/// An answer: `value` of a side (0 left, 1 right), or the first choice of the model.
pub(super) fn answer(row: &Row, ask: Ask, value: impl Fn(usize) -> Option<u8>) -> String {
    let slot = row.slots().find(|slot| slot.ask() == ask).unwrap();
    let first = row.actions(slot)[0].1;
    let [left, right] = [0, 1].map(|side| [value(side).unwrap_or(first)]);
    match ask {
        Ask::PinchOnce => made(
            "in",
            0x2B93,
            &[(1, &[0]), (2, &[2]), (3, &left), (4, &right)],
        ),
        Ask::PinchTwice => made(
            "in",
            0x2B93,
            &[(1, &[1]), (2, &[2]), (3, &left), (4, &right)],
        ),
        Ask::PinchThreeTimes => made(
            "in",
            0x2B93,
            &[(1, &[2]), (2, &[2]), (3, &left), (4, &right)],
        ),
        Ask::PinchHold => made(
            "in",
            0x2B93,
            &[(1, &[3]), (2, &[0]), (3, &left), (4, &right)],
        ),
        Ask::Swipe if row.slots().any(|s| s == Slot::Swipe) => {
            made("in", ask.command(), &[(1, &left)])
        }
        Ask::DoubleTap | Ask::TripleTap | Ask::Hold | Ask::Steps | Ask::Swipe => {
            made("in", ask.command(), &[(1, &left), (2, &right)])
        }
    }
}

/// Connecting to a model without noise control or an equalizer: a `FreeBuds` SE 2 (double and triple taps).
fn se_2(taps: &str, more: &[(u32, &str)]) -> Vec<(u32, String)> {
    let mut lines = vec![
        (0, ASK_INFO.to_owned()),
        (0, ASK_BATTERY.to_owned()),
        (100, info("BTFT0011-000147")),
        (100, ASK_WEAR.to_owned()),
        (100, ASK_LATENCY.to_owned()),
        (100, REAL_ASK_TAPS.to_owned()),
        (100, question(Ask::TripleTap)),
        (110, BATTERY.to_owned()),
        (120, WEAR_ON.to_owned()),
        (130, LATENCY_OFF.to_owned()),
        (140, taps.to_owned()),
        (
            150,
            made("in", 0x0126, &[(1, &[7]), (2, &[2]), (3, &[2, 7, 0xFF])]),
        ),
    ];
    lines.extend(more.iter().map(|(at, l)| (*at, (*l).to_owned())));
    lines
}

async fn device(name: &str, lines: &[(u32, String)]) -> Device {
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    connect(name, &lines).await
}

const SE_2: &str = "HUAWEI FreeBuds SE 2";
const LEFT_NEXT: HuaweiSetting = HuaweiSetting::Gesture(Slot::DoubleTapLeft, A::Next);

fn now(e: &Device, slot: Slot) -> Option<A> {
    let h = e.readings();
    confirmed(&h.gestures.iter().find(|g| g.slot == slot).unwrap().reading)
}

fn refused(outcome: &Outcome) -> &'static str {
    match outcome {
        Err(ApiError::Refused { reason }) => reason,
        Ok(_) | Err(_) => panic!("{outcome:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_gesture_is_read_changed_once_and_read_back() {
    let after = made(
        "in",
        0x0120,
        &[(1, &[2]), (2, &[2]), (3, &[1, 7, 2, 0, 0xFF])],
    );
    let lines = se_2(
        REAL_TAPS,
        &[
            (1000, REAL_ASK_TAPS),
            (1040, REAL_TAPS),
            (1040, REAL_LEFT_NEXT),
            (1080, REAL_LEFT_NEXT_ACK),
            (1080, REAL_ASK_TAPS),
            (1120, &after),
        ],
    );
    let e = device(SE_2, &lines).await;
    assert_eq!(now(&e, Slot::DoubleTapLeft), Some(A::PlayPause));
    assert_eq!(now(&e, Slot::DoubleTapRight), Some(A::Next));
    assert_eq!(now(&e, Slot::TripleTapLeft), Some(A::Previous));
    assert!(!e.state.borrow().awaiting_first_read);
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(LEFT_NEXT).await, CONFIRMED);
    assert_eq!(now(&e, Slot::DoubleTapLeft), Some(A::Next));
    assert_eq!(now(&e, Slot::DoubleTapRight), Some(A::Next));
    // What it already does is not sent.
    assert_eq!(e.set(LEFT_NEXT).await, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_when_the_last_question_says_otherwise() {
    // The left earbud got a value of Huawei's app in the meantime, 21 for a recording.
    let foreign = made("in", 0x0120, &[(1, &[21]), (2, &[2])]);
    let without_left = made("in", 0x0120, &[(2, &[2])]);
    let already = made("in", 0x0120, &[(1, &[2]), (2, &[2])]);
    let lines = se_2(
        REAL_TAPS,
        &[
            (1000, REAL_ASK_TAPS),
            (1040, &without_left),
            (2000, REAL_ASK_TAPS),
            (2040, &foreign),
        ],
    );
    let e = device(SE_2, &lines).await;
    e.sleep_until_ms(1000).await;
    assert!(refused(&e.set(LEFT_NEXT).await).contains("nothing was sent"));
    e.sleep_until_ms(2000).await;
    assert!(refused(&e.set(LEFT_NEXT).await).contains("does not replace it"));
    let h = e.readings();
    let left = h.gestures.iter().find(|g| g.slot == Slot::DoubleTapLeft);
    let left = left.unwrap().reading.value().unwrap();
    assert_eq!(left.shown(), &A::Unknown(21));
    // The other earbud's gesture has a command field of its own.
    let model = model_by_name(SE_2).unwrap();
    assert!(gesture_no_way_back(model, &h, Slot::DoubleTapLeft).is_some());
    assert_eq!(gesture_no_way_back(model, &h, Slot::DoubleTapRight), None);
    e.check();

    let lines = se_2(REAL_TAPS, &[(1000, REAL_ASK_TAPS), (1040, &already)]);
    let e = device(SE_2, &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(LEFT_NEXT).await, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_sleep_are_sent_no_change() {
    let e = device(SE_2, &se_2(REAL_TAPS, &[(1000, REAL_ASK_TAPS)])).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(LEFT_NEXT).await, NOT_CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_without_an_answer_is_read_back_once_all_the_same() {
    let after = made("in", 0x0120, &[(1, &[2]), (2, &[2])]);
    let start = [
        (1000, REAL_ASK_TAPS),
        (1040, REAL_TAPS),
        (1040, REAL_LEFT_NEXT),
        (3040, REAL_ASK_TAPS),
    ];
    let mut lines = se_2(REAL_TAPS, &start);
    lines.push((3080, after));
    let e = device(SE_2, &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(LEFT_NEXT).await, CONFIRMED);
    e.check();
    // Still the old value: not done, and not sent again.
    let mut lines = se_2(REAL_TAPS, &start);
    lines.push((3080, REAL_TAPS.to_owned()));
    let e = device(SE_2, &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(LEFT_NEXT).await, NOT_CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_lost_link_ends_the_change() {
    let lines = se_2(
        REAL_TAPS,
        &[
            (1000, REAL_ASK_TAPS),
            (1040, REAL_TAPS),
            (1040, REAL_LEFT_NEXT),
        ],
    );
    let e = device(SE_2, &lines).await;
    e.sleep_until_ms(1000).await;
    let (tx, rx) = oneshot::channel();
    let change = SessionCommand::Set(Setting::Huawei(LEFT_NEXT), tx);
    e.commands.send(change).await.unwrap();
    sleep(Duration::from_millis(100)).await;
    e.commands.send(SessionCommand::Close).await.unwrap();
    assert_eq!(rx.await.unwrap(), NOT_CONFIRMED);
    sleep(Duration::from_millis(10)).await;
    e.check();
    let h = e.readings();
    assert!(h.gestures.iter().all(|g| matches!(
        g.reading,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    )));
}

#[tokio::test(start_paused = true)]
async fn what_the_model_or_the_earbuds_do_not_offer_is_refused() {
    let few = made("in", 0x0120, &[(1, &[1]), (2, &[2]), (3, &[1, 2])]);
    let e = device(SE_2, &se_2(&few, &[])).await;
    for (slot, action) in [
        // Not in the earbuds' own list, not in Huawei's for the gesture, no value of a setting, no gesture of the model.
        (Slot::DoubleTapLeft, A::Previous),
        (Slot::TripleTapLeft, A::PlayPause),
        (Slot::DoubleTapLeft, A::Unknown(7)),
        (Slot::DoubleTapLeft, A::Differs(1, 2)),
        (Slot::HoldLeft, A::NoiseControl),
        (Slot::PinchOnce, A::Nothing),
    ] {
        let outcome = e.set(HuaweiSetting::Gesture(slot, action)).await;
        assert!(
            matches!(outcome, Err(ApiError::Refused { .. })),
            "{slot:?} {action:?}"
        );
    }
    e.check();
}

/// Connecting to a `FreeLace` Pro 2, whose gestures are press and hold and its noise modes.
fn freelace(more: Vec<(u32, String)>) -> Vec<(u32, String)> {
    let hold = |byte| made("in", 0x2B17, &[(1, &[byte])]);
    let mut lines = vec![
        (0, ASK_INFO.to_owned()),
        (0, ASK_BATTERY.to_owned()),
        (100, info("BTFT0020-00014D")),
        (100, ASK_NOISE.to_owned()),
        (100, ASK_LATENCY.to_owned()),
        (100, question(Ask::Hold)),
        (100, question(Ask::Steps)),
        (110, made("in", 0x0108, &[(1, &[77]), (3, &[0])])),
        (120, NC_DYNAMIC.to_owned()),
        (130, LATENCY_OFF.to_owned()),
        (140, hold(10)),
        (150, made("in", 0x2B19, &[(1, &[2])])),
    ];
    lines.extend(more);
    lines
}

#[tokio::test(start_paused = true)]
async fn press_and_hold_is_asked_again_before_its_noise_modes_are_changed() {
    let name = "HUAWEI FreeLace Pro 2";
    let change = HuaweiSetting::Gesture(Slot::Steps, A::CancellingOff);
    let steps = |byte| made("in", 0x2B19, &[(1, &[byte])]);
    let hold = |fields: &[(u8, &[u8])]| made("in", 0x2B17, fields);
    // It does nothing by now, or the answer does not say: the modes are not even asked for, and nothing is sent.
    for (now, why) in [
        (hold(&[(1, &[0xFF])]), "set to noise control"),
        (hold(&[(3, &[10])]), "nothing was sent"),
    ] {
        let e = device(
            name,
            &freelace(vec![(1000, question(Ask::Hold)), (1040, now)]),
        )
        .await;
        e.sleep_until_ms(1000).await;
        assert!(refused(&e.set(change).await).contains(why));
        assert_eq!(now_or_last(&e, Slot::Steps), A::AllModes);
        e.check();
    }
    let lines = freelace(vec![
        (1000, question(Ask::Hold)),
        (1040, hold(&[(1, &[10])])),
        (1040, question(Ask::Steps)),
        (1080, steps(2)),
        (1080, made("out", 0x2B18, &[(1, &[1])])),
        (1120, made("in", 0x2B18, &[(3, &[0])])),
        (1120, question(Ask::Steps)),
        (1160, steps(1)),
    ]);
    let e = device(name, &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(change).await, CONFIRMED);
    e.check();
}

/// What the gesture does by the last answer, whatever became of a change.
fn now_or_last(e: &Device, slot: Slot) -> A {
    let h = e.readings();
    let one = h.gestures.iter().find(|g| g.slot == slot).unwrap();
    *one.reading.value().unwrap().shown()
}

#[test]
fn the_steps_wait_for_press_and_hold_and_two_values_stay_two() {
    let model = model_by_name(SIX).unwrap();
    let mut h = HuaweiReadings::unread(model, &ReadError::NotReadYet);
    let mut say = |slot, action| {
        slot_of(&mut h, slot).unwrap().reading = Reading::Value {
            value: WriteState::Confirmed(action),
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(1),
            },
        };
    };
    say(Slot::HoldLeft, A::Assistant);
    say(Slot::StepsLeft, A::AllModes);
    say(Slot::HoldRight, A::NoiseControl);
    say(Slot::StepsRight, A::AllModes);
    say(Slot::Swipe, A::Differs(0, 0xFF));
    let why = |slot| gesture_no_way_back(model, &h, slot);
    assert!(
        why(Slot::StepsLeft)
            .unwrap()
            .contains("set to noise control")
    );
    assert_eq!(why(Slot::StepsRight), None);
    // Both values are known, so a choice for both may be made; with an unknown one it may not.
    assert_eq!(why(Slot::Swipe), None);
    slot_of(&mut h, Slot::Swipe).unwrap().reading = Reading::Value {
        value: WriteState::Confirmed(A::Differs(0, 9)),
        freshness: Freshness::Snapshot {
            read_at: Timestamp::from_millis(1),
        },
    };
    assert!(gesture_no_way_back(model, &h, Slot::Swipe).is_some());
}

#[test]
fn the_page_names_the_gestures_nobody_tried() {
    let said = |name: &str| settings_not_tried(model_by_name(name).unwrap());
    let five = said("HUAWEI FreeBuds 5").unwrap();
    assert!(
        five.contains("double tap, triple tap, press and hold, swipe"),
        "{five}"
    );
    assert!(five.contains("the maker's own app"), "{five}");
    // OpenFreebuds ticks every gesture of the 6i as used on a real pair.
    assert!(said(SIX).is_none_or(|s| !s.contains("tap")));
}

// provenance: derived-upstream, PairFree 67877f47 docs/huawei/PROTOCOL.md L194-L195; frames assembled from its tags and values.
#[tokio::test(start_paused = true)]
async fn the_freebuds_3i_is_asked_for_its_lists_and_writes_back_only_what_they_have() {
    const NAME: &str = "HUAWEI FreeBuds 3i";
    let ask = |command| {
        let none: &[u8] = &[];
        made("out", command, &[(1, none), (2, none), (3, none)])
    };
    // Left next by its second number 4, right play or pause; the list has 4 and not 2.
    let taps = made("in", 0x0120, &[(1, &[4]), (2, &[1]), (3, &[0, 1, 4, 0xFF])]);
    let hold = made("in", 0x2B17, &[(1, &[0xFF]), (2, &[5]), (3, &[3, 5, 0xFF])]);
    let set = made("out", 0x2B16, &[(2, &[3])]);
    let after = made("in", 0x2B17, &[(1, &[0xFF]), (2, &[3]), (3, &[3, 5, 0xFF])]);
    let battery = made("out", 0x0108, &[(1, &[])]);
    let lines = vec![
        (0, ASK_INFO.to_owned()),
        (0, battery),
        (100, info("BTFT0011-000039")),
        (100, ask(0x0120)),
        (100, ask(0x2B17)),
        (110, BATTERY.to_owned()),
        (140, taps),
        (150, hold.clone()),
        (1000, ask(0x2B17)),
        (1040, hold),
        (1040, set),
        (1080, made("in", 0x2B16, &[(127, &[0, 1, 0x86, 0xA0])])),
        (1080, ask(0x2B17)),
        (1120, after),
    ];
    let e = device(NAME, &lines).await;
    e.check();
    assert_eq!(now(&e, Slot::DoubleTapLeft), Some(A::Next));
    assert_eq!(now(&e, Slot::HoldCycle), Some(A::AllModes));
    // The left value could not be set again, so that earbud is left alone; the right one can.
    let model = model_by_name(NAME).unwrap();
    let h = e.readings();
    assert!(gesture_no_way_back(model, &h, Slot::DoubleTapLeft).is_some());
    assert_eq!(gesture_no_way_back(model, &h, Slot::DoubleTapRight), None);
    assert!(gesture_no_way_back(model, &h, Slot::HoldCycle).is_none());
    e.sleep_until_ms(1000).await;
    let change = HuaweiSetting::Gesture(Slot::HoldCycle, A::CancellingOff);
    assert_eq!(e.set(change).await, CONFIRMED);
    assert_eq!(now(&e, Slot::HoldCycle), Some(A::CancellingOff));
    e.check();
}
