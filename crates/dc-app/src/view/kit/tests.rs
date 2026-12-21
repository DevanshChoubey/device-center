//! The kit's states with a fictional brand, "Acme". Each expected line is the approved mock's
//! (design/mock/index.html `opNoise`, `opTog`, `fmsg`, `ST_LINE`, `pageOppo`; the "Mode from" line
//! is `modesBlock`'s), unless a test says otherwise. Acme's settings are other brands' `Setting`s:
//! only which one is asked for matters here.

#![allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "the kit asks for words of a reference, whatever the type"
)]

use dc_api::{ApiError, DeviceSnapshot, EqPreset, Setting};
use dc_core::{DeviceClass, Freshness, LinkState, ReadError, Reading, Timestamp, WriteState};

use super::*;
use crate::view::fixtures::{at, live_at, lost, now, studio_cans};
use crate::view::labels::ModeStatus;
use crate::view::time::Now;
use crate::writes::Writes;

const NAME: &str = "Studio Cans";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Off,
    Nc(u8),
    Unknown(u8),
}

/// Acme's readings.
#[derive(Clone)]
struct Acme {
    noise: Reading<WriteState<Mode>>,
    eq: Reading<WriteState<EqPreset>>,
    bass: Reading<WriteState<i8>>,
    wear: Reading<WriteState<bool>>,
    ldac: Reading<bool>,
}

fn value<T>(value: WriteState<T>) -> Reading<WriteState<T>> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn live<T>(v: T) -> Reading<WriteState<T>> {
    value(WriteState::Confirmed(v))
}

fn pending<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    value(WriteState::Pending {
        requested,
        last_confirmed,
        since: Timestamp::from_millis(0),
    })
}

fn failed<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
    value(WriteState::NotConfirmed {
        requested,
        last_confirmed,
    })
}

fn stale<T>(r: Reading<T>) -> Reading<T> {
    match r {
        Reading::Value { value, .. } => Reading::Value {
            value,
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        },
        Reading::Unsupported { .. } | Reading::Error(_) => r,
    }
}

fn acme() -> Acme {
    Acme {
        noise: live(Mode::Nc(2)),
        eq: live(EqPreset::Bright),
        bass: live(2),
        wear: live(true),
        ldac: Reading::Value {
            value: false,
            freshness: live_at("2026-11-25T14:32:00Z"),
        },
    }
}

fn mode_words(m: &Mode) -> String {
    match m {
        Mode::Off => "Off".to_owned(),
        Mode::Nc(_) => "Noise cancelling".to_owned(),
        Mode::Unknown(code) => unrecognised(u32::from(*code)),
    }
}

/// Setting 0 is off, any other noise cancelling.
fn set_noise(m: Mode) -> Setting {
    let level = match m {
        Mode::Off => 0,
        Mode::Nc(level) | Mode::Unknown(level) => i8::try_from(level).unwrap(),
    };
    Setting::EqBands([level, 0, 0, 0, 0, 0])
}

fn set_bass(v: i32) -> Setting {
    Setting::EqBands([0, i8::try_from(v).unwrap(), 0, 0, 0, 0])
}

fn eq_words(p: &EqPreset) -> String {
    crate::view::headphones::eq_preset_label(*p)
}

fn rows(k: &mut Kit<'_>, r: &Acme) {
    k.group("Noise control");
    // The strip knows "noise cancelling", the chips under it the level.
    let family = |m: Mode| match m {
        Mode::Nc(_) => Mode::Nc(1),
        Mode::Off | Mode::Unknown(_) => m,
    };
    k.modes(
        "Noise control",
        Field::from(&r.noise).map(family),
        &[
            Segment::new(Face::Off, "Off", Mode::Off),
            Segment::new(Face::NoiseCancelling, "Noise Cancelling", Mode::Nc(1)),
        ],
        mode_words,
        set_noise,
    );
    let level = |m: Mode| match m {
        Mode::Nc(level) => Some(level),
        Mode::Off | Mode::Unknown(_) => None,
    };
    let levels = Field::from(&r.noise).map(level);
    if matches!(levels.shown(), Some(Some(_))) {
        k.choice(
            "Level",
            levels,
            &[("Low", Some(1)), ("High", Some(2))],
            |l| format!("{l:?}"),
            |l| set_noise(l.map_or(Mode::Off, Mode::Nc)),
        );
    }
    k.group("Sound");
    k.choice(
        "EQ preset",
        &r.eq,
        &[("Off", EqPreset::Off), ("Bright", EqPreset::Bright)],
        eq_words,
        Setting::EqPreset,
    );
    k.slider("Bass level", &r.bass, Range::new(-5, 5), signed, set_bass);
    k.group("Controls");
    if has(&r.wear) {
        k.switch("In-ear detection", &r.wear, Setting::PauseWhenTakenOff)
            .sub("Pauses music");
    }
    k.value("LDAC", Field::reported(&r.ldac), |on| on_off(*on));
}

