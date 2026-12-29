//! The page of what else a magnetic key can do.
//!
//! derived-doc: the texts are the mock's (design/mock/magnetic.js, scenes `in-more*`). What the keyboard says is made up. The service is a fake
//! one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    Counts, InputSnapshot, InputState, JobChange, KeyAction, KeyJob, KeyJobs, KeyPosition,
    KeyRequest, KeyStroke, KeyWrite, MediaKey, OtherAction,
};
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const A: KeyPosition = KeyPosition(9);
const D: KeyPosition = KeyPosition(21);
const W: KeyPosition = KeyPosition(14);
const S: KeyPosition = KeyPosition(15);

const PAIR: KeyJob = KeyJob::LastWins { with: D };

/// The FUN60 Ultra with these second jobs, with no key changed.
fn with_jobs(jobs: &[(KeyPosition, KeyJob)]) -> InputSnapshot {
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    keys.jobs = KeyJobs {
        last_wins: true,
        tap_hold: true,
        stays: true,
        lets_go: true,
        repeats: true,
        not_tried: true,
        one_of: None,
        by_letter: None,
    };
    for depth in &mut keys.depths {
        let job = jobs.iter().find(|j| j.0 == depth.position);
        depth.job = Some(job.map_or(KeyJob::None, |j| j.1));
    }
    keys.changed_jobs = jobs.iter().map(|j| (j.0, KeyJob::None)).collect();
    s
}

fn in_use() -> InputSnapshot {
    with_jobs(&[(A, PAIR), (D, KeyJob::LastWins { with: A })])
}

fn told(mut s: InputSnapshot, change: KeyWrite) -> InputSnapshot {
    s.keys.as_mut().unwrap().change = Some(change);
    s
}

fn not_confirmed(s: InputSnapshot, differing: Vec<KeyPosition>) -> InputSnapshot {
    let requested = KeyRequest::Job(A, JobChange::Use(PAIR));
    told(
        s,
        KeyWrite::NotConfirmed {
            requested,
            differing,
        },
    )
}

fn open_in(s: &InputSnapshot, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, InputSub::Jobs));
    rig.advance_ms(100);
    (rig, fake)
}

fn open(s: &InputSnapshot) -> (Rig, Fake) {
    open_in(s, ThemeMode::Dark)
}

fn says(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

#[test]
fn the_page_is_there_only_where_a_source_names_the_jobs() {
    let device = |s: &InputSnapshot| {
        let fake = Fake::with(vec![s.clone()]);
        let mut rig = home(&fake, ThemeMode::Dark);
        rig.resize(1140.0, 1700.0, 1.0);
        rig.go(Route::Device(s.peripheral.id));
        rig
    };
    hides("closed", &device(&fun60()), &["Second jobs"]);
    shows(
        "none",
        &device(&with_jobs(&[])),
        &["Second jobs", "No key has one"],
    );
    let mut rig = device(&in_use());
    shows("two", &rig, &["Second jobs", "2 keys have one"]);
    rig.click("Second jobs");
    assert_eq!(
        rig.route(),
        Route::Input(in_use().peripheral.id, InputSub::Jobs)
    );
    // Closed again: the page goes.
    let (rig, _) = open(&fun60());
    assert_eq!(rig.route(), Route::Device(fun60().peripheral.id));
}

#[test]
fn a_pair_is_chosen_in_the_drawing_and_sent_once() {
    let (mut rig, fake) = open(&with_jobs(&[]));
    rig.click("A");
    let chips = ["Nothing more", "Last key wins", "Tap and hold", "Stays on"];
    shows("start", &rig, &chips);
    assert!(says(&rig, "A does one thing, however it is pressed."));
    hides("start", &rig, &["Use it", "Second key deeper down"]);
    assert!(says(
        &rig,
        "nobody has tried how second jobs of a key work on this model yet"
    ));

    rig.click("Last key wins");
    shows("chosen", &rig, &["Together with", "Use it"]);
    assert!(says(
        &rig,
        "Some games forbid this. It is also called Snap Tap or SOCD. Check the rules of your game"
    ));
    rig.click("Use it");
    rig.click("Choose a key\u{2026}");
    shows("picking", &rig, &["Click the second key.", "Cancel"]);
    // Itself and Fn cannot be the second key.
    rig.click("A");
    rig.click("Fn");
    shows("still", &rig, &["Click the second key."]);
    rig.click("D");
    shows("ready", &rig, &["D", "Another key\u{2026}"]);
    assert_eq!(fake.key_sets(), [], "nothing is sent before");
    rig.click("Use it");
    assert_eq!(fake.key_sets(), [KeyRequest::Job(A, JobChange::Use(PAIR))]);
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm \u{201c}Last key wins\u{201d} for A and D\u{2026}";
    shows("waits", &rig, &[waits]);
}

#[test]
fn another_key_begins_again() {
    let (mut rig, fake) = open(&with_jobs(&[]));
    rig.click("W");
    rig.click("Stays on");
    shows("stays", &rig, &["One press turns it on, the next one off"]);
    rig.click("S");
    shows("again", &rig, &["S does one thing, however it is pressed."]);
    rig.click("Stays on");
    rig.click("Use it");
    let stays = JobChange::Use(KeyJob::Stays { repeats: false });
    assert_eq!(fake.key_sets(), [KeyRequest::Job(S, stays)]);
}

#[test]
fn a_tap_types_what_the_chosen_key_types() {
    let (mut rig, fake) = open(&with_jobs(&[]));
    rig.click("Caps Lock");
    rig.click("Tap and hold");
    shows(
        "open",
        &rig,
        &["When it is only tapped", "Counts as held after", "200 ms"],
    );
    assert!(!says(&rig, "Some games forbid this."));
    rig.click("Choose a key\u{2026}");
    // It mutes, so it types nothing.
    rig.click("Right Ctrl");
    shows("still", &rig, &["Click the second key."]);
    rig.click("Escape");
    let slider = rig.sliders()[0].0;
    rig.click_at(slider.right_center() - egui::vec2(9.0, 0.0));
    shows("long", &rig, &["1000 ms"]);
    rig.click("Use it");
    let tap = KeyStroke::new(0, 0x29).unwrap();
    let job = KeyJob::TapHold { tap, within: 1000 };
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Job(CAPS, JobChange::Use(job))]
    );
}

