//! Every expected text is the approved mock's (design/mock/index.html `pageSonyTouch`, `stSub`,
//! `ST_FN`, `ST_CYCLE`, `ST_LINE`, `ST_LIMITED`, `pageWalk`, approved 2026-12-06 as drawn in
//! 4376cc1) or NOTES.md's G124 text; the functions each model lists are derived-upstream
//! (BudsLink cfg/LinkBudsS.js, cfg/WF-1000XM5.js, cfg/WH-1000XM5.js, c7d169b).

use dc_api::{
    ApiError, DeviceSnapshot, NcCycle, Setting, SettingsSupport, TouchFunction, TouchFunctions,
};
use dc_core::{
    Brand, DeviceClass, DeviceId, Freshness, LinkState, ReadError, Reading, Timestamp, WriteState,
};

use super::*;
use crate::view::fixtures::{at, live_at, now};

const NAME: &str = "Walk Buds";

fn fns(left: TouchFunction, right: TouchFunction) -> TouchFunctions {
    TouchFunctions { left, right }
}

fn live<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

/// The mock's Walk Buds (`D.walk`): a `LinkBuds S` on protocol v2, connected, left Noise control,
/// right Playback, the cycle Noise cancelling, Ambient sound (`pageSonyTouch` defaults).
fn walk() -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        Some(NAME.to_owned()),
        Some("LinkBuds S"),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(Brand::Sony);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.touch_functions = live(fns(TouchFunction::NoiseControl, TouchFunction::Playback));
    s.nc_cycle = live(NcCycle::NcAmbient);
    s
}

fn page_of(s: &DeviceSnapshot) -> TouchPage {
    page(s, &Writes::new(), &now()).expect("the device has the page")
}

fn touch(p: &TouchPage) -> &TouchChips {
    match &p.touch {
        Some(Body::Chips(c)) => c,
        other => panic!("touch chips expected, got {other:?}"),
    }
}

fn cycle(p: &TouchPage) -> &CycleChips {
    match &p.cycle {
        Some(Body::Chips(c)) => c,
        other => panic!("cycle chips expected, got {other:?}"),
    }
}

fn labels<V>(chips: &[Chip<V>]) -> Vec<&'static str> {
    chips.iter().map(|c| c.label).collect()
}

fn on<V>(chips: &[Chip<V>]) -> Vec<&'static str> {
    chips.iter().filter(|c| c.on).map(|c| c.label).collect()
}

#[test]
fn only_a_v2_sony_model_with_touch_controls_has_the_page() {
    assert!(has_page(&walk()));
    let mut full = walk();
    full.settings = SettingsSupport::Full;
    assert!(!has_page(&full), "a v1 device keeps its own pages");
    let mut xm4 = walk();
    xm4.model = Some("WH-1000XM4");
    assert!(!has_page(&xm4), "a model with neither setting");
    let mut galaxy = walk();
    galaxy.model = Some("Galaxy Buds Pro");
    galaxy.brand = Some(Brand::Samsung);
    assert!(!has_page(&galaxy));
    let mut xm5 = walk();
    xm5.model = Some("WH-1000XM5");
    assert!(has_page(&xm5), "a model with only the cycle");
}

// stouch: both groups, the model's functions in its order, the footnotes.
#[test]
fn the_page_shows_what_the_earbuds_confirmed_in_the_models_order() {
    let p = page_of(&walk());
    let t = touch(&p);
    for row in &t.sides {
        assert_eq!(
            labels(&row.chips),
            ["Noise control", "Volume", "Playback", "Nothing"]
        );
        assert!(row.enabled);
        assert_eq!(row.line, WriteLine::None);
        assert_eq!(row.lock, None);
        assert_eq!(row.unrecognised, None);
    }
    assert_eq!(t.sides[0].title, "Left earbud");
    assert_eq!(t.sides[1].title, "Right earbud");
    assert_eq!(on(&t.sides[0].chips), ["Noise control"]);
    assert_eq!(on(&t.sides[1].chips), ["Playback"]);
    assert_eq!(t.sides[0].names[1], "Left earbud: Volume");
    let c = cycle(&p);
    assert_eq!(
        labels(&c.chips),
        [
            "Noise cancelling, Ambient sound, Off",
            "Noise cancelling, Ambient sound",
            "Noise cancelling, Off",
            "Ambient sound, Off"
        ]
    );
    assert_eq!(on(&c.chips), ["Noise cancelling, Ambient sound"]);
    assert_eq!(
        p.touch_note,
        Some(
            "What each earbud's taps and touch and hold do. Sony decides the gestures within each function."
        )
    );
    assert_eq!(
        p.cycle_note,
        Some("What a touch sensor set to Noise control steps through.")
    );
}

