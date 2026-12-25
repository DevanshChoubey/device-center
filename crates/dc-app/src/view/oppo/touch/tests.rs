//! Every expected text is the mock's (design/mock/index.html `pageOppoTouch`, scenes
//! `oppo-touch…`, approved 2026-12-21 by the coordinator, under the owner's delegation). Which
//! gestures and actions a model has, and which are sent, is dc-protocol's table and guard.

use dc_api::ApiError;
use dc_core::{Brand, Freshness, LinkState, Timestamp};

use super::super::tests::{NAME, live, not_confirmed, of, oppo, pending, readings, row_of, trail};
use super::*;
use crate::view::fixtures::now;

/// The mock's Trail Buds (`OX_DEF`), with voice assistant on the right double tap.
fn buds() -> DeviceSnapshot {
    let mut s = trail();
    readings(&mut s).gestures = OppoGestures::each(|side, gesture| {
        live(match (gesture, side) {
            (Gesture::SingleTap, _) => GestureAction::PlayPause,
            (Gesture::DoubleTap, Side::Left) => GestureAction::PreviousTrack,
            (Gesture::DoubleTap, Side::Right) => GestureAction::NextTrack,
            (Gesture::TripleTap, Side::Left) => GestureAction::GameMode,
            (Gesture::TripleTap, Side::Right) => GestureAction::None,
            (Gesture::LongPress, _) => GestureAction::NoiseControlCycle,
        })
    });
    s
}

fn page_of(s: &DeviceSnapshot) -> TouchPage {
    page(s, &Writes::new(), &now()).expect("the device has the page")
}

fn body_of(p: &TouchPage, side: usize, gesture: Gesture) -> &Body {
    &p.sides[side]
        .rows
        .iter()
        .find(|r| r.title == gesture_title(gesture))
        .expect("the gesture's row")
        .body
}

fn chips_of(p: &TouchPage, side: usize, gesture: Gesture) -> &Chips {
    match body_of(p, side, gesture) {
        Body::Chips(c) => c,
        other @ (Body::Reading | Body::Dash(_) | Body::Value { .. }) => {
            panic!("chips expected, got {other:?}")
        }
    }
}

fn on(c: &Chips) -> Vec<&'static str> {
    c.chips.iter().filter(|c| c.on).map(|c| c.label).collect()
}

// The Nord Buds 4 is on `guard::GESTURE_WRITES`.
#[test]
fn each_earbud_shows_its_confirmed_actions() {
    let p = page_of(&buds());
    assert_eq!(
        p.sides.each_ref().map(|g| g.title),
        ["Left earbud", "Right earbud"]
    );
    assert_eq!(on(chips_of(&p, 0, Gesture::DoubleTap)), ["Previous track"]);
    assert_eq!(on(chips_of(&p, 1, Gesture::DoubleTap)), ["Next track"]);
    assert_eq!(on(chips_of(&p, 1, Gesture::TripleTap)), ["Nothing"]);
    assert_eq!(p.note.as_deref(), Some(CONFIRMED_NOTE));
    assert_eq!(
        row_sub(&buds()).as_deref(),
        Some("Single tap, double tap, triple tap, touch and hold")
    );
}

// Every chip but the one that is on writes its own earbud, gesture and action, and each of them is
// one dc-api sends.
#[test]
fn a_chip_writes_only_what_this_app_sends() {
    let s = buds();
    let (model, _) = drawn_model(&s).unwrap();
    let p = page_of(&s);
    for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
        for gesture in Gesture::ALL {
            let Body::Chips(c) = body_of(&p, i, gesture) else {
                continue;
            };
            for (n, chip) in c.chips.iter().enumerate() {
                let want = OppoSetting::Gesture(side, gesture, chip.value);
                if chip.on {
                    assert_eq!(c.write(n), None);
                } else {
                    assert_eq!(c.write(n), oppo(want));
                    assert!(changes(model, want), "{want:?}");
                }
            }
            assert_eq!(c.write(c.chips.len()), None);
        }
    }
}

#[test]
fn a_change_waits_and_locks_the_rest() {
    let mut s = buds();
    readings(&mut s).gestures.left.double_tap =
        pending(GestureAction::PlayPause, GestureAction::PreviousTrack);
    let p = page_of(&s);
    let c = chips_of(&p, 0, Gesture::DoubleTap);
    assert_eq!(on(c), ["Previous track"], "the confirmed action stays on");
    let waiting: Vec<&str> = c
        .chips
        .iter()
        .filter(|c| c.pending)
        .map(|c| c.label)
        .collect();
    assert_eq!(waiting, ["Play or pause"]);
    assert_eq!(
        c.line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm\u{2026}"))
    );
    assert!(!c.enabled);
    assert!(!chips_of(&p, 1, Gesture::SingleTap).enabled);
}