fn page_with(s: &DeviceSnapshot, r: &Acme, writes: &Writes) -> Page {
    let now = now();
    let mut k = Kit::new(s, writes, &now);
    rows(&mut k, r);
    k.finish()
}

fn page(s: &DeviceSnapshot, r: &Acme) -> Page {
    page_with(s, r, &Writes::new())
}

fn groups(page: Page) -> (Vec<Group>, Option<String>) {
    match page {
        Page::Groups { groups, footnote } => (groups, footnote),
        other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("not groups: {other:?}"),
    }
}

fn all_rows(page: Page) -> Vec<Row> {
    groups(page).0.into_iter().flat_map(|g| g.rows).collect()
}

fn strip(rows: &[Row]) -> &ModeStrip {
    rows.iter()
        .find_map(|r| {
            if let Row::ModeStrip(m) = r {
                Some(m)
            } else {
                None
            }
        })
        .expect("a strip")
}

fn choice<'a>(rows: &'a [Row], title: &str) -> &'a Choice {
    rows.iter()
        .find_map(|r| {
            if let Row::Choice(c) = r
                && c.title == title
            {
                Some(c)
            } else {
                None
            }
        })
        .expect("a choice")
}

fn slider(rows: &[Row]) -> &Slider {
    rows.iter()
        .find_map(|r| {
            if let Row::Slider(s) = r {
                Some(s)
            } else {
                None
            }
        })
        .expect("a slider")
}

fn wear(rows: &[Row]) -> &Switch {
    rows.iter()
        .find_map(|r| {
            if let Row::Switch(s) = r {
                Some(s)
            } else {
                None
            }
        })
        .expect("a switch")
}

fn dash(rows: &[Row], title: &str) -> String {
    rows.iter()
        .find_map(|r| {
            if let Row::Value(v) = r
                && v.title == title
                && v.value.is_none()
            {
                v.sub.clone()
            } else {
                None
            }
        })
        .expect("a dash row")
}

fn enabled(rows: &[Row]) -> Vec<bool> {
    rows.iter()
        .filter_map(|r| match r {
            Row::ModeStrip(m) => Some(m.block.buttons.iter().any(|b| b.enabled)),
            Row::Choice(c) => Some(c.enabled),
            Row::Switch(s) => Some(s.enabled),
            Row::Slider(s) => Some(s.enabled),
            Row::Value(_) | Row::Reason(_) => None,
        })
        .collect()
}

#[test]
fn a_confirmed_page_offers_every_other_value() {
    let (groups, note) = groups(page(&studio_cans(72), &acme()));
    assert_eq!(
        groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(),
        ["Noise control", "Sound", "Controls"]
    );
    assert_eq!(note.as_deref(), Some(CONFIRMED_NOTE_HEADPHONES));
    let rows: Vec<Row> = groups.into_iter().flat_map(|g| g.rows).collect();
    assert_eq!(enabled(&rows), [true; 5]);

    let m = strip(&rows);
    assert_eq!(
        m.block.status,
        ModeStatus::Line {
            text: "Noise cancelling \u{b7} confirmed by the device".to_owned(),
            failed: false
        }
    );
    assert_eq!(m.write(0), Some(set_noise(Mode::Off)));
    assert_eq!(m.write(1), None, "the one that is on");
    assert_eq!(m.write(2), None, "no such segment");
    let level = choice(&rows, "Level");
    assert_eq!(
        level.write(0),
        Some(set_noise(Mode::Nc(1))),
        "the level of the same reading"
    );
    assert_eq!(level.write(1), None);
    let eq = choice(&rows, "EQ preset");
    assert_eq!(eq.write(0), Some(Setting::EqPreset(EqPreset::Off)));
    assert_eq!(eq.write(1), None);
    let bass = slider(&rows);
    assert_eq!(
        (bass.value, bass.words.as_str(), bass.position()),
        (2, "+2", 7)
    );
    assert_eq!(bass.write(0), Some(set_bass(-5)));
    assert_eq!(bass.write(7), None, "let go where it was");
    assert_eq!(bass.write(11), None, "past the end");
    let s = wear(&rows);
    assert!(s.on && !s.pending);
    assert_eq!(s.write(), Some(Setting::PauseWhenTakenOff(false)));
}

