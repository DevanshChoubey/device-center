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
    ByDepth, Counts, DepthJobs, DepthLimits, DepthPoints, InputSnapshot, InputState, JobChange,
    KeyAction, KeyJob, KeyJobs, KeyPosition, KeyRequest, KeyStroke, KeyWrite, KeysFor, MediaKey,
    OtherAction, PressDepth, depth_key_of,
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
        own_tap_time: false,
        stays: true,
        lets_go: true,
        repeats: true,
        not_tried: true,
        one_of: None,
        by_letter: None,
        by_depth: None,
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

/// The same keyboard, on which a key can do several things by depth.
fn deep(jobs: &[(KeyPosition, KeyJob)]) -> InputSnapshot {
    let mut s = with_jobs(jobs);
    let limits = DepthLimits {
        min: PressDepth(10),
        max: PressDepth(400),
    };
    s.keys.as_mut().unwrap().jobs.by_depth = Some(DepthJobs {
        points: Some([limits, limits]),
        besides: 4,
        second_may_be: None,
        by_state: false,
        at_once: true,
        up_first_only_after_second: true,
    });
    s
}

fn by_depth((first, second): (u16, u16), words: &[&str]) -> KeyJob {
    let mut keys = words.iter().map(|word| depth_key_of(word).unwrap());
    let (first, second) = (PressDepth(first), PressDepth(second));
    KeyJob::ByDepth(ByDepth {
        points: Some(DepthPoints { first, second }),
        keys: [(); 4].map(|()| keys.next()),
    })
}

/// Walk, and run when it is all the way down.
const RUN: [&str; 2] = [
    "w=press,nothing,nothing,let-go",
    "shift=nothing,press,let-go,nothing",
];

fn choose(rig: &mut Rig, clicks: &[&str]) {
    for click in clicks {
        rig.click(click);
    }
}

/// From the key W to the first of two keys.
const WALK: [&str; 8] = [
    "W",
    "By depth",
    "Add a key\u{2026}",
    "W",
    "Press",
    "w, up, first: nothing",
    "Let go",
    "w, up, first: let go",
];

#[test]
fn a_key_that_does_several_things_by_depth_is_built_in_the_page_and_sent_once() {
    let (mut rig, fake) = open(&deep(&[]));
    choose(&mut rig, &["W", "By depth"]);
    let texts = ["First point", "0.8 mm", "Second point", "3.0 mm"];
    shows("start", &rig, &texts);
    shows("start", &rig, &["What is typed", "Add a key first."]);
    rig.click("Use it");
    rig.click("Add a key\u{2026}");
    shows("picking", &rig, &["Click the key to type.", "Cancel"]);
    // Fn, and one that mutes: neither is typed.
    choose(&mut rig, &["Fn", "Right Ctrl"]);
    shows("still", &rig, &["Click the key to type."]);
    rig.click("W");
    let does_nothing = "W does nothing yet. Choose a point.";
    shows("added", &rig, &[does_nothing, "Down, first", "Up, first"]);
    rig.click("Press");
    let stuck =
        "W can stay pressed when you press it only a little. Choose \"Let go\" for \"Up, first\".";
    shows("stuck", &rig, &[stuck]);
    rig.click("Use it");
    assert_eq!(fake.key_sets(), [], "nothing that stays pressed is sent");
    choose(&mut rig, &["w, up, first: nothing", "Let go"]);
    hides("free", &rig, &[stuck]);
    choose(&mut rig, &["Add a key\u{2026}", "Left Shift"]);
    choose(&mut rig, &["left shift, down, second: nothing", "Press"]);
    let whole = "Left Shift can stay pressed when you press W all the way. Choose \"Let go\" for \"Up, first\".";
    shows("whole", &rig, &[whole]);
    choose(&mut rig, &["left shift, up, second: nothing", "Let go"]);
    rig.click("Use it");
    let run = by_depth((80, 300), &RUN);
    let asked = KeyRequest::Job(W, JobChange::Use(run));
    assert_eq!(fake.key_sets(), [asked]);
    let waits =
        "Waiting for MonsGeek FUN60 Ultra to confirm \u{201c}By depth\u{201d} for W\u{2026}";
    shows("waits", &rig, &[waits]);
}