#[test]
fn a_change_not_confirmed_offers_try_again() {
    let mut s = buds();
    readings(&mut s).gestures.left.double_tap =
        not_confirmed(GestureAction::PlayPause, GestureAction::PreviousTrack);
    let p = page_of(&s);
    let c = chips_of(&p, 0, Gesture::DoubleTap);
    assert_eq!(
        c.line,
        WriteLine::NotConfirmed {
            text: format!("{NAME} did not confirm the change. Still Previous track."),
        }
    );
    assert_eq!(
        c.retry,
        oppo(OppoSetting::Gesture(
            Side::Left,
            Gesture::DoubleTap,
            GestureAction::PlayPause
        ))
    );
}

// Voice assistant's byte is disputed between the sources, so it is never sent; 0x0D has no name.
#[test]
fn an_action_this_app_cannot_set_is_still_shown() {
    let mut s = buds();
    let g = &mut readings(&mut s).gestures;
    g.left.triple_tap = live(GestureAction::VoiceAssistant);
    g.right.double_tap = live(GestureAction::Unknown(0x0D));
    let p = page_of(&s);
    let voice = chips_of(&p, 0, Gesture::TripleTap);
    assert_eq!(on(voice), ["Voice assistant"]);
    assert_eq!(
        voice.notice.as_deref(),
        Some(
            "Device Center cannot set Voice assistant on these earbuds. After a change, set it again in the OnePlus app."
        )
    );
    let unknown = chips_of(&p, 1, Gesture::DoubleTap);
    assert_eq!(on(unknown), Vec::<&str>::new());
    assert_eq!(
        unknown.notice.as_deref(),
        Some("Double tap: unrecognised value (0x0D). No option is selected.")
    );
}

// The OnePlus Buds Pro 2 is not on `guard::GESTURE_WRITES`: its owner line names no gestures. The Buds 4 is since 2026-12-24.
#[test]
fn a_model_not_named_has_values_and_no_control() {
    let mut s = of(Brand::OnePlus, "Buds Pro 2");
    readings(&mut s).gestures = OppoGestures::each(|_, _| live(GestureAction::PlayPause));
    let p = page_of(&s);
    for row in p.sides.iter().flat_map(|g| &g.rows) {
        assert_eq!(
            row.body,
            Body::Value {
                value: "Play or pause".to_owned(),
                line: None,
            },
            "{}",
            row.title
        );
    }
    assert_eq!(
        p.note.as_deref(),
        Some(
            "Device Center only shows the gestures of this model. Change them in the OnePlus app."
        )
    );
}

// Two public sources open the gestures of the OPPO Enco Air, and neither says that somebody tried one there
// (`guard::two_sources`): the chips of a confirmed model, only the functions both list, and the sentence that mice
// and keyboards have for it.
#[test]
fn gestures_nobody_is_known_to_have_tried_say_so() {
    let mut s = row_of(dc_api::oppo::model_by_product_id(0x06_1810).expect("in the table"));
    readings(&mut s).gestures = OppoGestures::each(|_, _| live(GestureAction::None));
    let p = page_of(&s);
    let labels = |gesture| -> Vec<&str> {
        let chips = chips_of(&p, 0, gesture);
        assert!(chips.enabled);
        chips.chips.iter().map(|c| c.label).collect()
    };
    // derived-upstream: Omega-Destroyer/PairFree 629c134, data/oneplus/devices.json L1165-L1244, and Gadgetbridge's
    // OppoEncoAirCoordinator.java L52-L77 (05de261): none, play/pause, previous, next; none, game mode; none, volume.
    assert_eq!(labels(Gesture::DoubleTap).len(), 4);
    assert_eq!(labels(Gesture::TripleTap).len(), 2);
    assert_eq!(labels(Gesture::LongPress).len(), 3);
    assert_eq!(
        p.note.as_deref(),
        Some(
            "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried to change a gesture of this model yet. A change counts only when the earbuds confirm it."
        )
    );
}