// Coordinator's ruling 2026-12-21 (NOTES.md): the segment that is on is as strong as the others
// while the strip can be used, and it still sends nothing.
#[test]
fn the_segment_that_is_on_is_not_drawn_as_unavailable() {
    let rows = all_rows(page(&studio_cans(72), &acme()));
    let m = strip(&rows);
    assert!(m.block.buttons[1].on);
    assert!(m.block.buttons.iter().all(|b| b.enabled));
    assert_eq!(m.write(1), None);
    // The strip that is off as a whole dims it with the others.
    let rows = all_rows(page(&lost(studio_cans(72)), &acme()));
    assert!(strip(&rows).block.buttons.iter().all(|b| !b.enabled));
}

#[test]
fn a_segment_carries_its_short_label_beside_the_full_name() {
    let (s, r, writes, now) = (studio_cans(72), acme(), Writes::new(), now());
    let mut k = Kit::new(&s, &writes, &now);
    let on = Segment::new(Face::NoiseCancelling, "Noise Cancelling", Mode::Nc(2)).short("Cancel");
    let off = Segment::new(Face::Off, "Off", Mode::Off);
    k.modes("Noise control", &r.noise, &[on, off], mode_words, set_noise);
    let rows = all_rows(k.finish());
    let labels: Vec<_> = (strip(&rows).block.buttons.iter())
        .map(|b| (b.label, b.short))
        .collect();
    assert_eq!(
        labels,
        [("Noise Cancelling", Some("Cancel")), ("Off", None)]
    );
}

// Coordinator's ruling 2026-12-21 (NOTES.md): dc-api's fragments are shown as sentences.
#[test]
fn a_reason_is_shown_as_a_sentence() {
    for (reason, shown) in [
        (
            "the ten-band equalizer is not supported yet",
            "The ten-band equalizer is not supported yet.",
        ),
        ("DSEE is off", "DSEE is off."),
        ("aptX is not listed", "aptX is not listed."),
        ("dcx can change it", "dcx can change it."),
        ("Read only on this model.", "Read only on this model."),
        (
            "device-center does not know it",
            "Device Center does not know it.",
        ),
        ("not listed (3 bytes)", "Not listed (3 bytes)."),
        ("", ""),
    ] {
        assert_eq!(sentence(reason), shown);
    }
}

// Rule A5: the confirmed value stays, the one asked for is only marked, and nothing else sends.
#[test]
fn a_write_that_waits_turns_every_control_off() {
    let mut r = acme();
    r.noise = pending(Mode::Off, Mode::Nc(2));
    let rows = all_rows(page(&studio_cans(72), &r));
    assert_eq!(enabled(&rows), [false; 5]);
    let m = strip(&rows);
    assert!(m.block.buttons[1].on && !m.block.buttons[1].pending);
    assert!(m.block.buttons[0].pending && !m.block.buttons[0].on);
    assert_eq!(
        m.block.status,
        ModeStatus::Line {
            text: format!("Waiting for {NAME} to confirm Off\u{2026}"),
            failed: false
        }
    );
    assert_eq!(m.write(0), None);
    assert_eq!(wear(&rows).write(), None);

    let mut r = acme();
    r.wear = pending(false, true);
    let rows = all_rows(page(&studio_cans(72), &r));
    let s = wear(&rows);
    assert!(s.on && s.pending && !s.enabled);
    assert_eq!(
        s.line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm\u{2026}"))
    );

    let mut r = acme();
    r.bass = pending(-3, 2);
    let rows = all_rows(page(&studio_cans(72), &r));
    assert_eq!(slider(&rows).value, 2);
    assert_eq!(
        slider(&rows).line,
        WriteLine::Waiting(format!("Waiting for {NAME} to confirm -3\u{2026}"))
    );
}

// A write of the level is the level row's; the strip stays on its mode, and all is off.
#[test]
fn a_write_of_one_part_waits_on_its_own_row() {
    let mut r = acme();
    r.noise = pending(Mode::Nc(1), Mode::Nc(2));
    let rows = all_rows(page(&studio_cans(72), &r));
    assert_eq!(enabled(&rows), [false; 5]);
    let m = strip(&rows);
    assert!(m.block.buttons.iter().all(|b| !b.pending));
    let level = choice(&rows, "Level");
    assert!(level.options[0].pending && level.options[1].on);
    assert!(matches!(level.line, WriteLine::Waiting(_)));
}