#[test]
fn the_points_stop_at_each_other_and_a_key_can_be_removed() {
    let (mut rig, fake) = open(&deep(&[]));
    choose(&mut rig, &WALK);
    let ends = |rig: &Rig| rig.sliders().iter().map(|s| s.0).collect::<Vec<_>>();
    let second = ends(&rig)[1];
    rig.click_at(second.left_center() + egui::vec2(9.0, 0.0));
    shows("second", &rig, &["0.8 mm", "1.0 mm"]);
    let first = ends(&rig)[0];
    rig.click_at(first.right_center() - egui::vec2(9.0, 0.0));
    shows("first", &rig, &["0.9 mm", "1.0 mm"]);
    rig.click("Use it");
    let job = by_depth((90, 100), &RUN[..1]);
    assert_eq!(fake.key_sets(), [KeyRequest::Job(W, JobChange::Use(job))]);

    let (mut rig, _) = open(&deep(&[]));
    choose(&mut rig, &WALK);
    for key in ["A", "S", "D"] {
        choose(&mut rig, &["Add a key\u{2026}", key]);
    }
    // There is room for four.
    rig.click("Add a key\u{2026}");
    hides("full", &rig, &["Click the key to type."]);
    choose(&mut rig, &["Remove W", "Remove S", "Remove A", "Remove D"]);
    shows("none", &rig, &["Add a key first."]);
}

// The firmware does it only then: action_okmc.c L149-L218 of Keychron.
#[test]
fn a_tap_at_the_last_point_says_when_it_comes() {
    let (mut rig, _) = open(&deep(&[]));
    choose(&mut rig, &WALK);
    let only = "comes only when the key was past the second point";
    assert!(!says(&rig, only));
    choose(&mut rig, &["w, up, first: let go", "Tap"]);
    assert!(says(&rig, only));
}

#[test]
fn a_key_that_does_several_things_is_shown_changed_and_taken_off() {
    let run = by_depth((80, 300), &RUN);
    let (mut rig, fake) = open(&deep(&[(W, run)]));
    let texts = ["1 key has a second job", "Left Shift", "Take it off"];
    shows("in use", &rig, &texts);
    hides("in use", &rig, &["Use it"]);
    // Another way comes at once: the keyboard gets the whole of it.
    choose(&mut rig, &["Remove Left Shift", "Use it"]);
    let walk = by_depth((80, 300), &RUN[..1]);
    assert_eq!(fake.key_sets(), [KeyRequest::Job(W, JobChange::Use(walk))]);
    let (mut rig, fake) = open(&deep(&[(W, run)]));
    rig.click("Take it off");
    assert_eq!(fake.key_sets(), [KeyRequest::Job(W, JobChange::Off)]);
    // Where no source says that a keyboard can do it, nothing offers it.
    let (mut rig, _) = open(&with_jobs(&[]));
    rig.click("W");
    hides("closed", &rig, &["By depth"]);
}

/// A keyboard that keeps only what is pressed after each moment, and leaves alone what the key itself types.
fn by_state(jobs: &[(KeyPosition, KeyJob)]) -> InputSnapshot {
    let mut s = deep(jobs);
    let limits = |min, max| DepthLimits {
        min: PressDepth(min),
        max: PressDepth(max),
    };
    s.keys.as_mut().unwrap().jobs.by_depth = Some(DepthJobs {
        points: Some([limits(50, 250), limits(60, 320)]),
        besides: 3,
        second_may_be: Some(PressDepth(320)),
        by_state: true,
        at_once: false,
        up_first_only_after_second: false,
    });
    s
}

