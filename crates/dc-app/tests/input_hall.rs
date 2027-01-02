//! The pages of the magnetic keys of a Keychron keyboard: the same as those of other makers (design/mock/magnetic.js), with its keys in the order
//! of a list, and with a job that stays on however long the key is held. What it says is made up. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::ApiError;
use dc_api::input_devices::{
    Counts, DepthChange, InputSnapshot, JobChange, KeyJob, KeyPosition, KeyRequest, KeySet,
    KeyWrite, PressDepth,
};
use dc_app::route::{InputSub, Route};
use dc_core::{Freshness, Reading, Timestamp};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

/// W, A, S and D.
const WASD: [KeyPosition; 4] = [
    KeyPosition(1),
    KeyPosition(10),
    KeyPosition(11),
    KeyPosition(12),
];

fn open(sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    open_with(&q2he(), sub, theme)
}

fn open_with(s: &InputSnapshot, sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, sub));
    rig.advance_ms(100);
    (rig, fake)
}

fn says(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

#[test]
fn the_page_of_depths_has_every_key_once_and_knows_wasd() {
    let (mut rig, fake) = open(InputSub::Depth, ThemeMode::Dark);
    let texts = painted(&rig);
    assert_eq!(texts.iter().filter(|t| *t == "W").count(), 1);
    assert!(says(&rig, "The keys are in the order of a list"));
    assert!(says(&rig, "nobody has tried"));
    rig.click("All keys");
    shows("all", &rig, &["All 26 keys"]);
    rig.click("W A S D");
    shows("four", &rig, &["W, A, S and D"]);
    assert!(says(&rig, "3.8 mm"));
    rig.click("Rapid trigger");
    let keys = KeySet::of(WASD).unwrap();
    let asked = KeyRequest::Depths(keys, DepthChange::Rapid(true));
    assert_eq!(fake.key_sets(), [asked]);
}

#[test]
fn a_key_that_stays_does_so_however_long_it_is_held() {
    let (mut rig, fake) = open(InputSub::Jobs, ThemeMode::Dark);
    rig.click("W");
    shows("kinds", &rig, &["Nothing more", "One of two", "Stays on"]);
    hides("kinds", &rig, &["Tap and hold", "Last key wins"]);
    rig.click("Stays on");
    assert!(says(&rig, "However long you hold it"));
    assert!(!says(&rig, "Held a little longer"));
    // Its depth can still be changed.
    assert!(!says(&rig, "until you take the job off"));
    rig.click("Use it");
    let change = JobChange::Use(KeyJob::Stays { repeats: false });
    assert_eq!(fake.key_sets(), [KeyRequest::Job(WASD[0], change)]);
}

#[test]
fn a_keyboard_that_forgets_says_so_and_does_not_offer_what_it_cannot_confirm() {
    let s = huntsman();
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "until it is unplugged"));
    assert!(!says(&rig, "also on another computer"));
    // No key has rapid trigger, and whether it can work then is not known.
    assert!(says(&rig, "which the maker's app can do"));
    rig.click("Rapid trigger");
    assert_eq!(fake.key_sets(), []);
    // What the keys do is only shown.
    rig.go(Route::Input(s.peripheral.id, InputSub::Keys));
    rig.advance_ms(100);
    assert!(says(&rig, "only how the keys react is changed from here"));
    hides("keys", &rig, &["Put every original back\u{2026}"]);

    // With one that has it the others can get it, and the last one keeps it.
    let mut s = huntsman();
    s.keys.as_mut().unwrap().depths[0].rapid = true;
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "One key must keep rapid trigger"));
    rig.click("Rapid trigger");
    assert_eq!(fake.key_sets(), []);
    rig.click("W A S D");
    rig.click("Rapid trigger");
    let asked = KeyRequest::Depths(KeySet::of(WASD).unwrap(), DepthChange::Rapid(true));
    assert_eq!(fake.key_sets(), [asked]);
}

