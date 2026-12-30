//! The AirPods and Beats page, state by state. Every expected text is the mock's
//! (design/mock/brands/airpods.js and `pageKit`), and which model has what is
//! `docs/airpods-id-audit.md` "Models"; the rest is our rules A1, A5 and A10.

use dc_api::airpods::{AIRPODS_MODELS, OneWaySent};
use dc_core::{Brand, DeviceId, Freshness, LinkState, Timestamp, WriteState};

use super::*;
use crate::view::device::{settings_in_app, settings_notice};
use crate::view::fixtures::{at, live_at, now};
use crate::view::kit::{CONFIRMED_NOTE, CONFIRMED_NOTE_HEADPHONES, Group, ModeStrip, Row, Value};
use crate::view::labels::ModeStatus;

const NAME: &str = "Studio Pods";

fn live<T>(value: T) -> Reading<T> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn on(mode: NoiseMode) -> Reading<WriteState<NoiseMode>> {
    live(WriteState::Confirmed(mode))
}

/// The reading of a setting read at connect, or `Unsupported` on a model without it.
fn tune(m: &AirpodsModel, kind: TuneKind, value: Tune) -> Reading<WriteState<Tune>> {
    if m.has(kind) {
        Reading::Value {
            value: WriteState::Confirmed(value),
            freshness: Freshness::Snapshot {
                read_at: at("2026-11-25T14:00:00Z"),
            },
        }
    } else {
        Reading::Unsupported {
            reason: "not on this model".to_owned(),
        }
    }
}

/// A connected `model` with both earbuds worn and noise cancelling on, as far as it reports them.
fn device(model: &str) -> DeviceSnapshot {
    let m = AIRPODS_MODELS.iter().find(|m| m.name == model).unwrap();
    let class = match m.body {
        dc_api::airpods::Body::Headphones => DeviceClass::Headphones,
        dc_api::airpods::Body::Earbuds => DeviceClass::Earbuds,
        dc_api::airpods::Body::Neckband => DeviceClass::Other,
    };
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([9; 16]),
        Some(NAME.to_owned()),
        Some(m.name),
        Some(class),
    );
    s.brand = Some(Brand::Apple);
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    let no = || "not on this model".to_owned();
    s.airpods = Some(AirpodsReadings {
        link: None,
        noise_control: if m.noise_control.is_some() {
            on(NoiseMode::NoiseCancelling)
        } else {
            Reading::Unsupported {
                reason: if m.unread_noise_control() {
                    format!(
                        "how {} reports and changes its noise control is not confirmed",
                        m.name
                    )
                } else {
                    no()
                },
            }
        },
        conversational_awareness: tune(
            m,
            TuneKind::ConversationalAwareness,
            Tune::ConversationalAwareness(true),
        ),
        one_bud_noise_cancelling: tune(
            m,
            TuneKind::OneBudNoiseCancelling,
            Tune::OneBudNoiseCancelling(false),
        ),
        press_speed: tune(
            m,
            TuneKind::PressSpeed,
            Tune::PressSpeed(PressSpeed::Default),
        ),
        press_and_hold: m.cycle_modes(),
        ear_detection_switch: m.has_one_way(OneWayKind::EarDetection),
        sent: Vec::new(),
        ear_detection: if m.ear_detection {
            live([Placement::InEar, Placement::InEar])
        } else {
            Reading::Unsupported { reason: no() }
        },
        personalized_volume: tune(
            m,
            TuneKind::PersonalizedVolume,
            Tune::PersonalizedVolume(true),
        ),
        volume_swipe: tune(m, TuneKind::VolumeSwipe, Tune::VolumeSwipe(true)),
        volume_swipe_length: tune(
            m,
            TuneKind::VolumeSwipeLength,
            Tune::VolumeSwipeLength(SwipeLength::Default),
        ),
    });
    s
}

fn noise(s: &mut DeviceSnapshot, reading: Reading<WriteState<NoiseMode>>) {
    s.airpods.as_mut().unwrap().noise_control = reading;
}