#[test]
fn what_a_keyboard_cannot_keep_apart_is_asked_for_in_its_own_form() {
    let (mut rig, fake) = open(&by_state(&[]));
    choose(&mut rig, &WALK);
    // It begins where all sources have the second point.
    shows("points", &rig, &["0.8 mm", "3.2 mm"]);
    assert!(says(
        &rig,
        "On this keyboard it may stay at 3.2 mm whatever you choose"
    ));
    // Let go on the way up, this keyboard would press it again at the second point.
    choose(&mut rig, &["w, up, second: nothing", "Let go"]);
    let not = "This keyboard can't keep what you chose for W at \"Down, second\". Choose something else there.";
    shows("not kept", &rig, &[not]);
    rig.click("Use it");
    assert_eq!(fake.key_sets(), []);
    choose(&mut rig, &["w, down, second: nothing", "Press"]);
    hides("kept", &rig, &[not]);
    // A second point that would come out differently in two readings is said before.
    let second = rig.sliders()[1].0;
    rig.click_at(second.left_center() + egui::vec2(9.0, 0.0));
    let note = "The second point may be at 3.2 mm and not at 1.0 mm: the sources disagree about this keyboard.";
    shows("note", &rig, &[note]);
    rig.click("Use it");
    let job = by_depth((80, 100), &["w=press,press,let-go,let-go"]);
    assert_eq!(fake.key_sets(), [KeyRequest::Job(W, JobChange::Use(job))]);

    // The same in fewer things is what is asked for.
    let (mut rig, fake) = open(&by_state(&[]));
    choose(&mut rig, &WALK);
    choose(&mut rig, &["w, down, second: nothing", "Press"]);
    choose(&mut rig, &["w, up, second: nothing", "Press", "Use it"]);
    let walk = by_depth((80, 320), &RUN[..1]);
    assert_eq!(fake.key_sets(), [KeyRequest::Job(W, JobChange::Use(walk))]);

    // Its own key and three others.
    let (mut rig, fake) = open(&by_state(&[]));
    choose(&mut rig, &["W", "By depth"]);
    for key in ["A", "S", "D", "Q"] {
        choose(&mut rig, &["Add a key\u{2026}", key, "Tap"]);
    }
    assert!(says(&rig, "three others at most besides its own"));
    rig.click("Use it");
    assert_eq!(fake.key_sets(), []);
    choose(
        &mut rig,
        &["Remove Q", "Add a key\u{2026}", "W", "Tap", "Use it"],
    );
    assert_eq!(fake.key_sets().len(), 1);

    // In use, it is taken off before another one.
    let walk = by_depth((80, 300), &RUN[..1]);
    let (mut rig, fake) = open(&by_state(&[(W, walk)]));
    choose(&mut rig, &["Remove W", "Add a key\u{2026}"]);
    hides("fixed", &rig, &["Use it", "Click the key to type."]);
    rig.click("Take it off");
    assert_eq!(fake.key_sets(), [KeyRequest::Job(W, JobChange::Off)]);
}

fn own_points() -> InputSnapshot {
    let mut s = deep(&[]);
    let can = &mut s.keys.as_mut().unwrap().jobs.by_depth;
    can.as_mut().unwrap().points = None;
    s
}

#[test]
fn a_keyboard_with_its_own_points_has_no_sliders() {
    let (mut rig, fake) = open(&own_points());
    choose(&mut rig, &WALK);
    shows("own", &rig, &["Where the points are"]);
    hides("own", &rig, &["First point", "Second point"]);
    assert_eq!(rig.sliders().len(), 0);
    rig.click("Use it");
    let KeyJob::ByDepth(walk) = by_depth((80, 300), &RUN[..1]) else {
        panic!("by depth");
    };
    let walk = KeyJob::ByDepth(ByDepth {
        points: None,
        ..walk
    });
    assert_eq!(fake.key_sets(), [KeyRequest::Job(W, JobChange::Use(walk))]);
}

const RUN_FASTER: [&str; 7] = [
    "Add a key\u{2026}",
    "Left Shift",
    "left shift, down, second: nothing",
    "Press",
    "left shift, up, second: nothing",
    "Let go",
    "left shift, up, second: let go",
];