// What a key does is a name ("Caps Lock") or a phrase ("makes other keys do something else"): only a name goes after "it is".
#[test]
fn what_a_held_key_does_is_told_in_a_whole_sentence() {
    let with = |action| {
        let mut s = with_jobs(&[]);
        let keys = s.keys.as_mut().unwrap();
        let mut map = keys.map.value().unwrap().clone();
        let caps = map.keys.iter_mut().find(|k| k.position == CAPS).unwrap();
        caps.action = action;
        keys.map = read(map);
        let (mut rig, _) = open(&s);
        rig.click("Caps Lock");
        rig.click("Tap and hold");
        rig
    };
    let name = "Held, it is Mute as before. Tapped, it is this key.";
    assert!(says(&with(KeyAction::Media(MediaKey::Mute)), name));
    let phrase = "Held, it does what it did before. Tapped, it is this key.";
    for action in [KeyAction::Other(OtherAction::Layer), KeyAction::Off] {
        assert!(says(&with(action), phrase), "{action:?}");
    }
}

#[test]
fn a_second_key_that_has_a_job_is_named() {
    let (mut rig, fake) = open(&with_jobs(&[(D, KeyJob::Stays { repeats: false })]));
    rig.click("A");
    rig.click("Last key wins");
    rig.click("Choose a key\u{2026}");
    rig.click("D, stays on");
    shows("taken", &rig, &["D has another job. Take that off first."]);
    rig.click("Use it");
    assert_eq!(fake.key_sets(), []);
}

#[test]
fn a_job_in_use_is_shown_and_taken_off() {
    let (mut rig, fake) = open(&in_use());
    let texts = [
        "2 keys have a second job",
        "Together with",
        "D",
        "Take it off",
    ];
    shows("in use", &rig, &texts);
    assert!(says(&rig, "Some games forbid this."));
    hides("in use", &rig, &["Use it", "Another key\u{2026}"]);
    // Another job is chosen only once it has none.
    rig.click("Stays on");
    rig.click("Take it off");
    assert_eq!(fake.key_sets(), [KeyRequest::Job(A, JobChange::Off)]);

    // One this app does not know well enough stays as it is.
    let (mut rig, _) = open(&with_jobs(&[(W, KeyJob::Other)]));
    rig.click("W, another second job");
    assert!(says(&rig, "leaves alone"));
    hides("other", &rig, &["Take it off", "Stays on"]);
}

#[test]
fn a_pair_that_was_not_confirmed_says_what_each_has() {
    let (mut rig, fake) = open(&not_confirmed(with_jobs(&[]), vec![A, D]));
    let said = "MonsGeek FUN60 Ultra did not confirm \u{201c}Last key wins\u{201d} for A and D.";
    shows("none", &rig, &[&format!("{said} It has no second job.")]);
    rig.click("Try again");
    assert_eq!(fake.key_sets(), [KeyRequest::Job(A, JobChange::Use(PAIR))]);

    let half = not_confirmed(with_jobs(&[(A, PAIR)]), vec![D]);
    let (rig, _) = open(&half);
    let text = format!("{said} A took it and D did not. Take it off A, then try again.");
    shows("half", &rig, &[&text, "Take it off"]);
    hides("half", &rig, &["Try again"]);
    let mut rig = home(&Fake::with(vec![half]), ThemeMode::Dark);
    rig.open_notices();
    shows("notices", &rig, &["A: still with a second job"]);
}

#[test]
fn unplugged_it_shows_what_was_and_offers_nothing() {
    let mut s = in_use();
    s.state = InputState::Unplugged;
    let (mut rig, fake) = open(&s);
    assert!(says(&rig, "Values from"));
    rig.click("Take it off");
    assert_eq!(fake.key_sets(), []);
}