fn groups(s: &DeviceSnapshot) -> (Vec<Group>, String) {
    match page(s, &Writes::new(), &now()) {
        Some(Page::Groups { groups, footnote }) => (groups, footnote.unwrap_or_default()),
        other => panic!("not groups: {other:?}"),
    }
}

fn rows(s: &DeviceSnapshot) -> Vec<Row> {
    groups(s).0.into_iter().flat_map(|g| g.rows).collect()
}

fn strip(rows: &[Row]) -> &ModeStrip {
    match rows.first() {
        Some(Row::ModeStrip(m)) => m,
        other => panic!("not a strip: {other:?}"),
    }
}

fn labels(m: &ModeStrip) -> Vec<&'static str> {
    m.block.buttons.iter().map(|b| b.label).collect()
}

fn reasons(rows: &[Row]) -> Vec<&str> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Reason(text) => Some(text.as_str()),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_) => None,
        })
        .collect()
}

fn value(title: &str, sub: Option<&str>, value: Option<&str>) -> Row {
    Row::Value(Value {
        title: title.to_owned(),
        sub: sub.map(str::to_owned),
        value: value.map(str::to_owned),
    })
}

fn set(mode: NoiseMode) -> Setting {
    Setting::Airpods(AirpodsSetting::NoiseControl(mode))
}

// `airpods`
#[test]
fn a_pro_2_offers_two_modes_and_says_why_not_the_others() {
    let s = device("AirPods Pro 2nd Gen");
    let (groups, note) = groups(&s);
    assert_eq!(
        groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(),
        ["Noise control", "Settings", "Controls"]
    );
    assert_eq!(note, CONFIRMED_NOTE);
    let m = strip(&groups[0].rows);
    assert_eq!(labels(m), ["Transparency", "Noise Cancelling"]);
    assert_eq!(m.write(0), Some(set(NoiseMode::Transparency)));
    assert_eq!(m.write(1), None, "the one that is on");
    assert_eq!(reasons(&groups[0].rows), [NO_OFF, NO_ADAPTIVE]);
    assert_eq!(
        groups[2].rows,
        [value("Ear detection", None, Some("Both in the ear"))]
    );
}

// `airpods-max`
#[test]
fn a_model_with_a_free_off_offers_it_without_a_reason() {
    for model in ["AirPods Max", "Beats Studio Pro"] {
        let s = device(model);
        let (groups, note) = groups(&s);
        // The Max have press speed too; the Studio Pro has noise control only.
        let count = if model == "AirPods Max" { 2 } else { 1 };
        assert_eq!(groups.len(), count, "{model}");
        let m = strip(&groups[0].rows);
        assert_eq!(labels(m), ["Off", "Transparency", "Noise Cancelling"]);
        assert_eq!(m.write(0), Some(set(NoiseMode::Off)));
        assert!(reasons(&groups[0].rows).is_empty(), "{model}");
        assert_eq!(note, CONFIRMED_NOTE_HEADPHONES);
    }
    let anc = rows(&device("AirPods 4th Gen with ANC"));
    assert_eq!(strip(&anc).block.buttons.len(), 3);
    assert_eq!(reasons(&anc), [NO_ADAPTIVE]);
}

// `airpods-adaptive`, `airpods-off`: the mode is said, and none is selected.
#[test]
fn a_mode_that_cannot_be_chosen_is_shown_and_selects_nothing() {
    for (mode, word) in [(NoiseMode::Adaptive, "Adaptive"), (NoiseMode::Off, "Off")] {
        let mut s = device("AirPods Pro 2nd Gen");
        noise(&mut s, on(mode));
        let rows = rows(&s);
        let m = strip(&rows);
        assert!(m.block.buttons.iter().all(|b| !b.on && b.enabled));
        assert_eq!(
            m.block.status,
            ModeStatus::Note(format!("Noise control: {word}. No option is selected."))
        );
    }
}

