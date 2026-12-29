//! The Galaxy view core (`dc_app::view::galaxy`, Galaxy Task 16): the state of a device, the words
//! of each state, the cells of a reading, the write line and the check of a noise control cycle.
//!
//! Provenance: every text is the approved mock's, `design/mock/index.html` at commit ad7aa27,
//! at the line each test names (`derived-doc`); the sessions are the generated fixtures
//! `fixtures/galaxy_mock_*_derived.txt` (`derived-upstream`, `gen_galaxy.py`). Nothing here is
//! output of the code under test.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_api::{
    AmbientCustom, ApiError, ConversationTimeout, CycleSet, DeviceSnapshot, GalaxyEq,
    GalaxySetting, NoiseControl, NoiseCycle, TouchAction, WearState,
};
use dc_app::view::galaxy::{
    CYCLE_REFUSED, Cell, CycleMode, FIELDS, Field, GalaxyStatus, Side, WriteLine, can_change, cell,
    cell_enum, cycle_toggle, field_name, field_of, out_of_range, shown_setting, status,
    status_copy, unrecognised, value_label, wear_cell, write_line,
};
use dc_app::writes::Writes;
use dc_core::{Freshness, LinkState, ReadError, Reading, Timestamp, WriteState};
use rig::{Rig, ThemeMode};

/// The snapshot of a Galaxy fixture at 14:28:02 on the rig.
fn device(fixture: &str) -> DeviceSnapshot {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig.device().clone()
}

fn base() -> DeviceSnapshot {
    device("galaxy_mock_base_derived.txt")
}

fn live() -> Freshness {
    Freshness::Live {
        received_at: Timestamp::from_millis(0),
    }
}

fn value<T>(v: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(v),
        freshness: live(),
    }
}

#[test]
fn status_of_each_link_case() {
    // The fixtures are the sessions of the checklist's states; Ready is the mock default.
    assert_eq!(
        status(&device("galaxy_mock_base_derived.txt")),
        Some(GalaxyStatus::Ready)
    );
    assert_eq!(
        status(&device("galaxy_mock_busy_derived.txt")),
        Some(GalaxyStatus::Busy)
    );
    assert_eq!(
        status(&device("galaxy_mock_first_read_derived.txt")),
        Some(GalaxyStatus::Connecting)
    );
    // The replay cannot hold a link that was never up (`NotConnected { last_seen: None }`), so
    // the snapshot of a first read is given that link by hand: still no value anywhere.
    let mut unread = device("galaxy_mock_first_read_derived.txt");
    unread.link = LinkState::NotConnected { last_seen: None };
    assert_eq!(status(&unread), Some(GalaxyStatus::Unread));
    // The same snapshot after the app has seen the device is not "unread".
    unread.link = LinkState::NotConnected {
        last_seen: Some(Timestamp::from_millis(1)),
    };
    assert_eq!(status(&unread), Some(GalaxyStatus::Ready));
    // A link that is coming up and has no value is Connecting too.
    let mut coming = device("galaxy_mock_first_read_derived.txt");
    coming.link = LinkState::Connecting;
    assert_eq!(status(&coming), Some(GalaxyStatus::Connecting));
}

#[test]
fn a_device_that_is_not_galaxy_has_no_status() {
    let mut s = base();
    s.galaxy = None;
    assert_eq!(status(&s), None);
}

#[test]
fn earbuds_that_never_answered_are_not_connecting_forever() {
    // Ruling 15 is the first read in flight. After the 5 s wait every reading says the earbuds
    // did not answer, and the page says so instead of "Connecting…".
    let mut rig = Rig::new(
        "galaxy_mock_first_read_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:08");
    assert_eq!(status(rig.device()), Some(GalaxyStatus::Ready));
}

// derived-doc: design/mock/index.html:982 (connecting), ruling 15 (a connected link with no value
// is a first read in flight), commit ad7aa27.
#[test]
fn connected_with_nothing_read_is_connecting() {
    let s = device("galaxy_mock_first_read_derived.txt");
    assert!(matches!(s.link, LinkState::Connected { .. }));
    let st = status(&s).expect("a Galaxy device");
    assert_eq!(st, GalaxyStatus::Connecting);
    let copy = status_copy(st).expect("copy of a state");
    assert_eq!(copy.fresh_text, Some("Connecting\u{2026}"));
    assert_eq!(copy.fresh_short, Some("Connecting\u{2026}"));
}