// NOTES.md G124: "Noise control and Quick Access" on the WF-1000XM5, which has no cycle; the
// WH-1000XM5 has only the cycle, with the headphones' footnote.
#[test]
fn a_model_shows_only_the_groups_it_has() {
    let mut wf = walk();
    wf.model = Some("WF-1000XM5");
    wf.touch_functions = live(fns(
        TouchFunction::NoiseControlQuickAccess,
        TouchFunction::Playback,
    ));
    let p = page_of(&wf);
    assert_eq!(
        labels(&touch(&p).sides[0].chips),
        ["Noise control and Quick Access", "Playback", "Nothing"]
    );
    assert_eq!(p.cycle, None);
    assert_eq!(p.cycle_note, None);

    let mut xm5 = walk();
    xm5.model = Some("WH-1000XM5");
    xm5.class = Some(DeviceClass::Headphones);
    let p = page_of(&xm5);
    assert_eq!(p.touch, None);
    assert_eq!(p.touch_note, None);
    assert_eq!(
        p.cycle_note,
        Some("What the noise control button steps through.")
    );
}

#[test]
fn a_click_sets_that_earbud_and_keeps_the_other_earbuds_confirmed_function() {
    let p = page_of(&walk());
    let t = touch(&p);
    assert_eq!(
        t.write(Side::Left, 1),
        Some(Setting::TouchFunctions(fns(
            TouchFunction::Volume,
            TouchFunction::Playback
        )))
    );
    assert_eq!(
        t.write(Side::Right, 3),
        Some(Setting::TouchFunctions(fns(
            TouchFunction::NoiseControl,
            TouchFunction::Nothing
        )))
    );
    assert_eq!(t.write(Side::Left, 0), None, "already on");
    assert_eq!(cycle(&p).write(2), Some(Setting::NcCycle(NcCycle::NcOff)));
    assert_eq!(cycle(&p).write(1), None, "already on");
}

// stouch-wait: the waiting line under the earbud that changes, the asked chip pending, every
// chip of the page off.
#[test]
fn a_waiting_write_rings_the_asked_chip_and_turns_the_page_off() {
    let mut s = walk();
    s.touch_functions = Reading::Value {
        value: WriteState::Pending {
            requested: fns(TouchFunction::Volume, TouchFunction::Playback),
            last_confirmed: fns(TouchFunction::NoiseControl, TouchFunction::Playback),
            since: Timestamp::from_millis(0),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let p = page_of(&s);
    let t = touch(&p);
    assert_eq!(
        on(&t.sides[0].chips),
        ["Noise control"],
        "the confirmed value"
    );
    let pending: Vec<_> = t.sides[0].chips.iter().filter(|c| c.pending).collect();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].label, "Volume");
    assert!(
        t.sides[1].chips.iter().all(|c| !c.pending),
        "right is unchanged"
    );
    assert_eq!(
        t.sides[0].line,
        WriteLine::Waiting("Waiting for Walk Buds to confirm\u{2026}".to_owned())
    );
    assert_eq!(t.sides[1].line, WriteLine::None);
    assert!(!t.sides[0].enabled && !t.sides[1].enabled);
    assert!(!cycle(&p).enabled, "the other chips are off while it waits");
    assert_eq!(t.write(Side::Left, 3), None);
}