#[test]
fn wooting_uses_its_own_points_and_never_sends_a_key_that_could_stay_pressed() {
    let (mut rig, fake) = open(&wooting_plus());
    choose(&mut rig, &WALK[..5]);
    shows("own", &rig, &["Where the points are"]);
    assert!(says(&rig, "with Device Center yet"));
    assert_eq!(rig.sliders(), []);
    assert!(says(&rig, "W can stay pressed"));
    rig.click("Use it");
    assert_eq!(fake.key_sets(), []);
    choose(&mut rig, &WALK[5..]);
    choose(&mut rig, &RUN_FASTER);
    rig.click("Use it");
    let job = KeyJob::ByDepth(ByDepth {
        points: None,
        keys: [depth_key_of(RUN[0]), depth_key_of(RUN[1]), None, None],
    });
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Job(KeyPosition(44), JobChange::Use(job))]
    );
    assert!(says(&rig, "Waiting for Wooting 60HE+ to confirm"));
}

#[test]
fn wooting_without_by_depth_or_with_an_unknown_second_point_offers_no_such_edit() {
    let (mut rig, _) = open(&wooting());
    rig.click("W");
    shows("60HE v2", &rig, &["One of two", "Stays on"]);
    hides("60HE v2", &rig, &["By depth"]);

    // An unknown field closes the whole list, even for keys other than W.
    let mut s = wooting_plus();
    let keys = s.keys.as_mut().unwrap();
    keys.jobs = KeyJobs::default();
    for depth in &mut keys.depths {
        depth.job = Some(KeyJob::Other);
    }
    let (rig, fake) = open(&s);
    assert_eq!(rig.route(), Route::Device(s.peripheral.id));
    hides("locked", &rig, &["Second jobs", "By depth", "Use it"]);
    assert_eq!(fake.key_sets(), []);
}

#[test]
fn wooting_drops_an_unsent_job_when_the_profile_or_what_is_offered_changes() {
    let mut s = wooting_plus();
    let (mut rig, fake) = open(&s);
    choose(&mut rig, &WALK);
    shows("draft", &rig, &["By depth", "Use it"]);

    let keys = s.keys.as_mut().unwrap();
    let mut map = keys.map.value().unwrap().clone();
    map.profile = 2;
    keys.map = read(map);
    fake.0.lock().unwrap().list = vec![s.clone()];
    rig.advance_ms(300);
    shows("other profile", &rig, &["By depth"]);
    hides("other profile", &rig, &["Use it", "Where the points are"]);

    choose(&mut rig, &WALK);
    s.keys.as_mut().unwrap().jobs.by_depth = None;
    fake.0.lock().unwrap().list = vec![s];
    rig.advance_ms(300);
    shows("other firmware", &rig, &["One of two", "Stays on"]);
    let gone = ["By depth", "Use it", "Add a key\u{2026}"];
    hides("other firmware", &rig, &gone);
    assert_eq!(fake.key_sets(), []);
}