// derived-doc: design/mock/index.html:981-983 (the rows of `T` that remain: the "not ported yet"
// row at :980 is gone, every Galaxy model has a session), commit ad7aa27.
#[test]
fn status_copy_matches_mock() {
    let mut s = base();
    s.link = LinkState::Connected {
        since: Timestamp::from_millis(0),
    };
    assert_eq!(status_copy(GalaxyStatus::Ready), None);
    let row = |st| {
        let c = status_copy(st).expect("a row");
        (c.part_note, c.fresh_text, c.fresh_short, c.nav_note)
    };
    assert_eq!(
        row(GalaxyStatus::Busy),
        (
            "not read",
            Some("Connected for audio \u{b7} control channel in use"),
            Some("Controls in use elsewhere"),
            "Control channel in use"
        )
    );
    assert_eq!(
        row(GalaxyStatus::Connecting),
        (
            "not read yet",
            Some("Connecting\u{2026}"),
            Some("Connecting\u{2026}"),
            "Connecting\u{2026}"
        )
    );
    // The mock's freshness texts of this row are empty: there is no line to draw.
    assert_eq!(
        row(GalaxyStatus::Unread),
        ("not read yet", None, None, "Not read yet")
    );
}

// derived-doc: design/mock/index.html:943-945 (`GN`), commit ad7aa27.
#[test]
fn field_names_match_mock() {
    let expected = [
        (Field::Mode, "noise control"),
        (Field::Anc, "noise cancelling level"),
        (Field::Amb, "ambient level"),
        (Field::Eq, "equalizer"),
        (Field::Detect, "voice detection"),
        (Field::Tmo, "voice detection wait"),
        (Field::OneBud, "noise control with one earbud"),
        (Field::Lock, "touch lock"),
        (Field::Dtap, "double tap for volume"),
        (Field::Sidetone, "sidetone"),
        (Field::Bal, "stereo balance"),
        (Field::Touch, "touch and hold"),
        (Field::Cycle, "noise control cycle"),
        (Field::Custom, "custom ambient sound"),
        // provenance: derived-doc: design/mock/index.html `gxLatency` ("to confirm low latency"),
        // G128, approved 2026-12-21.
        (Field::LowLatency, "low latency"),
    ];
    assert_eq!(expected.len(), FIELDS.len());
    for (field, name) in expected {
        assert_eq!(field_name(field), name, "{field:?}");
        assert!(FIELDS.contains(&field), "{field:?}");
    }
}

// Low latency is a field of the Sound page since its mock was approved (G128, 2026-12-21), so a
// write of it that waits turns every control off.
#[test]
fn low_latency_is_a_field_and_its_waiting_write_locks_the_page() {
    let field = field_of(&GalaxySetting::LowLatency(true));
    assert_eq!(field, Field::LowLatency);
    assert!(FIELDS.contains(&field));
    let mut s = base();
    let g = s.galaxy.as_mut().expect("galaxy");
    g.low_latency = Reading::Value {
        value: WriteState::Pending {
            requested: true,
            last_confirmed: false,
            since: Timestamp::from_millis(0),
        },
        freshness: live(),
    };
    let g = s.galaxy.clone().expect("galaxy");
    assert!(!can_change(&s, &g.eq, &Writes::new()));
    assert!(!can_change(&s, &g.noise_control, &Writes::new()));
}