#[test]
fn rapid_trigger_is_not_shown_where_the_keyboard_has_none() {
    let s = huntsman_v2();
    for keys in [&[][..], &["W A S D"], &["All keys"]] {
        let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
        for key in keys {
            rig.click(key);
        }
        assert!(says(&rig, "until it is unplugged"));
        hides("none", &rig, &["Rapid trigger"]);
        assert!(!says(&rig, "apid trigger"), "{:?}", painted(&rig));
        assert_eq!(fake.key_sets(), []);
    }
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "1.62 mm"));
}

/// The Huntsman after a change of A and D, which its profile does not have.
fn to_keep() -> InputSnapshot {
    let mut s = huntsman();
    let keys = s.keys.as_mut().unwrap();
    keys.has_backup = true;
    let two = [WASD[1], WASD[3]];
    for depth in keys.depths.iter_mut().filter(|d| two.contains(&d.position)) {
        depth.press = PressDepth(80);
    }
    keys.changed_depths = two.map(|k| (k, Some(PressDepth(200)))).to_vec();
    keys.to_keep = Some(vec![WASD[1], WASD[3]]);
    s
}

#[test]
fn how_the_keys_react_is_kept_only_when_it_is_asked_for() {
    let (mut rig, fake) = open_with(&to_keep(), InputSub::Depth, ThemeMode::Dark);
    assert!(says(
        &rig,
        "2 keys react differently from what the keyboard has stored"
    ));
    assert!(says(
        &rig,
        "This writes the keyboard's own memory, and as far as we know nobody has tried it on this model."
    ));
    assert_eq!(fake.key_sets(), []);
    rig.click("Keep it");
    assert_eq!(fake.key_sets(), [KeyRequest::Keep]);
    // Nothing to keep; then all is kept, and the originals can go back though every key has its own.
    let mut s = to_keep();
    s.keys.as_mut().unwrap().to_keep = Some(Vec::new());
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "There is nothing to keep") && rig.disabled("Keep it"));
    let keys = s.keys.as_mut().unwrap();
    (keys.kept_here, keys.changed_depths) = (true, Vec::new());
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "The keyboard has kept it") && says(&rig, "also on another computer"));
    hides("kept", &rig, &["Keep it"]);
    assert!(!rig.disabled("Put every original back\u{2026}"));
    // No other keyboard has the row.
    for s in [wooting(), huntsman_v2(), q2he()] {
        let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
        hides("other", &rig, &["Keep it", "Keep it in the keyboard"]);
    }
}

#[test]
fn a_part_that_was_not_kept_is_named() {
    let mut s = to_keep();
    let keys = s.keys.as_mut().unwrap();
    keys.to_keep = Some(vec![WASD[3]]);
    keys.kept_here = true;
    let not = |differing| {
        Some(KeyWrite::NotConfirmed {
            requested: KeyRequest::Keep,
            differing,
        })
    };
    keys.change = not(vec![WASD[3]]);
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(
        says(&rig, "Not stored: D. The other keys are stored"),
        "{:#?}",
        painted(&rig)
    );
    s.keys.as_mut().unwrap().change = not(Vec::new());
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "How much of it is stored is not known"));
}

#[test]
fn a_keyboard_with_one_distance_for_both_ways_has_one_slider() {
    let mut s = apex_pro();
    for depth in &mut s.keys.as_mut().unwrap().depths {
        depth.rapid = true;
    }
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, "until it is unplugged"));
    let one = ["Reacts again after"];
    let two = ["Presses again after", "Lets go after"];
    shows("one key", &rig, &one);
    hides("one key", &rig, &two);
    rig.click("W A S D");
    shows("four keys", &rig, &one);
    hides("four keys", &rig, &two);
    let sliders = 2;
    let held = rig.drag_nth_slider_to_max(sliders - 1);
    rig.release_at(held);
    let most = dc_api::input_devices::RapidDistances::both(PressDepth(200));
    let asked = KeyRequest::Depths(KeySet::of(WASD).unwrap(), DepthChange::Distances(most));
    assert_eq!(fake.key_sets(), [asked]);
}

#[test]
fn one_changed_key_is_told_as_one() {
    let mut s = huntsman();
    let keys = s.keys.as_mut().unwrap();
    keys.has_backup = true;
    keys.changed_rapid = vec![(WASD[0], false)];
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(
        &rig,
        "1 key changed: what it does, or how deep it goes"
    ));
}