// design/mock/by-depth.js, in-more-deep-own.
#[cfg(feature = "snapshots")]
#[test]
fn wooting_by_depth_matches_its_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let (mut rig, _) = open_in(&wooting_plus(), mode);
        choose(&mut rig, &WALK);
        choose(&mut rig, &RUN_FASTER);
        rig.resize(1140.0, 1000.0, 1.0);
        rig.snapshot(&format!("input_jobs_wooting_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

// design/mock/review/in-more-deep*.png.
#[cfg(feature = "snapshots")]
#[test]
fn the_page_of_one_key_by_depth_matches_its_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let run = by_depth((80, 300), &RUN);
    let stuck = by_depth((80, 300), &["w=press,nothing,nothing,let-go"]);
    let requested = KeyRequest::Job(W, JobChange::Use(run));
    let failed = told(
        deep(&[]),
        KeyWrite::NotConfirmed {
            requested,
            differing: vec![W],
        },
    );
    let open_cell = ["left shift, down, second: press"];
    let sticks = ["w, up, first: let go", "Nothing"];
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, clicks, width) in [
            ("empty", deep(&[]), &["W", "By depth"][..], 1140.0),
            ("open", deep(&[(W, run)]), &open_cell, 1140.0),
            ("stuck", deep(&[(W, stuck)]), &sticks, 1140.0),
            ("failed", failed.clone(), &[], 1140.0),
            ("set", deep(&[(W, run)]), &[], 1140.0),
            ("unsure", by_state(&[(W, run)]), &[], 1140.0),
            ("own", own_points(), &WALK, 1140.0),
            ("narrow", deep(&[(W, run)]), &open_cell, 420.0),
        ] {
            let (mut rig, _) = open_in(&s, mode);
            choose(&mut rig, clicks);
            let height = if width < 500.0 { 1300.0 } else { 1000.0 };
            rig.resize(width, height, 1.0);
            rig.snapshot(&format!("input_jobs_deep_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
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

/// An MCHOSE magnetic keyboard, made up like the others, with a tap and hold on A.
#[cfg(feature = "snapshots")]
fn mchose() -> InputSnapshot {
    let tap_hold = KeyJob::TapHold {
        tap: KeyStroke::new(0, 0x29).unwrap(),
        within: 200,
    };
    let mut s = with_jobs(&[(A, tap_hold)]);
    s.peripheral.name = Some("MCHOSE Ace 68 Air III".to_owned());
    s
}

#[cfg(feature = "snapshots")]
#[test]
fn an_mchose_keyboard_and_a_mod_tap_of_a_wooting_look_as_the_other_second_jobs() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (mode, theme) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let (mut rig, _) = open_in(&mchose(), mode);
        rig.click("A");
        rig.resize(1140.0, 1000.0, 1.0);
        rig.snapshot(&format!("input_jobs_mchose_{theme}"));
        results.extend(rig.take_snapshot_results());

        let mut wooting = wooting_plus();
        let keys = wooting.keys.as_mut().unwrap();
        (keys.jobs.tap_hold, keys.jobs.own_tap_time) = (true, true);
        let (mut rig, _) = open_in(&wooting, mode);
        rig.click("W");
        rig.click("Tap and hold");
        rig.resize(1140.0, 1000.0, 1.0);
        rig.snapshot(&format!("input_jobs_wooting_mod_tap_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

#[test]
fn half_of_a_second_job_is_said_and_can_be_taken_off() {
    let mut s = with_jobs(&[(A, KeyJob::Other)]);
    s.keys.as_mut().unwrap().more.half = [Some(A), None];
    let (mut rig, fake) = open(&s);
    rig.click("A");
    assert!(says(&rig, "has only half of a second job"));
    rig.click("Take it off");
    assert_eq!(fake.key_sets(), [KeyRequest::Job(A, JobChange::Off)]);
}

#[test]
fn half_of_a_job_that_the_copy_has_too_goes_to_what_the_key_was_new_with() {
    let mut s = with_jobs(&[(A, KeyJob::Other)]);
    let keys = s.keys.as_mut().unwrap();
    keys.more.half = [Some(A), None];
    // As the copy has it, so it is no change of ours.
    keys.changed_jobs.clear();
    let (mut rig, _) = open(&s);
    rig.click("A");
    assert!(says(
        &rig,
        "Taking it off gives the key the job it had when new"
    ));
    assert!(!says(&rig, "what it had"));
}

#[test]
fn half_a_job_on_the_keys_for_a_mac_is_mended_on_the_keys_page() {
    let mut s = with_jobs(&[(A, KeyJob::Other)]);
    let keys = s.keys.as_mut().unwrap();
    (keys.more.half, keys.more.keys_for) = ([Some(A), None], KeysFor::Mac);
    keys.changed_jobs.clear();
    let (mut rig, _) = open(&s);
    rig.click("A");
    assert!(says(&rig, "Give it a key on the keys page."));
    hides("by hand", &rig, &["Take it off"]);
}