// One button, gestures not ported (`OppoModel::gestures_not_ported`): no row and no page.
#[test]
fn a_model_whose_gestures_are_not_read_has_no_page() {
    let s = of(Brand::Realme, "Buds Wireless 5 ANC");
    assert!(!has_page(&s));
    assert_eq!(row_sub(&s), None);
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

#[test]
fn not_connected_draws_no_action() {
    let mut s = buds();
    s.link = LinkState::NotConnected { last_seen: None };
    let p = page_of(&s);
    for row in p.sides.iter().flat_map(|g| &g.rows) {
        assert_eq!(row.body, Body::Dash(NOT_CONNECTED.to_owned()));
    }
    assert_eq!(p.note.as_deref(), Some(OFF_NOTE));
    assert_eq!(row_sub(&s).as_deref(), Some(NOT_CONNECTED));
}

#[test]
fn values_of_an_earlier_link_are_locked() {
    let mut s = buds();
    readings(&mut s).gestures.left.single_tap = Reading::Value {
        value: WriteState::Confirmed(GestureAction::PlayPause),
        freshness: Freshness::Stale {
            since: Timestamp::from_millis(0),
        },
    };
    let p = page_of(&s);
    assert!(!chips_of(&p, 0, Gesture::SingleTap).enabled);
    assert_eq!(p.note.as_deref(), Some(EARLIER_NOTE));
}

#[test]
fn a_refusal_is_said_at_its_own_gesture() {
    let s = buds();
    let mut writes = Writes::new();
    let refused = setting(Side::Right, Gesture::SingleTap, GestureAction::None);
    writes.refuse(s.id, refused, ApiError::NotConnected);
    let p = page(&s, &writes, &now()).unwrap();
    assert_eq!(
        chips_of(&p, 1, Gesture::SingleTap).line,
        WriteLine::Refused("The device is not connected; connect it and try again.".to_owned())
    );
    assert_eq!(chips_of(&p, 0, Gesture::SingleTap).line, WriteLine::None);
    // over a change that was not confirmed too, with no "Try again"
    let mut s = s;
    readings(&mut s).gestures.right.single_tap =
        not_confirmed(GestureAction::None, GestureAction::PlayPause);
    let p = page(&s, &writes, &now()).unwrap();
    let chips = chips_of(&p, 1, Gesture::SingleTap);
    assert!(
        matches!(chips.line, WriteLine::Refused(_)),
        "{:?}",
        chips.line
    );
    assert_eq!(chips.retry, None);
}

#[test]
fn a_gesture_not_read_is_a_skeleton_then_a_reason() {
    let mut s = buds();
    readings(&mut s).gestures = OppoGestures::default();
    s.link = LinkState::Connected { since: now().at };
    let p = page_of(&s);
    assert_eq!(body_of(&p, 0, Gesture::SingleTap), &Body::Reading);
    assert_eq!(p.note.as_deref(), Some(READING_NOTE));
    s.link = trail().link;
    let p = page_of(&s);
    assert!(matches!(body_of(&p, 0, Gesture::SingleTap), Body::Dash(_)));
}

// Scenes `oppo-byname-touch` and `oppo-byname-ro-touch` (approved 2026-12-24 and 2026-12-23 by the
// coordinator, under the owner's delegation, G156).
#[test]
fn earbuds_known_by_name_have_the_chips_of_a_confirmed_model_only() {
    let by_name = |id| {
        let mut s = buds();
        let named = super::super::tests::named_only();
        (s.model, s.brand) = (named.model, named.brand);
        readings(&mut s).product_id = None;
        readings(&mut s).by_name = Some(id);
        s
    };
    assert_eq!(page_of(&by_name(0x06_7014)), page_of(&buds()));

    // An action the model does not have: shown, and off with its reason.
    let mut s = by_name(0x06_7014);
    readings(&mut s).gestures.left.double_tap = live(GestureAction::Unknown(0x0D));
    let p = page_of(&s);
    let c = chips_of(&p, 0, Gesture::DoubleTap);
    assert!(!c.enabled);
    assert_eq!(
        c.notice.as_deref(),
        Some(
            "Double tap: unrecognised value (0x0D). It can be changed once the earbuds say which model they are."
        )
    );
    assert!(chips_of(&p, 1, Gesture::DoubleTap).enabled);

    // OnePlus Buds Ace 3: no owner has confirmed it.
    let s = by_name(0x06_6414);
    if let Some(p) = page(&s, &Writes::new(), &now()) {
        assert!(
            p.sides
                .iter()
                .flat_map(|g| &g.rows)
                .all(|r| !matches!(r.body, Body::Chips(_)))
        );
        assert_eq!(
            p.note.as_deref(),
            Some(
                "These earbuds are recognised by their name, so changes are off until they say which model they are."
            )
        );
    }
}