// Seen in the built app, closed after the last write and before the last reading: the page asked to put the originals back, and nothing could
// be clicked, because every key had its own again already.
#[test]
fn after_a_cut_off_the_originals_can_be_put_back_also_when_nothing_differs() {
    let mut s = huntsman();
    s.keys.as_mut().unwrap().has_backup = true;
    let (mut rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    let back = ["Put the originals back", "Put every original back\u{2026}"];
    rig.click("All keys");
    assert!(back.iter().all(|b| rig.disabled(b)));
    s.keys.as_mut().unwrap().cut_off = true;
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(!rig.disabled("Put the original back"), "one key");
    rig.click("All keys");
    assert!(back.iter().all(|b| !rig.disabled(b)));
    assert!(says(&rig, "The last change was cut off"));
    rig.click(back[0]);
    let sent = fake.key_sets();
    assert!(
        matches!(&sent[..], [KeyRequest::Depths(_, DepthChange::Original)]),
        "{sent:?}"
    );
}

// Seen in the built app: of all keys one had it, the page said "Off", and there was no way to give it to the others.
#[test]
fn of_all_keys_the_one_with_rapid_trigger_is_named_and_the_others_can_get_it() {
    let mut s = huntsman();
    s.keys.as_mut().unwrap().depths[0].rapid = true;
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    rig.click("All keys");
    let n = s.keys.as_ref().unwrap().depths.len() - 1;
    assert!(
        says(&rig, &format!("off for the other {n}")),
        "{:?}",
        painted(&rig)
    );
    assert!(says(&rig, "One key must keep rapid trigger"));
    hides("all", &rig, &["Turn off for all", "Off"]);
    rig.click("Turn on for all");
    let sent = fake.key_sets();
    assert!(
        matches!(&sent[..], [KeyRequest::Depths(_, DepthChange::Rapid(true))]),
        "{sent:?}"
    );
}

/// The one whose live depths another program reads: a change of A was sent, and not read back.
fn read_by_another() -> InputSnapshot {
    let mut s = wooting();
    let keys = s.keys.as_mut().unwrap();
    keys.read_by_another = Some(
        "another program, such as Wootility, is reading this keyboard now. Close it, then try again",
    );
    keys.change = Some(KeyWrite::NotConfirmed {
        requested: KeyRequest::Depth(WASD[1], DepthChange::To(PressDepth(100))),
        differing: Vec::new(),
    });
    if let Reading::Value { freshness, .. } = &mut keys.map {
        *freshness = Freshness::Stale {
            since: Timestamp::from_millis(0),
        };
    }
    s
}

const ANOTHER: &str =
    "Another program, such as Wootility, is reading this keyboard now. Close it, then try again.";

#[test]
fn while_another_program_reads_the_keyboard_the_page_says_so() {
    let (rig, _) = open_with(&read_by_another(), InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, ANOTHER));
    assert!(says(&rig, "did not confirm"));
    // Also when nothing was changed.
    let mut s = read_by_another();
    s.keys.as_mut().unwrap().change = None;
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(says(&rig, ANOTHER) && !says(&rig, "did not confirm"));
    let (rig, _) = open_with(&wooting(), InputSub::Depth, ThemeMode::Dark);
    assert!(!says(&rig, "Another program"));
    assert!(says(&rig, "also on another computer"));
}

// Found by walking through the built app (2026-12-27): "Layer 1, row 2, column 3: D" stood where "D" is meant. A key has one switch for all layers.
#[test]
fn how_a_switch_reacts_is_said_without_a_layer() {
    let pair = |with| JobChange::Use(KeyJob::LastWins { with });
    for (requested, said) in [
        (KeyRequest::Job(WASD[1], pair(WASD[3])), "for A and D"),
        (
            KeyRequest::Depth(WASD[1], DepthChange::To(PressDepth(100))),
            "did not confirm A at 1.0 mm",
        ),
    ] {
        let mut s = q2he();
        let keys = s.keys.as_mut().unwrap();
        for (key, with) in [(1, 3), (3, 1)] {
            let mut depths = keys.depths.iter_mut();
            let depth = depths.find(|d| d.position == WASD[key]).unwrap();
            depth.job = Some(KeyJob::LastWins { with: WASD[with] });
        }
        keys.change = Some(KeyWrite::NotConfirmed {
            requested,
            differing: Vec::new(),
        });
        for page in [InputSub::Jobs, InputSub::Depth] {
            let (mut rig, _) = open_with(&s, page, ThemeMode::Dark);
            if page == InputSub::Jobs {
                rig.click("A");
            }
            assert!(!says(&rig, "Layer 1"), "{:?}", painted(&rig));
            assert!(says(&rig, said), "{said}");
        }
    }
}

