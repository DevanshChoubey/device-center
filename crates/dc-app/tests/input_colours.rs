//! The page of the colour of each key.
//!
//! derived-doc: the texts are the mock's (design/mock/key-colours.js, scenes `in-colours*`). What the keyboard says is made up. The service is a fake
//! one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::ApiError;
use dc_api::input_devices::{
    Colour, InputState, KeyColours, KeyPosition, Painted, ZoneLook, Zones,
};
use dc_app::route::{InputSub, Route};
use dc_app::view::input::key_colours::PaintAsk;
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const fn rgb(r: u8, g: u8, b: u8) -> Colour {
    Colour { r, g, b }
}

const BLUE: Colour = rgb(0x2F, 0x6B, 0xFF);
/// The same red, as a light has it: it keeps a hue and a saturation.
const LIT: Colour = rgb(0xFF, 0x3A, 0x30);
const Q: KeyPosition = KeyPosition(0);
const W: KeyPosition = KeyPosition(1);
const WASD: [KeyPosition; 4] = [W, KeyPosition(10), KeyPosition(11), KeyPosition(12)];

/// What the keyboard says: all blue, but these; `kept` when something was changed here before.
fn says(red: &[KeyPosition], kept: bool) -> KeyColours {
    let keys = coloured().keys.unwrap();
    let all: Vec<_> = keys.physical().map(|o| o.position).collect();
    let now = |k: &KeyPosition| (*k, if red.contains(k) { LIT } else { BLUE });
    KeyColours {
        keys: all.iter().map(now).collect(),
        shown: Some(true),
        originals: if kept {
            all.iter().map(|k| (*k, BLUE)).collect()
        } else {
            Vec::new()
        },
        other_effect: false,
        brightness: None,
        original_brightness: None,
        most_brightness: None,
        zones: Zones::default(),
        read_at: at("14:30"),
        current: true,
    }
}

const GREEN: Colour = rgb(0, 0xFF, 0);

/// Two zones: the first with an effect and another in turn, the second, W, A, S and D, in one colour.
fn zoned() -> KeyColours {
    let mut now = says(&[], true);
    let zone = |k: &KeyPosition| u8::from(WASD.contains(k));
    now.zones.keys = now.keys.iter().map(|(k, _)| (*k, zone(k))).collect();
    let look = |effect, colour| ZoneLook {
        effect,
        colour,
        speed: 127,
    };
    now.zones.looks = vec![(look(4, BLUE), 1), (look(1, GREEN), 0)];
    now.zones.changed = true;
    now
}

#[test]
fn keys_go_to_a_zone_and_a_zone_gets_an_effect() {
    let (mut rig, fake) = open(&zoned());
    shows(
        "zones",
        &rig,
        &[
            "Zones",
            "Zone 1: All colours",
            "Zone 2: One colour",
            "4 keys in it.",
            "The keyboard shows something else",
        ],
    );
    assert!(has(&rig, "Another effect takes turns with it"));
    rig.click("W A S D");
    rig.click("Zone 1");
    assert_eq!(paints(&fake), vec![PaintAsk::Zone(WASD.to_vec(), 0)]);
    assert!(has(&rig, "Waiting for Keychron Q1 to confirm the zones"));
    let end = Ok(Painted::Confirmed);
    ends(&mut rig, &fake, end.clone(), zoned());
    fake.0.lock().unwrap().paint_ends = None;
    // Each zone has the same chips; those of zone 2 come last.
    rig.click_last("Breathing");
    let look = ZoneLook {
        effect: 2,
        colour: GREEN,
        speed: 127,
    };
    assert_eq!(paints(&fake).last(), Some(&PaintAsk::Look(1, look)));
    ends(&mut rig, &fake, end.clone(), zoned());
    fake.0.lock().unwrap().paint_ends = None;
    rig.click("Show them");
    assert_eq!(paints(&fake).last(), Some(&PaintAsk::ShowZones));
    ends(&mut rig, &fake, end, zoned());
    fake.0.lock().unwrap().paint_ends = None;
    rig.click("Put the zones back");
    assert_eq!(paints(&fake).last(), Some(&PaintAsk::ZonesBack));
    // A keyboard without zones has none of this.
    let (rig, _) = open(&says(&[], false));
    hides("no zones", &rig, &["Zones", "Put the chosen keys in"]);
}

fn hidden(red: &[KeyPosition]) -> KeyColours {
    let mut now = says(red, true);
    now.shown = Some(false);
    now
}