#[test]
fn a_write_not_confirmed_offers_try_again() {
    let mut r = acme();
    r.noise = failed(Mode::Off, Mode::Nc(2));
    r.eq = failed(EqPreset::Off, EqPreset::Bright);
    r.wear = failed(false, true);
    r.bass = failed(-3, 2);
    let rows = all_rows(page(&studio_cans(72), &r));
    let m = strip(&rows);
    assert_eq!(
        m.block.status,
        ModeStatus::Line {
            text: format!("{NAME} did not confirm Off. Still on Noise cancelling."),
            failed: true
        }
    );
    assert_eq!(m.retry, Some(set_noise(Mode::Off)));
    let not_confirmed = |still: &str| WriteLine::NotConfirmed {
        text: format!("{NAME} did not confirm the change. Still {still}."),
    };
    let eq = choice(&rows, "EQ preset");
    assert_eq!(eq.line, not_confirmed("Bright"));
    assert_eq!(eq.retry, Some(Setting::EqPreset(EqPreset::Off)));
    assert_eq!(wear(&rows).line, not_confirmed("on"));
    assert_eq!(wear(&rows).retry, Some(Setting::PauseWhenTakenOff(false)));
    assert_eq!(slider(&rows).line, not_confirmed("+2"));
    assert_eq!(slider(&rows).retry, Some(set_bass(-3)));
    // While another write waits, "Try again" sends nothing.
    r.wear = pending(false, true);
    let rows = all_rows(page(&studio_cans(72), &r));
    assert_eq!(strip(&rows).retry, None);
    assert!(!strip(&rows).block.retry_enabled);
    assert_eq!(choice(&rows, "EQ preset").retry, None);
}

// Our rule A2: an old value is dated and never written over. The words are the approved "Values
// from" and "Mode from" lines with the approved footnotes.
#[test]
fn values_from_an_earlier_link_are_dated_and_off() {
    let mut r = acme();
    r.noise = stale(r.noise);
    r.eq = stale(r.eq);
    r.bass = stale(r.bass);
    r.wear = stale(r.wear);
    r.ldac = stale(r.ldac);
    let (gs, note) = groups(page(&studio_cans(72), &r));
    assert_eq!(
        note.as_deref(),
        Some("Values from 14:29. Changes are off until the headphones send current values.")
    );
    let rows: Vec<Row> = gs.into_iter().flat_map(|g| g.rows).collect();
    assert_eq!(enabled(&rows), [false; 5]);
    assert_eq!(
        strip(&rows).block.status,
        ModeStatus::Note("Mode from 14:29".to_owned())
    );
    assert!(wear(&rows).notes.is_empty(), "the footnote dates them all");

    // The link is lost: the last known values stay, dated, and off.
    let s = lost(studio_cans(72));
    let (gs, note) = groups(page(&s, &r));
    assert_eq!(
        note.as_deref(),
        Some("Values from 14:29. Changes are off while not connected.")
    );
    let rows: Vec<Row> = gs.into_iter().flat_map(|g| g.rows).collect();
    assert_eq!(enabled(&rows), [false; 5]);
    assert_eq!(
        strip(&rows).block.status_text(NAME),
        "Mode from 14:29 \u{b7} controls are off while disconnected"
    );
}

#[test]
fn one_old_value_among_current_ones_is_dated_on_its_row() {
    let mut r = acme();
    r.wear = stale(r.wear);
    let (gs, note) = groups(page(&studio_cans(72), &r));
    assert_eq!(
        note.as_deref(),
        Some("Changes are off until the headphones send current values.")
    );
    let rows: Vec<Row> = gs.into_iter().flat_map(|g| g.rows).collect();
    assert_eq!(wear(&rows).notes, ["Value from 14:29"]);
    assert!(!wear(&rows).enabled);
    assert!(choice(&rows, "EQ preset").enabled, "the others are current");
}