// Found by walking through the built app (2026-12-27): the keys were read again, and the line still said "now".
#[test]
fn once_the_other_program_is_closed_the_page_does_not_say_it_any_more() {
    let s = wooting();
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    let reason = "another program, such as Wootility, is reading this keyboard now. Close it, then try again";
    fake.0.lock().unwrap().set_ends = Some(Err(ApiError::Refused { reason }));
    rig.click("Rapid trigger");
    assert_eq!(fake.key_sets().len(), 1);
    let mut busy = s.clone();
    let keys = busy.keys.as_mut().unwrap();
    keys.read_by_another = Some(reason);
    let is = |s: &InputSnapshot| fake.0.lock().unwrap().list = vec![s.clone()];
    is(&busy);
    rig.advance_ms(300);
    assert!(says(&rig, ANOTHER));
    is(&s);
    rig.advance_ms(300);
    assert!(!says(&rig, "Another program"));
}

/// With this pair of A and D in use, told from A.
fn paired(mut s: InputSnapshot, counts: Counts) -> InputSnapshot {
    let keys = s.keys.as_mut().unwrap();
    let [_, a, _, d] = WASD;
    for (key, with, counts) in [(a, d, counts), (d, a, counts.turned())] {
        let depth = keys.depths.iter_mut().find(|k| k.position == key).unwrap();
        depth.job = Some(KeyJob::OneOf { with, counts });
        keys.changed_jobs.push((key, KeyJob::None));
    }
    s
}

fn asks_for(counts: Option<Counts>) -> KeyRequest {
    let [_, a, _, with] = WASD;
    let job = match counts {
        Some(counts) => KeyJob::OneOf { with, counts },
        None => KeyJob::LastWins { with },
    };
    KeyRequest::Job(a, JobChange::Use(job))
}

const TWO: [&str; 4] = ["A", "One of two", "Choose a key\u{2026}", "D"];

#[test]
fn which_of_two_keys_counts_is_chosen_and_sent_once() {
    for (chip, counts, does) in [
        (
            "Last pressed",
            None,
            "While both are held, only the one pressed last counts. When it is let go, the other one counts again if it is still held.",
        ),
        (
            "Always A",
            Some(Counts::This),
            "While both are held, only A counts. When it is let go, D counts if it is still held.",
        ),
        (
            "Always D",
            Some(Counts::Other),
            "While both are held, only D counts. When it is let go, A counts if it is still held.",
        ),
        (
            "The deeper one",
            Some(Counts::Deeper),
            "While both are held, only the one that is further down counts.",
        ),
        (
            "Neither",
            Some(Counts::Neither),
            "While both are held, none of them counts. When one is let go, the other one counts.",
        ),
    ] {
        let (mut rig, fake) = open(InputSub::Jobs, ThemeMode::Dark);
        rig.click("A");
        rig.click("One of two");
        shows(
            "before",
            &rig,
            &["Which one counts", "Always the other key"],
        );
        rig.click("Choose a key\u{2026}");
        rig.click("D");
        rig.click(chip);
        assert!(painted(&rig).iter().any(|t| t == does), "{chip}");
        assert!(says(&rig, "While both are held, not both of them count."));
        assert!(says(&rig, "Some games forbid this."));
        assert!(says(&rig, "nobody has tried"));
        assert_eq!(fake.key_sets(), [], "nothing is sent before");
        rig.click("Use it");
        assert_eq!(fake.key_sets(), [asks_for(counts)]);
        assert!(says(
            &rig,
            "to confirm \u{201c}One of two\u{201d} for A and D"
        ));
    }
}

