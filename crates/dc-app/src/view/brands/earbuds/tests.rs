//! The page of SOUNDPEATS, TRUEFREE and `EarFun` devices. The expected lines are the mock's (`design/mock/brands/earbuds.js`)
//! and the page kit's; what each model has is `docs/earbuds-id-audit.md`'s.

use dc_api::earbuds::{EarbudsSettingReading, Key, Press, Side, brand, class, model_by_name};
use dc_core::{DeviceId, LinkState, WriteState};

use super::*;
use crate::view::fixtures::{at, live_at, now};
use crate::view::kit::{Group as Drawn, Row};

fn live(choice: Choice) -> Reading<WriteState<Choice>> {
    Reading::Value {
        value: WriteState::Confirmed(choice),
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

/// A connected device whose settings are each the first of their values.
fn device(model: &str) -> DeviceSnapshot {
    let model = model_by_name(model).unwrap();
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([6; 16]),
        Some("Ridge Buds".to_owned()),
        Some(model.name),
        Some(class(model)),
    );
    s.brand = Some(brand(model));
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    s.earbuds = Some(EarbudsReadings {
        curve: None,
        cut_short: None,
        settings: model
            .offers()
            .map(|offer| EarbudsSettingReading {
                what: offer.what,
                reading: live(offer.values[0].0),
            })
            .collect(),
    });
    s
}

fn put(s: &mut DeviceSnapshot, what: What, reading: Reading<WriteState<Choice>>) {
    let all = s.earbuds.as_mut().unwrap();
    let one = all.settings.iter_mut().find(|x| x.what == what).unwrap();
    one.reading = reading;
}

fn drawn(s: &DeviceSnapshot) -> (Vec<Drawn>, Option<String>) {
    match page(s, &Writes::new(), &now()).expect("a page") {
        Page::Groups { groups, footnote } => (groups, footnote),
        other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("not groups: {other:?}"),
    }
}

fn row(s: &DeviceSnapshot, title: &str) -> Option<Row> {
    let rows = drawn(s).0.into_iter().flat_map(|g| g.rows);
    rows.into_iter().find(|r| match r {
        Row::Choice(c) => c.title == title,
        Row::Switch(c) => c.title == title,
        Row::Value(c) => c.title == title,
        Row::ModeStrip(_) => title == "Noise control",
        Row::Slider(_) | Row::Reason(_) => false,
    })
}

const fn key(side: Side, press: Press) -> What {
    What::Key(Key { side, press })
}

#[test]
fn an_h3_has_the_groups_of_the_mock() {
    let (groups, footnote) = drawn(&device("SOUNDPEATS H3"));
    let titles: Vec<_> = groups
        .iter()
        .map(|g| (g.title.as_str(), g.rows.len()))
        .collect();
    assert_eq!(
        titles,
        [
            ("Noise control", 3),
            ("Sound", 1),
            ("Controls", 1),
            ("Left earbud", 4),
            ("Right earbud", 4),
            ("Device", 1),
        ]
    );
    // Somebody has changed each of these on a real H3, so the kit's own line is all there is.
    assert_eq!(footnote.as_deref(), Some(CONFIRMED_NOTE));
}

#[test]
fn a_model_nobody_tried_says_so_once() {
    let (_, footnote) = drawn(&device("SOUNDPEATS POP Clip"));
    assert_eq!(
        footnote.unwrap(),
        "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this \
         model yet: game mode, movie mode, dynamic equalizer, gestures. They come from the maker's own app. A change \
         counts only when the earbuds confirm it."
    );
    let (_, footnote) = drawn(&device("EarFun Tune Pro"));
    assert!(
        footnote
            .unwrap()
            .contains("what the headphones last confirmed")
    );
}

#[test]
fn the_controls_ask_for_the_change_they_show() {
    let s = device("SOUNDPEATS H3");
    let Some(Row::ModeStrip(strip)) = row(&s, "Noise control") else {
        panic!("no strip");
    };
    let labels: Vec<_> = strip.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(labels, ["Off", "Transparency", "Noise Cancelling"]);
    assert_eq!(
        strip.write(1),
        Some(Setting::Earbuds(EarbudsSetting {
            what: What::Noise,
            choice: Choice::Transparency,
        }))
    );
    let Some(Row::Switch(touch)) = row(&s, "Touch controls") else {
        panic!("no switch");
    };
    assert!(touch.on);
    assert_eq!(
        touch.write(),
        Some(Setting::Earbuds(EarbudsSetting {
            what: What::Touch,
            choice: Choice::Off,
        }))
    );
    let Some(Row::Choice(hold)) = row(&s, "Left touch and hold") else {
        panic!("no choice");
    };
    assert_eq!(hold.options.len(), 9);
}

#[test]
fn what_cannot_be_changed_is_shown_with_the_reason() {
    let mut s = device("SOUNDPEATS H3");
    let Some(Row::Value(two)) = row(&s, "Two devices at once") else {
        panic!("no value");
    };
    assert!(
        two.sub
            .unwrap()
            .starts_with("Only shown: a change drops the connection")
    );
    // a value this app does not know, which it could not set again
    put(&mut s, What::GameMode, live(Choice::Unknown(7)));
    let Some(Row::Choice(game)) = row(&s, "Game mode") else {
        panic!("no choice");
    };
    assert!(!game.enabled);
    assert!(game.options.iter().all(|o| !o.on));
    put(&mut s, What::Noise, live(Choice::Unknown(7)));
    let Some(Row::ModeStrip(strip)) = row(&s, "Noise control") else {
        panic!("no strip");
    };
    assert_eq!(strip.write(0), None);
}

// provenance: docs/earbuds-id-audit.md, "Beats": 2 is on in both readings, and they disagree on off.
#[test]
fn in_ear_detection_of_beats_is_on_or_not_known() {
    let mut s = device("Beats Fit Pro");
    let unknown = |raw| words(Choice::Unknown(raw));
    for (heard, shown) in [
        (Choice::On, "On".to_owned()),
        (Choice::Unknown(0), unknown(0)),
        (Choice::Unknown(1), unknown(1)),
    ] {
        put(&mut s, What::InEar, live(heard));
        let Some(Row::Value(ear)) = row(&s, "In-ear detection") else {
            panic!("no value");
        };
        assert_eq!(ear.value, Some(shown));
        assert!(ear.sub.unwrap().starts_with("It is not certain"));
    }
}

#[test]
fn a_gesture_the_earbuds_leave_out_has_no_row() {
    let mut s = device("SOUNDPEATS H3");
    let not_there = key(Side::Left, Press::Triple);
    put(&mut s, not_there, Reading::Error(ReadError::NotReported));
    assert_eq!(row(&s, "Left triple tap"), None);
    assert!(row(&s, "Left double tap").is_some());
}

#[test]
fn every_noise_control_of_a_model_is_on_its_strip() {
    for model in dc_api::earbuds::models() {
        let Some(offer) = model.offer(What::Noise) else {
            continue;
        };
        // 1MORE's and Baseus' have strengths or places too, more than a strip holds: a list, with the same words.
        let strip = segments(offer).len() == offer.values.len() && offer.values.len() <= 5;
        // The strip has words for two levels, not for a third.
        let list = [Choice::Mild, Choice::Indoor, Choice::Level(3)]
            .iter()
            .any(|c| offer.byte(*c).is_some());
        assert_eq!(strip, !list, "{}", model.name);
    }
}

#[test]
fn a_device_without_settings_and_another_brand_have_no_page() {
    let mut s = device("SOUNDPEATS H3");
    s.settings = SettingsSupport::ReadingsOnly;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
    s.settings = SettingsSupport::CliOnly;
    s.earbuds = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

#[test]
fn five_modes_have_a_short_word_for_transparency_and_four_the_whole() {
    let short = |name: &str| {
        let segments = segments(model_by_name(name).unwrap().offer(What::Noise).unwrap());
        let one = segments.into_iter().find(|s| s.label == "Transparency");
        one.unwrap().short
    };
    assert_eq!(short("QCY H3 Pro"), Some("Transp."));
    assert_eq!(short("TOZO AeroSound3"), Some("Transparency"));
}

// `jbl-airoha`: the words and the order of the mock's strip, and JBL's own word in the note.
#[test]
fn a_jbl_with_airohas_chip_has_jbls_words() {
    let s = device("JBL Live Buds 3");
    let Some(Row::ModeStrip(strip)) = row(&s, "Noise control") else {
        panic!("no strip");
    };
    let labels: Vec<_> = strip.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(
        labels,
        ["Off", "TalkThru", "Ambient Aware", "Noise Cancelling"]
    );
    let (_, note) = drawn(&s);
    assert!(
        note.unwrap()
            .contains("spatial audio, VoiceAware, voice prompts")
    );
}