#[test]
fn every_setting_belongs_to_its_field() {
    let side = CycleSet {
        off: true,
        ambient: false,
        anc: false,
        adaptive: false,
    };
    let cases = [
        (GalaxySetting::NoiseControl(NoiseControl::Off), Field::Mode),
        (GalaxySetting::AmbientLevel(1), Field::Amb),
        (GalaxySetting::AncLevel(1), Field::Anc),
        (
            GalaxySetting::NoiseCycle(NoiseCycle {
                left: side,
                right: side,
            }),
            Field::Cycle,
        ),
        (GalaxySetting::DetectConversations(true), Field::Detect),
        (
            GalaxySetting::ConversationTimeout(ConversationTimeout::Seconds5),
            Field::Tmo,
        ),
        (GalaxySetting::Eq(GalaxyEq::Soft), Field::Eq),
        (GalaxySetting::StereoBalance(3), Field::Bal),
        (GalaxySetting::TouchLock(true), Field::Lock),
        (
            GalaxySetting::TouchAndHold {
                left: None,
                right: None,
            },
            Field::Touch,
        ),
        (GalaxySetting::Sidetone(true), Field::Sidetone),
        (GalaxySetting::OneEarbud(true), Field::OneBud),
        (GalaxySetting::OutsideDoubleTap(true), Field::Dtap),
        (
            GalaxySetting::AmbientCustom(AmbientCustom {
                enabled: true,
                left: 1,
                right: 1,
                tone: 1,
            }),
            Field::Custom,
        ),
        (GalaxySetting::LowLatency(true), Field::LowLatency),
    ];
    assert_eq!(cases.len(), FIELDS.len());
    for (setting, field) in cases {
        assert_eq!(field_of(&setting), field);
    }
}

// derived-doc: design/mock/index.html:948-961 (`gval`), 934 (`TLN`), 947 (`cyc`), commit ad7aa27.
// A side with no action is not a value of the earbuds: it says so in the mock's words for a
// reading the app has not got (`:983`, "Not read yet").
#[test]
fn a_touch_side_without_an_action_says_it_was_not_read() {
    assert_eq!(
        value_label(&GalaxySetting::TouchAndHold {
            left: None,
            right: Some(TouchAction::Volume),
        }),
        "left not read yet, right volume"
    );
}

#[test]
fn value_labels_match_gval() {
    assert_eq!(value_label(&GalaxySetting::AncLevel(1)), "level 1");
    assert_eq!(value_label(&GalaxySetting::StereoBalance(16)), "16 of 32");
    assert_eq!(
        value_label(&GalaxySetting::TouchAndHold {
            left: Some(TouchAction::NoiseControl),
            right: Some(TouchAction::NoiseControl),
        }),
        "left noise control, right noise control"
    );
    assert_eq!(
        value_label(&GalaxySetting::TouchAndHold {
            left: Some(TouchAction::OtherLeft),
            right: Some(TouchAction::OtherRight),
        }),
        "left other (left action), right other (right action)"
    );
    let ambient_anc = CycleSet {
        off: false,
        ambient: true,
        anc: true,
        adaptive: false,
    };
    let off = CycleSet {
        off: true,
        ambient: false,
        anc: false,
        adaptive: false,
    };
    assert_eq!(
        value_label(&GalaxySetting::NoiseCycle(NoiseCycle {
            left: ambient_anc,
            right: off,
        })),
        "left Ambient Sound, Noise Cancelling; right Off"
    );
    assert_eq!(
        value_label(&GalaxySetting::AmbientCustom(AmbientCustom {
            enabled: true,
            left: 2,
            right: 3,
            tone: 1,
        })),
        "on, left 2, right 3, tone 1"
    );
    assert_eq!(
        value_label(&GalaxySetting::ConversationTimeout(
            ConversationTimeout::Seconds10
        )),
        "10 seconds"
    );
    assert_eq!(
        value_label(&GalaxySetting::Eq(GalaxyEq::BassBoost)),
        "Bass boost"
    );
    assert_eq!(value_label(&GalaxySetting::Eq(GalaxyEq::Off)), "Off (flat)");
    assert_eq!(
        value_label(&GalaxySetting::NoiseControl(NoiseControl::NoiseReduction)),
        "Noise Cancelling"
    );
    assert_eq!(value_label(&GalaxySetting::AmbientLevel(2)), "2");
    assert_eq!(value_label(&GalaxySetting::TouchLock(false)), "off");
    assert_eq!(value_label(&GalaxySetting::Sidetone(true)), "on");
    // A value outside the table is named as such, never guessed.
    assert_eq!(
        value_label(&GalaxySetting::Eq(GalaxyEq::Unknown(9))),
        "unrecognised value (9)"
    );
}

// derived-doc: design/mock/index.html:1266 (the refusal text and the empty-side check), commit
// ad7aa27.
#[test]
fn empty_cycle_side_is_refused_with_mock_text() {
    assert_eq!(
        CYCLE_REFUSED,
        "Each earbud needs at least one mode. Device Center did not send this change."
    );
}