#[test]
fn another_way_for_the_same_two_keys_needs_no_taking_off() {
    let (mut rig, fake) = open_with(
        &paired(q2he(), Counts::This),
        InputSub::Jobs,
        ThemeMode::Dark,
    );
    shows("in use", &rig, &["Always A", "Take it off", "one"]);
    hides("in use", &rig, &["Use it", "Another key\u{2026}"]);
    // Not another job.
    rig.click("Stays on");
    shows("still", &rig, &["Which one counts"]);
    rig.click("Neither");
    shows("changed", &rig, &["Use it"]);
    hides("changed", &rig, &["Take it off"]);
    rig.click("Always A");
    shows("as before", &rig, &["Take it off"]);
    rig.click("Neither");
    rig.click("Use it");
    assert_eq!(fake.key_sets(), [asks_for(Some(Counts::Neither))]);
}

// Its sources tell which key counts while both are held, and no more.
#[test]
fn what_the_source_does_not_tell_is_not_said() {
    let (mut rig, _) = open_with(&wooting(), InputSub::Jobs, ThemeMode::Dark);
    for what in TWO {
        rig.click(what);
    }
    let ways = [
        "Last pressed",
        "Always A",
        "Always D",
        "The deeper one",
        "Neither",
    ];
    for way in ways {
        rig.click(way);
        assert!(!says(&rig, "let go"), "{way}");
        let deeper = way == "The deeper one";
        let bottom = "What happens when both are all the way down is not known.";
        assert_eq!(says(&rig, bottom), deeper, "{way}");
    }
    rig.click("Nothing more");
    rig.click("Stays on");
    assert!(says(&rig, "Held a little longer, it works as usual"));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, sub, clicks) in vec![
            ("depth", q2he(), InputSub::Depth, &["W A S D"][..]),
            ("stays", q2he(), InputSub::Jobs, &["W", "Stays on"]),
            ("two", q2he(), InputSub::Jobs, &["A", "One of two"]),
            (
                "two_ready",
                q2he(),
                InputSub::Jobs,
                &[TWO[0], TWO[1], TWO[2], TWO[3], "The deeper one"],
            ),
            ("two_set", paired(q2he(), Counts::This), InputSub::Jobs, &[]),
            (
                "two_unsure",
                wooting(),
                InputSub::Jobs,
                &[TWO[0], TWO[1], TWO[2], TWO[3], "The deeper one"],
            ),
            ("forgets", huntsman(), InputSub::Depth, &["W A S D"]),
            ("keep", to_keep(), InputSub::Depth, &["W A S D"]),
            ("only_depth", huntsman_v2(), InputSub::Depth, &["W A S D"]),
            ("stored", wooting(), InputSub::Depth, &["W A S D"]),
            ("another", read_by_another(), InputSub::Depth, &[]),
        ] {
            let (mut rig, _) = open_with(&s, sub, mode);
            for click in clicks {
                rig.click(click);
            }
            rig.resize(1140.0, 900.0, 1.0);
            rig.snapshot(&format!("input_hall_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// derived-upstream: Keychron/MKF 09cef81f, apps/keychron/analog_matrix/analog_matrix.c
// (update_key_config resolves each field independently), q1_he_8k ANSI v2 config.
// Reduced fictional layout and values from design/mock/inputs.js, in-depth-profile.
const Q1_W: KeyPosition = KeyPosition(34);

#[expect(
    clippy::arithmetic_side_effects,
    reason = "synthetic six-row matrix and ASCII letters A to Z"
)]
fn q1_profile() -> InputSnapshot {
    use dc_api::input_devices::{DepthLimits, KeyDepth, ProfileKey};
    let mut s = keyboard();
    s.peripheral.name = Some("Keychron Q1 HE 8K".to_owned());
    s.ids = (0x3434, 0x1016);
    let positions = (33..=42).chain(49..=57).chain(66..=72).chain([17, 18]);
    let letters = "QWERTYUIOPASDFGHJKLZXCVBNM12".chars();
    let mut all = vec![(
        offer(14, "Layer 1, row 1, column 15: Knob", None),
        stroke(0, 4),
    )];
    for (place, letter) in positions.zip(letters) {
        let name = format!(
            "Layer 1, row {}, column {}: {letter}",
            place / 16 + 1,
            place % 16 + 1
        );
        let usage = match letter {
            '1' => 30,
            '2' => 31,
            _ => u8::try_from(letter).unwrap() - b'A' + 4,
        };
        all.push((offer(place, &name, None), stroke(0, usage)));
    }
    let mut keys = keys(all, &[]);
    let limits = DepthLimits {
        min: PressDepth(10),
        max: PressDepth(340),
    };
    keys.profile_depth = Some((PressDepth(200), limits));
    keys.original_profile_depth = Some(PressDepth(200));
    keys.limits = Some(limits);
    keys.has_backup = true;
    keys.depths_not_tried = true;
    keys.rapid_not_tried = true;
    keys.changed_depths = vec![(Q1_W, Some(PressDepth(200)))];
    for key in keys.offers.iter().skip(1) {
        let position = key.position;
        let changed = position == Q1_W;
        let rapid = [34, 49, 50, 51].contains(&position.0);
        keys.profile_keys.push(ProfileKey {
            position,
            inherited: [!changed, !rapid, true, true],
            original_inherited: Some([true, !rapid, true, true]),
            changed,
        });
        keys.depths.push(KeyDepth {
            position,
            press: PressDepth(if changed { 123 } else { 200 }),
            rapid,
            moves: Some(moves(50)),
            job: None,
            ends: None,
        });
    }
    s.keys = Some(keys);
    s
}

#[test]
fn q1_profile_override() {
    let (mut rig, fake) = open_with(&q1_profile(), InputSub::Depth, ThemeMode::Light);
    rig.click("W, 1.23 millimetres, changed");
    shows(
        "profile",
        &rig,
        &[
            "Profile default actuation",
            "1.23 mm",
            "Rapid trigger",
            "All the way, 3.4 mm",
        ],
    );
    assert!(says(&rig, "Restoring it brings back the profile default"));
    assert!(says(&rig, "nobody has tried"));
    assert!(!says(&rig, "Knob") && !says(&rig, "also on another computer"));
    let sliders = rig.sliders();
    assert_eq!(
        sliders.iter().map(|s| s.2).collect::<Vec<_>>(),
        [200.0, 123.0, 50.0, 50.0]
    );
    #[cfg(feature = "snapshots")]
    {
        rig.snapshot("input_q1_profile_override");
        let mut results = rig.take_snapshot_results();
        let (mut dark, _) = open_with(&q1_profile(), InputSub::Depth, ThemeMode::Dark);
        dark.click("W A S D");
        dark.snapshot("input_q1_profile_several_dark");
        results.extend(dark.take_snapshot_results());
    }
    rig.click("Put the original back");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depth(Q1_W, DepthChange::Original)]
    );
}