// `airpods-wait`, `airpods-failed` (rule A5)
#[test]
fn a_change_waits_and_then_offers_to_try_again() {
    let mut s = device("AirPods Pro 2nd Gen");
    noise(
        &mut s,
        live(WriteState::Pending {
            requested: NoiseMode::Transparency,
            last_confirmed: NoiseMode::NoiseCancelling,
            since: Timestamp::from_millis(0),
        }),
    );
    let waiting = rows(&s);
    let m = strip(&waiting);
    assert!(m.block.buttons[0].pending && m.block.buttons[1].on);
    assert_eq!((m.write(0), m.write(1)), (None, None));
    assert_eq!(
        m.block.status,
        ModeStatus::Line {
            text: format!("Waiting for {NAME} to confirm Transparency\u{2026}"),
            failed: false
        }
    );

    noise(
        &mut s,
        live(WriteState::NotConfirmed {
            requested: NoiseMode::Transparency,
            last_confirmed: NoiseMode::NoiseCancelling,
        }),
    );
    let failed = rows(&s);
    let m = strip(&failed);
    assert_eq!(m.retry, Some(set(NoiseMode::Transparency)));
    assert_eq!(
        m.block.status,
        ModeStatus::Line {
            text: format!("{NAME} did not confirm Transparency. Still on Noise cancelling."),
            failed: true
        }
    );
}

// `airpods-noanswer`
#[test]
fn without_a_mode_the_row_says_why_and_nothing_about_choosing_one() {
    let mut s = device("AirPods Pro 2nd Gen");
    noise(&mut s, Reading::Error(ReadError::NoReply));
    let rows = rows(&s);
    assert_eq!(
        rows[0],
        value("Noise control", Some("Studio Pods did not answer."), None)
    );
    assert_eq!(reasons(&rows), [] as [&str; 0]);
}

// `airpods-reading`
#[test]
fn the_first_read_is_a_skeleton() {
    let mut s = device("AirPods Pro 2nd Gen");
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:31:59Z"),
    };
    noise(&mut s, Reading::Error(ReadError::NotReadYet));
    assert!(matches!(
        page(&s, &Writes::new(), &now()),
        Some(Page::Loading { .. })
    ));
}

// `airpods-ear`: the earbuds owe no report until one moves, so "did not answer" would be false.
#[test]
fn ear_detection_before_the_first_report_says_when_it_comes() {
    let mut s = device("AirPods Pro 2nd Gen");
    s.airpods.as_mut().unwrap().ear_detection = Reading::Error(ReadError::NotReadYet);
    let line = "The earbuds report this when one is put in or taken out.";
    assert!(rows(&s).contains(&value("Ear detection", Some(line), None)));
}

#[test]
fn the_earbuds_are_never_named_by_side() {
    for (placements, text) in [
        ([Placement::InEar, Placement::InEar], "Both in the ear"),
        (
            [Placement::InEar, Placement::OutOfEar],
            "One in the ear, one out of the ear",
        ),
        (
            [Placement::InEar, Placement::InCase],
            "One in the ear, one in the case",
        ),
        (
            [Placement::NotConnected, Placement::NotConnected],
            "Both not connected",
        ),
    ] {
        assert_eq!(worn(placements), text);
    }
}

// `airpods-stale` (rule A2): values with their time, and nothing can be changed.
#[test]
fn after_a_lost_link_the_values_are_dated_and_off() {
    let mut s = device("AirPods Pro 2nd Gen");
    let since = at("2026-11-25T14:29:00Z");
    s.link = LinkState::Lost { at: since };
    noise(
        &mut s,
        Reading::Value {
            value: WriteState::Confirmed(NoiseMode::NoiseCancelling),
            freshness: Freshness::Stale { since },
        },
    );
    s.airpods.as_mut().unwrap().ear_detection = Reading::Value {
        value: [Placement::InEar, Placement::InEar],
        freshness: Freshness::Stale { since },
    };
    let a = s.airpods.as_mut().unwrap();
    for reading in [
        &mut a.conversational_awareness,
        &mut a.one_bud_noise_cancelling,
        &mut a.press_speed,
        &mut a.personalized_volume,
        &mut a.volume_swipe,
        &mut a.volume_swipe_length,
    ] {
        let value = reading.value().cloned().unwrap();
        *reading = Reading::Value {
            value,
            freshness: Freshness::Stale { since },
        };
    }
    let (groups, note) = groups(&s);
    let m = strip(&groups[0].rows);
    assert_eq!((m.write(0), m.write(1)), (None, None));
    assert_eq!(
        note,
        "Values from 14:29. Changes are off while not connected."
    );
}