#[test]
fn cycle_toggle_refuses_an_empty_side() {
    let one = CycleSet {
        off: false,
        ambient: false,
        anc: true,
        adaptive: false,
    };
    let two = CycleSet {
        off: false,
        ambient: true,
        anc: true,
        adaptive: false,
    };
    let shown = NoiseCycle {
        left: two,
        right: one,
    };
    // Unticking the last mode on the right sends nothing.
    assert_eq!(
        cycle_toggle(shown, Side::Right, CycleMode::Anc),
        Err(CYCLE_REFUSED)
    );
    // Unticking one of two is a change, on that side only.
    let next = cycle_toggle(shown, Side::Left, CycleMode::Ambient).expect("a valid change");
    assert_eq!(
        next,
        NoiseCycle {
            left: CycleSet {
                off: false,
                ambient: false,
                anc: true,
                adaptive: false,
            },
            right: one,
        }
    );
    // Ticking a mode is a change too.
    let more = cycle_toggle(shown, Side::Right, CycleMode::Off).expect("a valid change");
    assert!(more.right.off && more.right.anc && !more.right.ambient);
    assert_eq!(more.left, two);
}

// derived-doc: ruling 19 (a refused request shows the manager's own words, no "Try again"; as a
// sentence since the coordinator's ruling of 2026-12-21, NOTES.md),
// commit ad7aa27 (mock :1025 draws a refusal as an error status line).
#[test]
fn refused_write_shows_the_api_sentence() {
    let s = base();
    let g = s.galaxy.as_ref().expect("galaxy");
    let busy = ApiError::ControlChannelBusy;
    assert_eq!(
        write_line(&s, g, Some(&busy), &[Field::Eq]),
        WriteLine::Refused(
            "Another app is using the device's control channel; close it and try again.".to_owned()
        )
    );
    assert_eq!(write_line(&s, g, None, &[Field::Eq]), WriteLine::None);
}

// derived-doc: design/mock/index.html:1021-1024 (`gMsg`), commit ad7aa27.
#[test]
fn write_line_words_follow_the_mock() {
    let mut s = base();
    let name = "Galaxy Buds Pro";
    let g = s.galaxy.as_mut().expect("galaxy");
    g.stereo_balance = Reading::Value {
        value: WriteState::Pending {
            requested: 32,
            last_confirmed: 16,
            since: Timestamp::from_millis(0),
        },
        freshness: live(),
    };
    let g = s.galaxy.clone().expect("galaxy");
    assert_eq!(
        write_line(&s, &g, None, &[Field::Bal]),
        WriteLine::Waiting(format!(
            "Waiting for {name} to confirm stereo balance\u{2026}"
        ))
    );
    // A group's line is about its own fields.
    assert_eq!(write_line(&s, &g, None, &[Field::Eq]), WriteLine::None);
    // The mode has none: it uses the mode status (mock :1022).
    assert_eq!(write_line(&s, &g, None, &[Field::Mode]), WriteLine::None);
}

// derived-doc: design/mock/index.html:1024 and rule A5 (the value shown is the last one the
// device confirmed), spec section 4.1 at ad7aa27.
#[test]
fn still_comes_from_the_current_value() {
    let mut s = base();
    let g = s.galaxy.as_mut().expect("galaxy");
    g.stereo_balance = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: 20,
            last_confirmed: 16,
        },
        freshness: live(),
    };
    let g = s.galaxy.clone().expect("galaxy");
    assert_eq!(
        write_line(&s, &g, None, &[Field::Bal]),
        WriteLine::NotConfirmed {
            text: "Galaxy Buds Pro did not confirm stereo balance. Still 16 of 32.".to_owned()
        }
    );
    // A report of 18 turns it Confirmed(18): the line is gone and 18 is what is shown.
    let mut s2 = s.clone();
    s2.galaxy.as_mut().expect("galaxy").stereo_balance = value(18);
    let g2 = s2.galaxy.clone().expect("galaxy");
    assert_eq!(write_line(&s2, &g2, None, &[Field::Bal]), WriteLine::None);
    assert_eq!(
        shown_setting(&g2, Field::Bal),
        Some(GalaxySetting::StereoBalance(18))
    );
}