#[test]
fn q1_profile_default_waits_for_apply() {
    let s = q1_profile();
    let default = s.keys.as_ref().unwrap().profile_depth_keys().unwrap();
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Light);
    let held = rig.drag_nth_slider_to_max(0);
    rig.release_at(held);
    assert_eq!(fake.key_sets(), []);
    rig.click("Apply");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depths(
            default,
            DepthChange::To(PressDepth(340))
        )]
    );
}

#[test]
fn q1_profile_all_analog_keys_excludes_the_knob_and_does_not_target_the_default() {
    let s = q1_profile();
    let keys = s.keys.as_ref().unwrap();
    let all = KeySet::of(keys.depths.iter().map(|key| key.position)).unwrap();
    assert!(!all.contains(KeyPosition(14)));
    assert_ne!(Some(all), keys.profile_depth_keys());
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    rig.click("All keys");
    shows("all", &rig, &["All 28 keys"]);
    let held = rig.drag_nth_slider_to_max(1);
    assert_eq!(fake.key_sets(), []);
    rig.release_at(held);
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depths(all, DepthChange::To(PressDepth(340)))]
    );
    assert!(says(&rig, "3.4 mm for 28 keys"));
    assert!(says(&rig, "1.23 to 2.0 mm"));
}

#[test]
fn q1_profile_individual_and_several_rapid_changes() {
    let (mut rig, fake) = open_with(&q1_profile(), InputSub::Depth, ThemeMode::Dark);
    rig.click("E, 2.0 millimetres");
    assert!(says(&rig, "Uses the profile default."));
    rig.click("Rapid trigger");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depth(KeyPosition(35), DepthChange::Rapid(true))]
    );

    let (mut rig, fake) = open_with(&q1_profile(), InputSub::Depth, ThemeMode::Dark);
    rig.click("W A S D");
    let held = rig.drag_nth_slider_to_max(3);
    rig.release_at(held);
    let wasd = KeySet::of([34, 49, 50, 51].map(KeyPosition)).unwrap();
    let up = dc_api::input_devices::RapidDistances {
        press: None,
        release: Some(PressDepth(200)),
    };
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depths(wasd, DepthChange::Distances(up))]
    );
}