// `airpods-values`, `airpods-battery`
#[test]
fn a_model_with_nothing_to_change_shows_its_battery_only() {
    let (nothing, note) = groups(&device("Beats Solo 4"));
    assert_eq!((nothing, note.as_str()), (Vec::new(), BATTERY_ONLY));
    assert!(sends(&device("Beats Solo 4"), &Writes::new(), &now()).is_none());
}

// `airpods-unread`: the reason is dc-api's (`AirpodsReadings::for_model`).
#[test]
fn a_model_whose_noise_control_is_not_read_says_so() {
    for model in [
        "Beats Studio Buds",
        "Beats Solo Pro",
        "Beats Studio 3",
        "Beats 360",
    ] {
        let line = format!("How {model} reports and changes its noise control is not confirmed.");
        let s = device(model);
        assert_eq!(
            rows(&s),
            [value("Noise control", Some(&line), None)],
            "{model}"
        );
        assert_eq!(groups(&s).1, BATTERY_ONLY);
    }
}

// Rule A10: every model of the table has its page, whatever the link, and offers only what the
// session takes.
#[test]
fn every_model_has_the_page_in_place_of_the_notice() {
    for model in AIRPODS_MODELS {
        let mut s = device(model.name);
        s.settings = dc_api::SettingsSupport::CliOnly;
        assert!(settings_in_app(&s), "{}", model.name);
        assert_eq!(settings_notice(&s), None, "{}", model.name);
        let offered: Vec<Setting> = rows(&s)
            .iter()
            .filter_map(|r| match r {
                Row::ModeStrip(m) => Some(m.targets.clone()),
                Row::Choice(_)
                | Row::Switch(_)
                | Row::Slider(_)
                | Row::Value(_)
                | Row::Reason(_) => None,
            })
            .flatten()
            .collect();
        let taken = dc_api::airpods::settable_modes(model);
        assert_eq!(offered.len(), taken.len(), "{}", model.name);
        assert!(taken.iter().all(|m| offered.contains(&set(*m))));
        s.link = LinkState::NotConnected { last_seen: None };
        assert!(settings_in_app(&s), "{} not connected", model.name);
    }
}

// `airpods`: the volume settings, each only on the models two sources name, and the note that says what
// a change does before anything is chosen.
#[test]
fn the_volume_settings_are_drawn_on_the_models_that_have_them() {
    let group = |model: &str| {
        let s = device(model);
        groups(&s).0.into_iter().find(|g| g.title == "Settings")
    };
    for model in ["Beats Studio Pro", "Beats Flex"] {
        assert!(group(model).is_none(), "{model}");
    }
    let pro = group("AirPods Pro 2nd Gen").unwrap();
    assert_eq!(pro.note.as_deref(), Some(DATED_NOTE));
    assert_eq!(pro.rows.len(), 6);
    let anc = group("AirPods 4th Gen with ANC").unwrap();
    let [_, _, Row::Switch(personal), Row::Choice(_)] = anc.rows.as_slice() else {
        panic!("{:?}", anc.rows);
    };
    assert_eq!(personal.title, "Personalized volume");
    assert!(personal.on && personal.enabled);
    assert_eq!(
        personal.target,
        Setting::Airpods(AirpodsSetting::Tune(Tune::PersonalizedVolume(false)))
    );
}