// derived-doc: spec section 4.1 at ad7aa27; design/mock/index.html:1012, :1032, :1236 (a waiting
// write disables every control, the mode buttons included).
#[test]
fn every_control_locked_while_a_write_waits() {
    let s = base();
    let writes = Writes::new();
    let g = s.galaxy.clone().expect("galaxy");
    macro_rules! all {
        ($s:expr, $g:expr, $want:expr) => {{
            let g = &$g;
            let s = &$s;
            let got = [
                can_change(s, &g.noise_control, &writes),
                can_change(s, &g.ambient_level, &writes),
                can_change(s, &g.anc_level, &writes),
                can_change(s, &g.noise_cycle, &writes),
                can_change(s, &g.detect_conversations, &writes),
                can_change(s, &g.conversation_timeout, &writes),
                can_change(s, &g.eq, &writes),
                can_change(s, &g.stereo_balance, &writes),
                can_change(s, &g.touch_lock, &writes),
                can_change(s, &g.touch_and_hold, &writes),
                can_change(s, &g.sidetone, &writes),
                can_change(s, &g.one_earbud, &writes),
                can_change(s, &g.outside_double_tap, &writes),
                can_change(s, &g.ambient_custom, &writes),
                can_change(s, &g.low_latency, &writes),
            ];
            assert_eq!(got.len(), FIELDS.len());
            assert!(got.iter().all(|c| *c == $want), "{got:?}");
        }};
    }
    // A positive control: with nothing waiting every control of a live device can change.
    all!(s, g, true);
    let mut waiting = s.clone();
    waiting.galaxy.as_mut().expect("galaxy").stereo_balance = Reading::Value {
        value: WriteState::Pending {
            requested: 32,
            last_confirmed: 16,
            since: Timestamp::from_millis(0),
        },
        freshness: live(),
    };
    let wg = waiting.galaxy.clone().expect("galaxy");
    all!(waiting, wg, false);
}

// derived-doc: design/mock/index.html:1005-1011 (`gnote`), 938 (`gOut`), commit ad7aa27.
#[test]
fn cells_name_their_reason() {
    let no_reply: Reading<WriteState<u8>> = Reading::Error(ReadError::NoReply);
    assert_eq!(cell(&no_reply), Cell::Missing("The earbuds did not answer"));
    let firmware: Reading<WriteState<u8>> = Reading::Unsupported {
        reason: "not reported by this firmware".to_owned(),
    };
    assert_eq!(
        cell(&firmware),
        Cell::Missing("Not reported by this firmware")
    );
    let invalid: Reading<WriteState<u8>> = Reading::Error(ReadError::InvalidValue {
        what: "stereo balance",
        raw: 40,
    });
    assert_eq!(cell(&invalid), Cell::OutOfRange(40));
    let unknown = value(GalaxyEq::Unknown(9));
    assert_eq!(
        cell_enum(&unknown, |e| match e {
            GalaxyEq::Unknown(n) => Some(*n),
            GalaxyEq::Off
            | GalaxyEq::BassBoost
            | GalaxyEq::Soft
            | GalaxyEq::Dynamic
            | GalaxyEq::Clear
            | GalaxyEq::TrebleBoost
            | GalaxyEq::Custom => None,
        }),
        Cell::Unrecognised(9)
    );
    assert_eq!(cell(&value(16_u8)), Cell::Value(16));
    let not_read: Reading<WriteState<u8>> = Reading::Error(ReadError::NotReadYet);
    assert_eq!(cell(&not_read), Cell::Missing("Not read yet"));
    // A wear state outside the table is named, not guessed.
    let wear = Reading::Value {
        value: WearState::Unknown(5),
        freshness: live(),
    };
    assert_eq!(wear_cell(&wear), Cell::Unrecognised(5));
    // The 2019 Buds' one code for an earbud that is not worn is a value, not an unrecognised code.
    // derived-doc: the task brief (a 2019 Buds earbud that is not worn; it may be in the case or
    // out), the wording `not worn` of `dc-cli/src/render_galaxy.rs`.
    let not_worn = Reading::Value {
        value: WearState::Unknown(0),
        freshness: live(),
    };
    assert_eq!(wear_cell(&not_worn), Cell::Value(WearState::Unknown(0)));
    assert_eq!(unrecognised(9), "Unrecognised value (9)");
    assert_eq!(out_of_range(40), "Out of range (40)");
}