#[test]
fn q1_selects_a_hundredth_and_preserves_exact_inherited_distances() {
    let mut s = q1_profile();
    let keys = s.keys.as_mut().unwrap();
    let w = keys.depths.iter_mut().find(|d| d.position == Q1_W).unwrap();
    w.moves.as_mut().unwrap().press = dc_api::input_devices::RapidMove {
        count: 73,
        per_mm: 1000,
    };
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    rig.click("W, 1.23 millimetres, changed");
    assert!(says(&rig, "0.073 mm"));
    let sliders = rig.sliders();
    assert_eq!(sliders.len(), 4);
    let track = sliders[1].0;
    // Count from 0.10 mm to 1.24 mm over 330 steps. The thumb is 24 points wide.
    let x = 12.0 + (track.width() - 24.0) * (114.0 / 330.0);
    rig.click_at(track.left_center() + egui::vec2(x, 0.0));
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depth(Q1_W, DepthChange::To(PressDepth(124)))]
    );
}

#[test]
fn q1_original_default_and_original_keys_are_independent() {
    let mut s = q1_profile();
    let keys = s.keys.as_mut().unwrap();
    keys.original_profile_depth = Some(PressDepth(165));
    let default = keys.profile_depth_keys().unwrap();
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    rig.click_first("Put the original back");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depths(default, DepthChange::Original)]
    );

    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Light);
    rig.click("Put every original back…");
    assert!(says(&rig, "The profile default stays as it is."));
    rig.click("Put back");
    assert_eq!(fake.key_sets(), [KeyRequest::PutAllBack]);
}

#[test]
fn q1_an_override_equal_to_the_default_can_still_be_restored() {
    let mut s = q1_profile();
    let keys = s.keys.as_mut().unwrap();
    // The effective value never changed, but W no longer follows the profile.
    keys.changed_depths.clear();
    let w = keys.depths.iter_mut().find(|d| d.position == Q1_W).unwrap();
    w.press = PressDepth(200);
    let (mut rig, fake) = open_with(&s, InputSub::Depth, ThemeMode::Light);
    rig.click("W, 2.0 millimetres, changed");
    assert!(says(&rig, "Restoring it brings back the profile default"));
    rig.click("Put the original back");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depth(Q1_W, DepthChange::Original)]
    );
}

#[test]
fn q1_without_a_representable_default_keeps_exact_overrides() {
    let mut s = q1_profile();
    let keys = s.keys.as_mut().unwrap();
    keys.profile_depth = None;
    keys.original_profile_depth = None;
    keys.profile_keys.retain(|d| d.position == Q1_W);
    keys.depths.retain(|d| d.position == Q1_W);
    let (rig, _) = open_with(&s, InputSub::Depth, ThemeMode::Dark);
    assert!(!says(&rig, "Profile default actuation"));
    assert!(says(&rig, "The profile default can't be changed here."));
    assert_eq!(
        rig.sliders().iter().map(|s| s.2).collect::<Vec<_>>(),
        [123.0, 50.0, 50.0]
    );
}