#[test]
fn a_row_without_a_value_says_why() {
    let name = NAME;
    for (error, line) in [
        (ReadError::NoReply, format!("{name} did not answer.")),
        (ReadError::NotReadYet, format!("{name} did not answer.")),
        (
            ReadError::ControlChannelBusy,
            "Another app is using the device's control channel.".to_owned(),
        ),
        (
            ReadError::InvalidValue {
                what: "wear",
                raw: 7,
            },
            format!("{name} sent a value Device Center could not read."),
        ),
        // derived-doc: design/mock/index.html, `ST_LINE.notreported`
        (
            ReadError::NotReported,
            "Your device does not report this.".to_owned(),
        ),
    ] {
        let mut r = acme();
        r.wear = Reading::Error(error);
        let rows = all_rows(page(&studio_cans(72), &r));
        assert_eq!(dash(&rows, "In-ear detection"), line);
        assert!(
            strip(&rows).block.buttons[0].enabled,
            "the others still work"
        );
    }
}

#[test]
fn nothing_read_is_one_group_of_reasons() {
    let r = Acme {
        noise: Reading::Error(ReadError::NoReply),
        eq: Reading::Error(ReadError::NoReply),
        bass: Reading::Error(ReadError::NoReply),
        wear: Reading::Error(ReadError::NoReply),
        ldac: Reading::Error(ReadError::NoReply),
    };
    let (gs, note) = groups(page(&studio_cans(72), &r));
    assert_eq!(gs.len(), 1);
    assert_eq!(
        (gs[0].title.as_str(), gs[0].rows.len()),
        (SETTINGS_GROUP, 5)
    );
    assert_eq!(note, None);

    let mut s = studio_cans(72);
    s.link = LinkState::NotConnected { last_seen: None };
    let (gs, note) = groups(page(&s, &r));
    assert_eq!(dash(&gs[0].rows, "EQ preset"), "Not connected");
    assert_eq!(
        note.as_deref(),
        Some("Changes are off while not connected.")
    );
}

#[test]
fn a_first_read_in_flight_is_a_skeleton() {
    let mut s = studio_cans(72);
    s.link = LinkState::Connecting;
    let mut r = acme();
    r.noise = Reading::Error(ReadError::NotReadYet);
    let Page::Loading { groups, note } = page(&s, &r) else {
        panic!("not loading");
    };
    assert_eq!(note, "Changes are off until the headphones answer.");
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].1[0], Skeleton::Strip(2));
    assert_eq!(
        groups[2].1[0],
        Skeleton::Row("In-ear detection".to_owned(), SWITCH_SKELETON)
    );
}

#[test]
fn a_value_this_app_does_not_know_selects_nothing() {
    let line = "Noise control: unrecognised value (0x02). No option is selected.";
    for noise in [
        live(Mode::Unknown(2)),
        Reading::Error(ReadError::InvalidValue {
            what: "noise",
            raw: 2,
        }),
    ] {
        let mut r = acme();
        r.noise = noise;
        let rows = all_rows(page(&studio_cans(72), &r));
        let m = strip(&rows);
        assert!(m.block.buttons.iter().all(|b| !b.on));
        assert_eq!(m.block.status, ModeStatus::Note(line.to_owned()));
    }
    let mut r = acme();
    r.eq = live(EqPreset::Mellow);
    let rows = all_rows(page(&studio_cans(72), &r));
    let eq = choice(&rows, "EQ preset");
    assert!(eq.enabled && eq.options.iter().all(|o| !o.on));
    assert_eq!(eq.notes, ["EQ preset: Mellow. No option is selected."]);
}

#[test]
fn an_unsupported_reading_gives_its_reason_as_a_sentence() {
    let mut r = acme();
    r.ldac = Reading::Unsupported {
        reason: "no LDAC on this model".to_owned(),
    };
    r.wear = Reading::Unsupported {
        reason: "never seen".to_owned(),
    };
    let rows = all_rows(page(&studio_cans(72), &r));
    assert_eq!(dash(&rows, "LDAC"), "No LDAC on this model.");
    assert!(
        !rows.iter().any(|r| matches!(r, Row::Switch(_))),
        "`has` leaves the row out"
    );
}

#[test]
fn a_refusal_is_said_on_the_row_it_was_for() {
    let s = studio_cans(72);
    let mut writes = Writes::new();
    writes.refuse(s.id, set_bass(3), ApiError::NotConnected);
    let rows = all_rows(page_with(&s, &acme(), &writes));
    assert_eq!(
        slider(&rows).line,
        WriteLine::Refused("The device is not connected; connect it and try again.".to_owned())
    );
    assert_eq!(slider(&rows).retry, None);
    assert_eq!(choice(&rows, "EQ preset").line, WriteLine::None);
    assert!(!strip(&rows).block.status_is_error());
}