// stouch-failed: "The left earbud is still on Noise control." with "Try again".
#[test]
fn a_write_not_confirmed_says_what_the_earbud_is_still_on_and_retries() {
    let mut s = walk();
    let requested = fns(TouchFunction::Volume, TouchFunction::Playback);
    s.touch_functions = Reading::Value {
        value: WriteState::NotConfirmed {
            requested,
            last_confirmed: fns(TouchFunction::NoiseControl, TouchFunction::Playback),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let p = page_of(&s);
    let t = touch(&p);
    assert_eq!(
        t.sides[0].line,
        WriteLine::NotConfirmed {
            text:
                "Walk Buds did not confirm the change. The left earbud is still on Noise control."
                    .to_owned()
        }
    );
    assert_eq!(t.sides[0].retry, Some(Setting::TouchFunctions(requested)));
    assert_eq!(t.sides[1].line, WriteLine::None);
    assert!(t.sides[0].enabled, "a new choice is possible");
}

// stouch-cycle-wait and the cycle's "Still {modes}."
#[test]
fn the_cycle_waits_and_says_what_it_still_is() {
    let mut s = walk();
    s.nc_cycle = Reading::Value {
        value: WriteState::Pending {
            requested: NcCycle::NcOff,
            last_confirmed: NcCycle::NcAmbient,
            since: Timestamp::from_millis(0),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let p = page_of(&s);
    let c = cycle(&p);
    assert_eq!(
        c.line,
        WriteLine::Waiting("Waiting for Walk Buds to confirm\u{2026}".to_owned())
    );
    assert_eq!(
        c.chips
            .iter()
            .filter(|x| x.pending)
            .map(|x| x.label)
            .collect::<Vec<_>>(),
        ["Noise cancelling, Off"]
    );
    assert!(
        !touch(&p).sides[0].enabled,
        "the other chips are off while it waits"
    );

    s.nc_cycle = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: NcCycle::NcOff,
            last_confirmed: NcCycle::NcAmbient,
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let p = page_of(&s);
    assert_eq!(
        cycle(&p).line,
        WriteLine::NotConfirmed {
            text: "Walk Buds did not confirm the change. Still Noise cancelling, Ambient sound."
                .to_owned()
        }
    );
    assert_eq!(cycle(&p).retry, Some(Setting::NcCycle(NcCycle::NcOff)));
}

// stouch-unrec, mirrored for the left earbud (G124).
#[test]
fn an_unrecognised_function_selects_nothing_and_locks_the_other_earbud() {
    let mut s = walk();
    s.touch_functions = live(fns(
        TouchFunction::NoiseControl,
        TouchFunction::Unknown(0x47),
    ));
    let p = page_of(&s);
    let t = touch(&p);
    assert_eq!(
        t.sides[0].lock.as_deref(),
        Some(
            "Device Center sets both earbuds in one change, so the left earbud cannot change until the right earbud has a function Device Center knows."
        )
    );
    assert!(!t.sides[0].enabled);
    assert_eq!(
        t.sides[1].unrecognised.as_deref(),
        Some("Right earbud: unrecognised value (0x47). No option is selected.")
    );
    assert_eq!(on(&t.sides[1].chips), [] as [&str; 0]);
    assert!(t.sides[1].enabled, "picking a function for it still works");
    assert_eq!(
        t.write(Side::Right, 1),
        Some(Setting::TouchFunctions(fns(
            TouchFunction::NoiseControl,
            TouchFunction::Volume
        )))
    );
    assert_eq!(t.write(Side::Left, 1), None);

    s.touch_functions = live(fns(TouchFunction::Unknown(0x47), TouchFunction::Playback));
    let p = page_of(&s);
    assert_eq!(
        touch(&p).sides[1].lock.as_deref(),
        Some(
            "Device Center sets both earbuds in one change, so the right earbud cannot change until the left earbud has a function Device Center knows."
        )
    );
}

// G124: a function the earbud reports that is not in the model's list is shown, not dropped.
#[test]
fn a_reported_function_outside_the_models_list_is_still_shown() {
    let mut s = walk();
    s.model = Some("WF-1000XM5");
    s.touch_functions = live(fns(TouchFunction::Volume, TouchFunction::Playback));
    let p = page_of(&s);
    let left = &touch(&p).sides[0];
    assert_eq!(
        labels(&left.chips),
        [
            "Noise control and Quick Access",
            "Playback",
            "Nothing",
            "Volume"
        ]
    );
    assert_eq!(on(&left.chips), ["Volume"]);
    assert_eq!(
        labels(&touch(&p).sides[1].chips),
        ["Noise control and Quick Access", "Playback", "Nothing"]
    );
}

#[test]
fn every_group_without_a_value_says_why_with_the_mocks_lines() {
    let cases: [(Reading<WriteState<TouchFunctions>>, &str); 6] = [
        (
            Reading::Error(ReadError::NoReply),
            "Walk Buds did not answer.",
        ),
        (
            Reading::Error(ReadError::ControlChannelBusy),
            "Another app is using the device's control channel.",
        ),
        (
            Reading::Error(ReadError::NotReported),
            "Walk Buds sent a value Device Center could not read.",
        ),
        (
            Reading::Unsupported {
                reason: "the device lists no touch sensor function".to_owned(),
            },
            "Walk Buds did not report this setting.",
        ),
        // The ruling of 2026-12-06 (stouch-limited): a device that lists only 0xFE.
        (
            Reading::Unsupported {
                reason:
                    "the device lists only the limited touch sensor setting, which is not supported yet"
                        .to_owned(),
            },
            "Device Center does not read touch controls on this model.",
        ),
        (
            Reading::Unsupported {
                reason: "touch controls are read and set on protocol v2 only".to_owned(),
            },
            "Device Center does not read touch controls on this model.",
        ),
    ];
    for (reading, line) in cases {
        let mut s = walk();
        s.touch_functions = reading;
        let p = page_of(&s);
        assert_eq!(p.touch, Some(Body::Dash(line.to_owned())), "{line}");
        assert_eq!(p.touch_note, None, "{line}");
        assert!(
            matches!(p.cycle, Some(Body::Chips(_))),
            "the cycle is its own"
        );
        assert_eq!(row_sub(&s, &now()).as_deref(), Some(line));
    }
}

// stouch-reading: a skeleton while the read is in flight, then "did not answer".
#[test]
fn a_read_in_flight_is_a_skeleton_and_the_row_says_reading() {
    let mut s = walk();
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:31:59Z"),
    };
    s.touch_functions = Reading::Error(ReadError::NotReadYet);
    s.nc_cycle = Reading::Error(ReadError::NotReadYet);
    let p = page_of(&s);
    assert_eq!(p.touch, Some(Body::Reading));
    assert_eq!(p.cycle, Some(Body::Reading));
    assert_eq!(p.touch_note, None);
    assert_eq!(p.cycle_note, None);
    assert_eq!(row_sub(&s, &now()).as_deref(), Some("Reading\u{2026}"));

    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    assert_eq!(
        page_of(&s).touch,
        Some(Body::Dash("Walk Buds did not answer.".to_owned()))
    );
}

// stouch-nc: "Not connected" on every row, the footnote under the last group, and no old value.
#[test]
fn not_connected_shows_no_value() {
    let mut s = walk();
    let since = at("2026-11-25T14:29:00Z");
    s.link = LinkState::Lost { at: since };
    if let Reading::Value { freshness, .. } = &mut s.touch_functions {
        *freshness = freshness.make_stale(since);
    }
    let p = page_of(&s);
    assert_eq!(p.touch, Some(Body::Dash("Not connected".to_owned())));
    assert_eq!(p.cycle, Some(Body::Dash("Not connected".to_owned())));
    assert_eq!(p.touch_note, None);
    assert_eq!(p.cycle_note, Some("Changes are off while not connected."));
    assert_eq!(row_sub(&s, &now()).as_deref(), Some("Not connected"));
}

// stouch-earlier: a connected link over values from an earlier one shows them (the sub page's
// banner dates them) with every chip off: a write needs both earbuds' current functions.
#[test]
fn values_from_an_earlier_link_are_shown_and_cannot_change() {
    let mut s = walk();
    s.touch_functions = Reading::Value {
        value: WriteState::Confirmed(fns(TouchFunction::NoiseControl, TouchFunction::Playback)),
        freshness: Freshness::Stale {
            since: at("2026-11-25T14:29:00Z"),
        },
    };
    let p = page_of(&s);
    let t = touch(&p);
    assert_eq!(on(&t.sides[0].chips), ["Noise control"]);
    assert!(!t.sides[0].enabled && !t.sides[1].enabled);
    assert_eq!(t.write(Side::Left, 1), None);
}

// stSub and pageWalk: "Left noise control · right playback".
#[test]
fn the_more_rows_line_names_both_functions_in_lower_case() {
    assert_eq!(
        row_sub(&walk(), &now()).as_deref(),
        Some("Left noise control \u{b7} right playback")
    );
    let mut s = walk();
    s.touch_functions = live(fns(
        TouchFunction::NoiseControl,
        TouchFunction::Unknown(0x47),
    ));
    assert_eq!(
        row_sub(&s, &now()).as_deref(),
        Some("Left noise control \u{b7} right unrecognised")
    );
    // G124: a model without functions names its cycle.
    let mut xm5 = walk();
    xm5.model = Some("WH-1000XM5");
    assert_eq!(
        row_sub(&xm5, &now()).as_deref(),
        Some("Noise cancelling, Ambient sound")
    );
    let mut v1 = walk();
    v1.settings = SettingsSupport::Full;
    assert_eq!(row_sub(&v1, &now()), None);
}

#[test]
fn a_refused_write_is_said_under_its_group() {
    let s = walk();
    let mut writes = Writes::new();
    writes.refuse(
        s.id,
        Setting::NcCycle(NcCycle::NcOff),
        ApiError::NotConnected,
    );
    let p = page(&s, &writes, &now()).expect("page");
    assert!(matches!(cycle(&p).line, WriteLine::Refused(_)));
    assert_eq!(touch(&p).refused, WriteLine::None);
}