// derived-doc: docs/engineering-rules.md rule A1 (`Unsupported { reason }` names what is not
// handled; a feature not on the model is a distinct result). The reasons are dc-api's own
// sentences (`dc-api/src/session/galaxy/write.rs:165`, `galaxy_snapshot.rs:146`).
#[test]
fn an_unsupported_reason_is_shown_verbatim_never_as_not_on_this_model() {
    for (reason, shown) in [
        (
            "the advanced touch lock on Galaxy Buds Pro is not supported yet",
            "The advanced touch lock on Galaxy Buds Pro is not supported yet.",
        ),
        (
            "this model's status layout is not supported yet",
            "This model's status layout is not supported yet.",
        ),
    ] {
        let r: Reading<WriteState<u8>> = Reading::Unsupported {
            reason: reason.to_owned(),
        };
        assert_eq!(cell(&r), Cell::Unsupported(shown.to_owned()));
    }
}

// derived-doc: `view/device.rs` `read_error_note` (G8): an error with no copy in the mock is
// shown as its own message.
#[test]
fn a_read_error_with_no_mock_copy_is_shown_as_its_own_message() {
    for e in [
        ReadError::NotConnected,
        ReadError::ModelNotRecognised,
        ReadError::FeatureNotOnModel,
        ReadError::LinkDropped,
        ReadError::ControlChannelBusy,
        ReadError::NotReported,
    ] {
        let text = e.to_string();
        let r: Reading<WriteState<u8>> = Reading::Error(e);
        assert_eq!(cell(&r), Cell::Error(text));
    }
}

#[test]
fn the_shown_setting_of_a_reading_without_a_value_is_none() {
    let mut rig = Rig::new(
        "galaxy_mock_noreply2_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:08");
    let g = rig.device().galaxy.clone().expect("galaxy");
    assert_eq!(shown_setting(&g, Field::Eq), None);
    assert_eq!(cell(&g.eq), Cell::Missing("The earbuds did not answer"));
}

// derived-doc: design/mock/index.html:516 (`fam: "galaxy"`, `tone: "#ec6aa5"`), owner ruling 14,
// commit ad7aa27: the Galaxy family has its own tone, whatever its position in the sidebar.
#[test]
fn a_galaxy_device_takes_the_galaxy_tone_at_any_position() {
    use dc_app::theme::tokens::{GALAXY_TONE, tone_for};
    let mut rig = Rig::xm4_and_galaxy(ThemeMode::Dark);
    rig.at("14:28:02");
    let now = dc_app::view::time::Now {
        at: rig.now(),
        tz: jiff::tz::TimeZone::UTC,
    };
    let nav = dc_app::view::nav::nav(rig.core().devices(), &now);
    assert_eq!(nav.connected.len(), 2);
    // Whichever position the Galaxy device is listed at, it is pink; the other keeps its own.
    for (position, item) in nav.connected.iter().enumerate() {
        let galaxy = item.name == "Galaxy Buds Pro";
        let want = if galaxy {
            GALAXY_TONE
        } else {
            tone_for(position)
        };
        assert_eq!(item.tone, want, "{} at {position}", item.name);
    }
    assert!(nav.connected.iter().any(|i| i.tone == GALAXY_TONE));
}

// derived-doc: design/mock/index.html:1042 (the About group's Firmware line in each state that
// replaces the settings, commit ad7aa27).
#[test]
fn the_about_firmware_line_of_each_state_is_the_mocks() {
    use dc_app::view::galaxy::about_firmware_sub;
    assert_eq!(
        about_firmware_sub(GalaxyStatus::Busy).as_deref(),
        Some("Another app has the control channel")
    );
    for st in [GalaxyStatus::Connecting, GalaxyStatus::Unread] {
        assert_eq!(about_firmware_sub(st).as_deref(), Some("Not read yet"));
    }
    assert_eq!(about_firmware_sub(GalaxyStatus::Ready), None);
}