// `airpods-volume-failed` (rule A5)
#[test]
fn a_volume_setting_not_confirmed_stays_on_what_was_reported() {
    let mut s = device("AirPods Pro 2nd Gen");
    s.airpods.as_mut().unwrap().personalized_volume = live(WriteState::NotConfirmed {
        requested: Tune::PersonalizedVolume(false),
        last_confirmed: Tune::PersonalizedVolume(true),
    });
    let rows = rows(&s);
    let found = rows.iter().find_map(|r| match r {
        Row::Switch(sw) if sw.title == "Personalized volume" => Some(sw),
        Row::Switch(_)
        | Row::ModeStrip(_)
        | Row::Choice(_)
        | Row::Slider(_)
        | Row::Value(_)
        | Row::Reason(_) => None,
    });
    let sw = found.unwrap();
    assert!(sw.on);
    assert_eq!(
        sw.retry,
        Some(Setting::Airpods(AirpodsSetting::Tune(
            Tune::PersonalizedVolume(false)
        )))
    );
}

// `airpods-volume-unreported`: a setting the earbuds did not say is not offered.
#[test]
fn a_setting_the_earbuds_did_not_report_has_no_row() {
    let mut s = device("AirPods Pro 2nd Gen");
    let a = s.airpods.as_mut().unwrap();
    a.press_speed = Reading::Error(ReadError::NoReply);
    a.one_bud_noise_cancelling = Reading::Error(ReadError::NotReadYet);
    let settings = groups(&s).0.into_iter().find(|g| g.title == "Settings");
    assert_eq!(settings.unwrap().rows.len(), 4);
}

// `airpods-send`: what is only sent is never marked as the earbuds' setting.
#[test]
fn what_cannot_be_confirmed_is_sent_and_warned_about_first() {
    let s = device("AirPods Pro 2nd Gen");
    let page = sends(&s, &Writes::new(), &now()).unwrap();
    let [cycle, ear] = page.rows.as_slice() else {
        panic!("{:?}", page.rows);
    };
    // No Off on this model: four choices of two or three of its modes.
    assert_eq!(
        cycle
            .values
            .iter()
            .map(|v| v.0.as_str())
            .collect::<Vec<_>>(),
        [
            "Transparency + Noise cancelling",
            "Transparency + Adaptive",
            "Noise cancelling + Adaptive",
            "Transparency + Noise cancelling + Adaptive",
        ]
    );
    assert_eq!(
        ear.sub,
        "Off: music won't pause when you take an earbud out."
    );
    assert_eq!((ear.waits, ear.line.clone()), (None, UnreadLine::None));
    assert!(ear.enabled);
}

#[test]
fn what_was_sent_says_when_and_that_nobody_knows_more() {
    let mut s = device("AirPods Pro 2nd Gen");
    let what = OneWay::EarDetection(false);
    s.airpods.as_mut().unwrap().sent = vec![OneWaySent {
        what,
        at: at("2026-11-25T14:32:00Z"),
    }];
    let page = sends(&s, &Writes::new(), &now()).unwrap();
    let UnreadLine::Sent(line) = &page.rows[1].line else {
        panic!("{:?}", page.rows[1].line);
    };
    assert!(
        line.ends_with("Off. The earbuds can't confirm it."),
        "{line}"
    );
    assert_eq!(page.rows[0].line, UnreadLine::None);
}

#[test]
fn another_brand_has_no_page_here() {
    let s = crate::view::fixtures::studio_cans(72);
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

// derived-doc: design/mock/brands/airpods.js scene airpods-mac-stopped; the reason is dc-api's.
#[test]
fn a_link_given_up_says_why_and_offers_both_buttons() {
    let mut s = device("AirPods Pro 2nd Gen");
    assert_eq!(own_link(&s), None);
    let why =
        "The link closed twice in a row, so Device Center stopped opening it. Connect tries again.";
    s.airpods.as_mut().unwrap().link = Some(AppleLink::Stopped(why.to_owned()));
    let own = own_link(&s).unwrap();
    assert!(own.text.ends_with(why), "{}", own.text);
    assert!(own.connect && own.turn_off);
    let page = page(&s, &Writes::new(), &now()).unwrap();
    assert!(matches!(page, Page::Groups { groups, .. } if groups.is_empty()));
    assert!(sends(&s, &Writes::new(), &now()).is_none());
    // Not while the earbuds are away: there is nothing to connect to.
    s.link = LinkState::NotConnected { last_seen: None };
    assert_eq!(own_link(&s), None);
}