// The newest event wins: a refusal is dropped when the next change is asked for, so one that is
// there came after the change that failed.
#[test]
fn a_refusal_is_said_in_every_state_of_its_row() {
    let s = studio_cans(72);
    let mut writes = Writes::new();
    writes.refuse(s.id, set_bass(3), ApiError::NotConnected);
    let refused =
        WriteLine::Refused("The device is not connected; connect it and try again.".to_owned());
    for state in [
        WriteState::NotConfirmed {
            requested: 4,
            last_confirmed: 2,
        },
        WriteState::Pending {
            requested: 4,
            last_confirmed: 2,
            since: at("2026-11-25T14:32:00Z"),
        },
    ] {
        let mut r = acme();
        r.bass = Reading::Value {
            value: state,
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        let told = all_rows(page_with(&s, &r, &writes));
        assert_eq!(slider(&told).line, refused);
        let untold = all_rows(page_with(&s, &r, &Writes::new()));
        assert_ne!(slider(&untold).line, refused);
    }
}

#[test]
fn a_gate_shows_the_value_and_the_reason() {
    let (s, r, writes, now) = (studio_cans(72), acme(), Writes::new(), now());
    let mut k = Kit::new(&s, &writes, &now);
    k.group("Controls");
    k.switch("In-ear detection", &r.wear, Setting::PauseWhenTakenOff)
        .sub("Pauses music")
        .read_only(Some("Not confirmed on this model."));
    k.switch("Again", &r.wear, Setting::PauseWhenTakenOff)
        .read_only(None::<String>);
    k.slider("Bass level", &r.bass, Range::new(-5, 5), signed, set_bass)
        .locked(Some("Turn on Dynamic bass to change the level."));
    let rows = all_rows(k.finish());
    assert_eq!(
        rows[0],
        Row::Value(Value {
            title: "In-ear detection".to_owned(),
            sub: Some("Not confirmed on this model.".to_owned()),
            value: Some("On".to_owned()),
        })
    );
    assert!(wear(&rows).enabled, "no reason, no gate");
    let bass = slider(&rows);
    assert_eq!(
        bass.sub.as_deref(),
        Some("Turn on Dynamic bass to change the level.")
    );
    assert_eq!((bass.enabled, bass.write(0)), (false, None));
}

#[test]
fn a_model_with_nothing_to_change_shows_values_only() {
    let (s, writes, now) = (studio_cans(72), Writes::new(), now());
    let mut k = Kit::new(&s, &writes, &now);
    rows(&mut k, &acme());
    k.values_only("Device Center only reads this model.");
    let (gs, note) = groups(k.finish());
    assert_eq!(
        note.as_deref(),
        Some("Device Center only reads this model.")
    );
    let rows: Vec<Row> = gs.into_iter().flat_map(|g| g.rows).collect();
    assert!(rows.iter().all(|r| matches!(r, Row::Value(_))));
}

#[test]
fn a_slider_steps_and_never_draws_a_value_it_cannot_hold() {
    let (s, writes, now) = (studio_cans(72), Writes::new(), now());
    let mut k = Kit::new(&s, &writes, &now);
    let set = |v: i32| Setting::EqPreset(EqPreset::Unknown(u8::try_from(v).unwrap()));
    let words = |v: &i32| format!("{v}%");
    k.slider("Fits", &live(40u8), Range::new(0, 100).step(20), words, set);
    k.slider("Outside", &live(120u8), Range::new(0, 100), words, set);
    let rows = all_rows(k.finish());
    let fits = slider(&rows);
    assert_eq!((fits.targets.len(), fits.position()), (6, 2));
    assert_eq!(fits.write(5), Some(set(100)));
    assert!(matches!(&rows[1], Row::Value(v) if v.value.as_deref() == Some("120%")));
}

// The names of the class: the approved lines say "the earbuds".
#[test]
fn earbuds_are_named_as_such() {
    let mut s = studio_cans(72);
    s.class = Some(DeviceClass::Earbuds);
    let (_, note) = groups(page(&s, &acme()));
    assert_eq!(note.as_deref(), Some(CONFIRMED_NOTE));
}

// Each stub is registered, and no device of the shared fixtures is taken by one.
#[test]
fn a_brand_answers_only_for_its_own_devices() {
    let now: Now = now();
    let s = studio_cans(72);
    assert!(!crate::view::brands::has_page(&s));
    assert_eq!(crate::view::brands::page(&s, &Writes::new(), &now), None);
}