// design/mock/review/in-more*.png.
#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let choose = ["A", "Last key wins", "Choose a key\u{2026}"];
    let ready = [&choose[..], &["D"]].concat();
    let hold = [
        "Caps Lock",
        "Tap and hold",
        "Choose a key\u{2026}",
        "Escape",
    ];
    let half = not_confirmed(with_jobs(&[(A, PAIR)]), vec![D]);
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, clicks) in [
            ("none", with_jobs(&[]), &["A"][..]),
            ("pick", with_jobs(&[]), &choose),
            ("ready", with_jobs(&[]), &ready),
            ("set", in_use(), &[]),
            ("half", half.clone(), &[]),
            ("hold", with_jobs(&[]), &hold),
            ("stays", with_jobs(&[]), &["W", "Stays on"]),
        ] {
            let (mut rig, _) = open_in(&s, mode);
            for click in clicks {
                rig.click(click);
            }
            rig.resize(1140.0, 900.0, 1.0);
            rig.snapshot(&format!("input_jobs_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

/// A and D of the keyboard with pairs by letter, in its first layer.
const LETTER_A: KeyPosition = KeyPosition(0);
const LETTER_D: KeyPosition = KeyPosition(3);

// `in-snap-click`: ordinary switches, so no way needs a depth, and there is nothing but the pair.
#[test]
fn a_pair_by_letter_says_whose_keys_belong_to_it() {
    let (mut rig, fake) = open(&by_letter(&[], 20));
    shows("start", &rig, &["Nothing more", "One of two"]);
    hides("start", &rig, &["Tap and hold", "Stays on"]);
    rig.click("One of two");
    let any = "Every key that types one of the two letters belongs to the pair, on every layer.";
    shows("chosen", &rig, &["It counts by letter", any]);
    let ways = [
        "Last pressed",
        "Always A",
        "Always the other key",
        "Neither",
    ];
    shows("ways", &rig, &ways);
    hides("ways", &rig, &["The deeper one"]);
    rig.click("Choose a key\u{2026}");
    rig.click("D");
    let both = "Every key that types A or D belongs to the pair, on every layer.";
    shows("both", &rig, &[both, "Always D"]);
    assert!(says(&rig, "look here again after it was unplugged once."));
    assert!(says(&rig, "nobody has tried this on this model yet"));
    rig.click("Neither");
    rig.click("Use it");
    let (with, counts) = (LETTER_D, Counts::Neither);
    let job = JobChange::Use(KeyJob::OneOf { with, counts });
    assert_eq!(fake.key_sets(), [KeyRequest::Job(LETTER_A, job)]);
}

// `in-snap-click-set`.
#[test]
fn a_pair_by_letter_is_shown_and_taken_off() {
    let jobs = [
        (LETTER_A, KeyJob::LastWins { with: LETTER_D }),
        (LETTER_D, KeyJob::LastWins { with: LETTER_A }),
        // The same letter on another layer: it is no other key here.
        (KeyPosition(52), KeyJob::LastWins { with: LETTER_D }),
    ];
    let (mut rig, fake) = open(&by_letter(&jobs, 19));
    shows("set", &rig, &["2 keys have a second job", "Take it off"]);
    rig.click("Take it off");
    let off = KeyRequest::Job(LETTER_A, JobChange::Off);
    assert_eq!(fake.key_sets(), [off]);
}

// `in-snap-click-full`.
#[test]
fn a_keyboard_without_room_for_a_pair_says_so() {
    let (mut rig, fake) = open(&by_letter(&[], 0));
    rig.click("One of two");
    rig.click("Choose a key\u{2026}");
    rig.click("D");
    let full = "The keyboard has room for 20 pairs, and all are in use. Take one off first.";
    shows("full", &rig, &[full]);
    assert!(rig.disabled("Use it"));
    rig.click("Use it");
    assert_eq!(fake.key_sets(), []);
}

// A key that types nothing plain, and two that type the same.
#[test]
fn only_two_letters_can_be_a_pair() {
    let mut s = by_letter(&[], 20);
    if let dc_core::Reading::Value { value, .. } = &mut s.keys.as_mut().unwrap().map {
        value.keys[1].action = KeyAction::Off;
        value.keys[2].action = value.keys[0].action;
    }
    for (other, why) in [
        (
            "B",
            "only a key that types one plain key can belong to a pair",
        ),
        ("C", "A pair needs two different letters"),
    ] {
        let (mut rig, _) = open(&s);
        rig.click("One of two");
        rig.click("Choose a key\u{2026}");
        rig.click(other);
        assert!(says(&rig, why), "{other}");
        assert!(rig.disabled("Use it"));
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn pairs_by_letter_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, free) in [("letters", 20), ("letters_full", 0)] {
            let (mut rig, _) = open_in(&by_letter(&[], free), mode);
            for click in ["One of two", "Choose a key\u{2026}", "D"] {
                rig.click(click);
            }
            rig.resize(1140.0, 900.0, 1.0);
            rig.snapshot(&format!("input_jobs_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