fn shown_here(red: &[KeyPosition]) -> KeyColours {
    let mut now = says(red, true);
    now.other_effect = true;
    now
}

fn open_in(now: &KeyColours, theme: ThemeMode) -> (Rig, Fake) {
    let s = coloured();
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().colours = Some(now.clone());
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, InputSub::Colours));
    rig.advance_ms(100);
    (rig, fake)
}

fn open(now: &KeyColours) -> (Rig, Fake) {
    open_in(now, ThemeMode::Dark)
}

fn has(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

fn paints(fake: &Fake) -> Vec<PaintAsk> {
    fake.0.lock().unwrap().paints.clone()
}

/// The keyboard answers so, and has this afterwards.
fn ends(rig: &mut Rig, fake: &Fake, end: Result<Painted, ApiError>, now: KeyColours) {
    let mut state = fake.0.lock().unwrap();
    state.paint_ends = Some(end);
    state.colours = Some(now);
    drop(state);
    rig.advance_ms(100);
}

#[test]
fn the_page_is_there_once_the_keyboard_said_its_colours() {
    let device = |now: Option<KeyColours>| {
        let fake = Fake::with(vec![coloured()]);
        let mut state = fake.0.lock().unwrap();
        (state.colours, state.read_ends) = (now, Some(Ok(())));
        drop(state);
        let mut rig = home(&fake, ThemeMode::Dark);
        rig.resize(1140.0, 1700.0, 1.0);
        rig.go(Route::Device(coloured().peripheral.id));
        rig.advance_ms(100);
        (rig, fake)
    };
    let (rig, fake) = device(None);
    hides("not said", &rig, &["Colour of each key"]);
    assert_eq!(fake.0.lock().unwrap().colour_reads, 1);
    let (mut rig, _) = device(Some(says(&WASD, true)));
    shows(
        "said",
        &rig,
        &["Colours", "Colour of each key", "4 changed"],
    );
    rig.click("Colour of each key");
    let page = Route::Input(coloured().peripheral.id, InputSub::Colours);
    assert_eq!(rig.route(), page);
}

#[test]
fn another_keyboard_is_not_asked() {
    let fake = Fake::with(vec![q2he()]);
    fake.0.lock().unwrap().read_ends = Some(Ok(()));
    let mut rig = home(&fake, ThemeMode::Dark);
    rig.go(Route::Device(q2he().peripheral.id));
    rig.advance_ms(200);
    assert_eq!(fake.0.lock().unwrap().colour_reads, 0);
}

#[test]
fn colours_are_sent_only_with_save_and_all_at_once() {
    let (mut rig, fake) = open(&says(&[], false));
    shows("start", &rig, &["Has now: blue", "Not changed here."]);
    hides("start", &rig, &["Save", "Cancel"]);
    rig.click("W A S D");
    rig.click("Colour: Red");
    shows("chosen", &rig, &["Chosen: red", "Save", "Cancel"]);
    assert!(has(
        &rig,
        "Not sent yet: 4 keys. The keyboard stores them all at once when you save."
    ));
    shows("their originals", &rig, &["Their originals are blue."]);
    assert_eq!(paints(&fake), vec![]);

    rig.click("Save");
    let reds = WASD.map(|k| (k, LIT)).to_vec();
    assert_eq!(paints(&fake), vec![PaintAsk::Keys(reds)]);
    assert!(has(&rig, "Sent, not confirmed yet."));
    assert!(has(
        &rig,
        "Waiting for Keychron Q1 to confirm 4 keys\u{2026}"
    ));
    // Nothing more is sent while it waits.
    rig.click("Save");
    rig.click("Colour: Green");
    assert_eq!(paints(&fake).len(), 1);

    ends(&mut rig, &fake, Ok(Painted::Confirmed), says(&WASD, true));
    shows("set", &rig, &["Has now: red", "4 changed"]);
    hides("set", &rig, &["Save"]);
}

#[test]
fn cancel_forgets_what_is_chosen_and_sends_nothing() {
    let (mut rig, fake) = open(&says(&[], false));
    rig.click("Colour: Red");
    rig.click("Cancel");
    shows("cancelled", &rig, &["Has now: blue"]);
    hides("cancelled", &rig, &["Save"]);
    // A key that is given what it has already is not sent.
    rig.click("Colour: Red");
    rig.click("Put the original back");
    hides("the same", &rig, &["Save"]);
    assert_eq!(paints(&fake), vec![]);
}

#[test]
fn a_difference_names_its_key_and_the_choice_stays() {
    let (mut rig, fake) = open(&says(&[], false));
    rig.click("W A S D");
    rig.click("Colour: Red");
    rig.click("Save");
    let end = Ok(Painted::NotConfirmed(vec![W]));
    ends(&mut rig, &fake, end, says(&[], true));
    assert!(has(
        &rig,
        "Keychron Q1 did not take the colour of W, and none was stored."
    ));
    shows("failed", &rig, &["Chosen: red", "Save"]);
    rig.click("Try again");
    assert_eq!(paints(&fake).len(), 2);
}

#[test]
fn a_refusal_says_why() {
    let (mut rig, fake) = open(&says(&[], false));
    rig.click("Colour: Red");
    rig.click("Save");
    let reason = "the old colours could not be written to the disk, so nothing was changed";
    let end = Err(ApiError::Refused { reason });
    ends(&mut rig, &fake, end, says(&[], false));
    assert!(has(&rig, "ld colours could not be written to the disk"));
    shows("refused", &rig, &["Chosen: red"]);
}

#[test]
fn every_key_gets_its_own_original_back() {
    let mut now = says(&WASD, true);
    // Q was green before.
    let green = rgb(0, 0xFF, 0);
    now.originals.iter_mut().find(|k| k.0 == Q).unwrap().1 = green;
    let (mut rig, fake) = open(&now);
    rig.click("All keys");
    shows("all", &rig, &["These keys have different colours"]);
    rig.click("Put the originals back");
    rig.click("Save");
    let mut asked: Vec<_> = WASD.map(|k| (k, BLUE)).to_vec();
    asked.insert(0, (Q, green));
    assert_eq!(paints(&fake), vec![PaintAsk::Keys(asked)]);
}

#[test]
fn the_effect_is_chosen_only_by_its_own_button_and_goes_back() {
    let (mut rig, fake) = open(&hidden(&WASD));
    shows("hidden", &rig, &["The keyboard shows something else"]);
    rig.click("Show them");
    assert_eq!(paints(&fake), vec![PaintAsk::Show]);
    assert!(has(&rig, "Waiting for Keychron Q1 to confirm the effect"));
    let end = Ok(Painted::NotConfirmed(Vec::new()));
    ends(&mut rig, &fake, end, hidden(&WASD));
    assert!(has(&rig, "Keychron Q1 did not confirm the effect."));
    shows("bad", &rig, &["The keyboard shows something else"]);

    fake.0.lock().unwrap().paint_ends = None;
    rig.click("Try again");
    let end = Ok(Painted::Confirmed);
    ends(&mut rig, &fake, end, shown_here(&WASD));
    shows("shown", &rig, &["The keyboard shows these colours"]);
    hides("shown", &rig, &["Show them"]);
    fake.0.lock().unwrap().paint_ends = None;
    rig.click("Put the old effect back");
    assert_eq!(paints(&fake).last(), Some(&PaintAsk::OldEffect));
    // It was this one before already: nothing to put back.
    let (rig, _) = open(&says(&WASD, true));
    hides("always", &rig, &["Show them", "Put the old effect back"]);
}

#[test]
fn an_unplugged_keyboard_shows_only_old_values_and_takes_nothing() {
    let (rig, _) = unplugged(ThemeMode::Dark);
    assert!(has(&rig, "Values from 14:30."));
    let (mut rig, fake) = unplugged(ThemeMode::Dark);
    rig.click("Colour: Green");
    assert_eq!(paints(&fake), vec![]);
    hides("unplugged", &rig, &["Save"]);
}

fn unplugged(theme: ThemeMode) -> (Rig, Fake) {
    let (mut rig, fake) = open_in(&says(&WASD, true), theme);
    let mut state = fake.0.lock().unwrap();
    for s in &mut state.list {
        let keys = s.keys.take();
        *s = away(s.clone(), InputState::Unplugged);
        s.keys = keys;
    }
    state.colours.as_mut().unwrap().current = false;
    drop(state);
    rig.advance_ms(100);
    (rig, fake)
}

// design/mock/review/in-colours*.png.
#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let draft = ["W A S D", "Colour: Red"];
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let (mut rig, _) = open_in(&zoned(), mode);
        rig.resize(1140.0, 2000.0, 1.0);
        rig.advance_ms(100);
        rig.snapshot(&format!("input_colours_zones_{theme}"));
        results.extend(rig.take_snapshot_results());
        let (mut rig, _) = open_in(&wooting(), mode);
        rig.advance_ms(100);
        rig.snapshot(&format!("input_colours_brightness_{theme}"));
        results.extend(rig.take_snapshot_results());
        for (name, now, clicks, end) in [
            ("one", says(&[], false), &[][..], None),
            ("draft", says(&[], false), &draft, None),
            (
                "wait",
                says(&[], false),
                &[draft[0], draft[1], "Save"],
                None,
            ),
            (
                "failed",
                says(&[], false),
                &[draft[0], draft[1], "Save"],
                Some(Ok(Painted::NotConfirmed(vec![W]))),
            ),
            ("hidden", hidden(&WASD), &["W A S D"], None),
            ("shown", shown_here(&WASD), &["W A S D"], None),
            ("mixed", says(&WASD, true), &["All keys"], None),
        ] {
            let (mut rig, fake) = open_in(&now, mode);
            for click in clicks {
                rig.click(click);
            }
            if let Some(end) = end {
                ends(&mut rig, &fake, end, now.clone());
            }
            rig.resize(1140.0, 900.0, 1.0);
            rig.snapshot(&format!("input_colours_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
        let (mut rig, _) = unplugged(mode);
        rig.resize(1140.0, 900.0, 1.0);
        rig.snapshot(&format!("input_colours_unplugged_{theme}"));
        results.extend(rig.take_snapshot_results());
        let (mut rig, _) = open_in(&says(&WASD, true), mode);
        rig.click("W A S D");
        rig.resize(720.0, 1000.0, 1.0);
        rig.snapshot(&format!("input_colours_narrow_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

/// A Wooting: it does not say whether the colours are seen, and its brightness is changed here.
fn wooting() -> KeyColours {
    let mut now = says(&[], true);
    now.shown = None;
    (now.brightness, now.original_brightness) = (Some(128), Some(255));
    now
}

#[test]
fn a_keyboard_that_has_its_brightness_here_says_what_saving_keeps() {
    let (mut rig, fake) = open(&wooting());
    shows("wooting", &rig, &["Brightness", "Now 50%"]);
    hides("wooting", &rig, &["On the keyboard", "Show them"]);
    rig.click("W A S D");
    rig.click("Colour: Red");
    assert!(has(
        &rig,
        "Saving also keeps colours and brightness that were chosen elsewhere"
    ));
    rig.click("Cancel");
    rig.click("75%");
    assert_eq!(paints(&fake).last(), Some(&PaintAsk::Brightness(191)));
    ends(&mut rig, &fake, Ok(Painted::Confirmed), wooting());
    fake.0.lock().unwrap().paint_ends = None;
    rig.click("Put it back");
    assert_eq!(paints(&fake).last(), Some(&PaintAsk::Brightness(255)));
}

#[test]
fn a_keyboard_that_stores_before_it_can_be_asked_is_not_said_to_have_stored_nothing() {
    let (mut rig, fake) = open(&wooting());
    rig.click("W A S D");
    rig.click("Colour: Red");
    rig.click("Save");
    let end = Ok(Painted::NotConfirmed(vec![W]));
    let mut now = wooting();
    for key in &mut now.keys {
        if WASD.contains(&key.0) && key.0 != W {
            key.1 = LIT;
        }
    }
    ends(&mut rig, &fake, end, now);
    assert!(!has(&rig, "none was stored"));
    assert!(has(
        &rig,
        "did not take the colour of W. It had already stored the change"
    ));
    // The way back is there.
    rig.click("Put the originals back");
}

#[test]
fn a_brightness_is_saved_at_a_click_so_what_that_replaces_is_said_before() {
    let (rig, fake) = open(&wooting());
    assert!(has(&rig, "One click saves all the lights of this profile"));
    assert!(!has(&rig, "Tachyon"));
    assert_eq!(paints(&fake), vec![]);
}

#[test]
fn what_tachyon_mode_refuses_is_said_before_a_click() {
    let mut now = wooting();
    now.most_brightness = Some(179);
    let (rig, fake) = open(&now);
    assert!(has(
        &rig,
        "Tachyon mode is on: this keyboard goes to 70% at most, so 75% and 100% are refused."
    ));
    assert_eq!(paints(&fake), vec![]);
}
