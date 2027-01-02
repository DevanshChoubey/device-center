//! The rules of scenes. Every expected value is a rule of this module or of `docs/engineering-rules.md` (A1, A2, A5,
//! D5, D7), written out by hand; device values are made up.

use crate::input_devices::NOT_STORED;
use dc_core::{Brand, DeviceId, Freshness, LinkState, Reading, Timestamp, WriteState};

use super::find::of_device;
use super::item::Memory;
use super::*;
use crate::input_devices::{
    Dpi, DpiStages, InputField, InputSetting, KeyChange, KeyPosition, KeyStroke, LightZone, Limits,
    Offer,
};
use crate::{
    ApiError, DeviceSnapshot, EqPreset, Equalizer, ListeningMode, NcAsmSetting, Setting, Silence,
    WriteOutcome,
};

fn t(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn live<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: Freshness::Live { received_at: t(5) },
    }
}

fn noise(mode: ListeningMode) -> NcAsmSetting {
    NcAsmSetting {
        mode,
        focus_on_voice: false,
        ambient_level: 12,
    }
}

/// A WH-1000XM4 that is connected and has said everything.
fn cans(byte: u8) -> DeviceSnapshot {
    let id = DeviceId::from_bytes([byte; 16]);
    let mut s =
        DeviceSnapshot::not_connected(id, Some("Studio Cans".to_owned()), Some("WH-1000XM4"), None);
    s.brand = Some(Brand::Sony);
    s.link = LinkState::Connected { since: t(1) };
    s.listening_modes = &[
        ListeningMode::NoiseCancelling,
        ListeningMode::Ambient,
        ListeningMode::Off,
    ];
    s.listening = live(noise(ListeningMode::NoiseCancelling));
    s.equalizer = live(Equalizer {
        preset: EqPreset::BassBoost,
        bands: [1, 2, 0, 0, 0, 0],
    });
    s.dsee = live(true);
    s.speak_to_chat = live(false);
    s
}

fn off() -> Item {
    Item::Bluetooth(Setting::Listening(noise(ListeningMode::Off)))
}

fn cans_part(id: Option<u8>, items: Vec<Item>) -> Part {
    Part {
        reach: Reach::Bluetooth,
        model: Some("WH-1000XM4".to_owned()),
        id: id.map(|b| DeviceId::from_bytes([b; 16])),
        items,
    }
}

fn scene(name: &str, parts: Vec<Part>) -> Scene {
    Scene {
        parts,
        ..Scene::new(name.to_owned())
    }
}

/// A mouse as [`places`] would show it.
fn mouse(byte: u8, name: &str, found: Vec<Found>) -> Place {
    Place {
        stage_unknown: false,
        by_hand_only: false,
        id: DeviceId::from_bytes([byte; 16]),
        reach: Reach::Input,
        model: Some(name.to_owned()),
        name: name.to_owned(),
        away: None,
        found,
        keys: Vec::new(),
        key_names: std::collections::BTreeMap::new(),
    }
}

fn dpi(value: u16) -> Item {
    Item::Input(InputSetting::Dpi(Dpi { x: value, y: value }))
}

fn says(item: Item, kept: bool) -> Found {
    Found {
        title: title(&item),
        now: Ok(item),
        for_now: if kept { ForNow::No } else { ForNow::Any },
        tried_for_now: true,
    }
}

fn mouse_part(byte: u8, items: Vec<Item>) -> Part {
    Part {
        reach: Reach::Input,
        model: Some("Razer Basilisk V3 Pro".to_owned()),
        id: Some(DeviceId::from_bytes([byte; 16])),
        items,
    }
}

const FREE: &dyn Fn(DeviceId) -> bool = &|_| false;

// ---- What a device says ----

#[test]
fn a_scene_takes_only_what_was_read_and_confirmed() {
    let mut s = cans(1);
    let titles: Vec<String> = of_device(&s).into_iter().map(|f| f.title).collect();
    assert_eq!(
        titles,
        [
            "Noise control",
            "Equalizer",
            "Equalizer bands",
            "Speak-to-chat",
            "DSEE"
        ]
    );

    let gap = |s: &DeviceSnapshot| of_device(s)[0].now.clone();
    assert!(gap(&s).is_ok());
    s.listening = s.listening.clone().make_stale(t(9));
    assert_eq!(gap(&s), Err(Gap::Old));
    s.listening = Reading::Error(dc_core::ReadError::NotReadYet);
    assert_eq!(gap(&s), Err(Gap::NotRead));
    let (requested, last_confirmed) = (noise(ListeningMode::Off), noise(ListeningMode::Ambient));
    let freshness = Freshness::Live { received_at: t(5) };
    s.listening = Reading::Value {
        value: WriteState::Pending {
            requested,
            last_confirmed,
            since: t(6),
        },
        freshness,
    };
    assert_eq!(gap(&s), Err(Gap::Waiting));
    s.listening = Reading::Value {
        value: WriteState::NotConfirmed {
            requested,
            last_confirmed,
        },
        freshness,
    };
    assert_eq!(gap(&s), Err(Gap::NotConfirmed));
}

#[test]
fn a_device_that_is_away_or_silent_says_nothing() {
    let mut s = cans(1);
    s.silence = Silence::Silent { last_frame: t(3) };
    assert_eq!(of_device(&s), []);
    s.silence = Silence::Answering;
    s.link = LinkState::NotConnected { last_seen: None };
    assert_eq!(of_device(&s), []);
    let place = &places(&[s], &[], &[])[0];
    assert_eq!(place.away, Some("is not connected"));
}

#[test]
fn a_value_with_an_unknown_number_is_never_taken() {
    let mut s = cans(1);
    s.equalizer = live(Equalizer {
        preset: EqPreset::Unknown(0x42),
        bands: [0; 6],
    });
    let found = of_device(&s);
    let eq = found.iter().find(|f| f.title == "Equalizer").unwrap();
    assert_eq!(eq.now, Err(Gap::CannotSet));
}

#[test]
fn a_mode_the_model_does_not_take_is_not_listed() {
    let mut s = cans(1);
    s.listening_modes = &[ListeningMode::Ambient, ListeningMode::Off];
    assert!(of_device(&s).iter().all(|f| f.title != "Noise control"));
}

#[test]
fn every_found_title_is_the_title_of_its_item() {
    for found in of_device(&cans(1)) {
        assert_eq!(found.title, title(&found.now.unwrap()));
    }
}

// ---- What never comes in ----

#[test]
fn sensitive_and_connection_settings_are_not_allowed() {
    use crate::nothing::NothingSetting;
    use crate::oppo::{Feature, FindAction, OppoSetting};
    use crate::pixel::{PixelSetting, PixelSwitch};
    for setting in [
        Setting::Oppo(OppoSetting::Find(FindAction::Start)),
        Setting::Galaxy(crate::GalaxySetting::Find(FindAction::Start)),
        Setting::Oppo(OppoSetting::Switch(Feature::HearingProfile, false)),
        Setting::Oppo(OppoSetting::Switch(Feature::DualConnection, true)),
        Setting::Oppo(OppoSetting::Switch(Feature::HighRes, true)),
        Setting::Nothing(NothingSetting::Multipoint(true)),
        Setting::Pixel(PixelSetting::Switch(
            PixelSwitch::VolumeNotifications,
            false,
        )),
    ] {
        assert!(!Item::Bluetooth(setting).allowed(), "{setting:?}");
    }
    let original = Item::Key {
        position: KeyPosition(1),
        does: KeyChange::Original,
    };
    assert!(!original.allowed());
    assert!(!Item::Input(InputSetting::LayoutOptions(1)).allowed());
}

// ---- Memory ----

#[test]
fn only_what_is_known_not_to_be_stored_goes_by_program() {
    assert_eq!(dpi(800).memory(Some(false)), Memory::NotStored);
    assert_eq!(dpi(800).memory(Some(true)), Memory::MayBeStored);
    assert_eq!(dpi(800).memory(None), Memory::MayBeStored);
    let profile = Item::Input(InputSetting::Profile(2));
    assert_eq!(profile.memory(Some(true)), Memory::Chooses);
    let dsee = Item::Bluetooth(Setting::Dsee(true));
    assert_eq!(dsee.memory(None), Memory::MayBeStored);
    assert!(!dsee.memory(Some(false)).by_program());
    // Decided by the coordinator 2026-12-24: the mode of the noise control may, its level and the equalizer may not.
    assert_eq!(off().memory(None), Memory::Often);
    let level = Setting::Galaxy(crate::GalaxySetting::AncLevel(3));
    let eq = Setting::EqPreset(EqPreset::Speech);
    for stored in [level, eq] {
        assert!(!Item::Bluetooth(stored).memory(None).by_program());
    }
    let key = Item::Key {
        position: KeyPosition(1),
        does: KeyChange::Off,
    };
    assert!(!key.memory(Some(false)).by_program());
}

// ---- Putting one on ----

const CONFIRMED: Result<WriteOutcome, ApiError> = Ok(WriteOutcome::Confirmed);

#[test]
fn what_is_so_already_is_not_sent() {
    let nc = Item::Bluetooth(Setting::Listening(noise(ListeningMode::NoiseCancelling)));
    let places = places(&[cans(1)], &[], &[]);
    let mut run = Run::new(
        &scene("Office", vec![cans_part(Some(1), vec![nc])]),
        &places,
        By::Hand,
    );
    assert_eq!(run.due(&places, FREE), []);
    assert!(run.done() && run.all_set());
    assert_eq!(run.line(), "1 of 1 set");
}

#[test]
fn changes_go_one_at_a_time_and_a_failure_is_named() {
    let dsee = Item::Bluetooth(Setting::Dsee(false));
    let places = places(&[cans(1)], &[], &[]);
    let id = places[0].id;
    let office = scene(
        "Office",
        vec![cans_part(Some(1), vec![off(), dsee.clone()])],
    );
    let mut run = Run::new(&office, &places, By::Hand);
    assert_eq!(run.due(&places, &|_| true), [], "another change waits");
    assert_eq!(run.due(&places, FREE), [Do::Set(id, off())]);
    assert_eq!(run.due(&places, FREE), [], "one at a time");
    run.answered(id, &Ok(WriteOutcome::NotConfirmed));
    assert_eq!(run.due(&places, FREE), [Do::Set(id, dsee)]);
    run.answered(id, &CONFIRMED);
    assert_eq!(run.due(&places, FREE), [], "nothing is tried again");
    assert!(run.done() && !run.all_set());
    assert_eq!(run.line(), "1 of 2 set");
    assert_eq!(
        run.failures(),
        ["Studio Cans did not confirm: Noise control."]
    );
}

#[test]
fn a_change_that_was_not_stored_is_not_called_set() {
    let places = places(&[cans(1)], &[], &[]);
    let id = places[0].id;
    let office = scene("Office", vec![cans_part(Some(1), vec![off()])]);
    let mut run = Run::new(&office, &places, By::Hand);
    run.due(&places, FREE);
    run.answered(id, &Ok(WriteOutcome::NotStored));
    assert!(run.done() && !run.all_set());
    assert_eq!(run.line(), "0 of 1 set");
    let said = format!("Studio Cans: Noise control. {NOT_STORED}");
    assert_eq!(run.failures(), [said]);
}

#[test]
fn a_mouse_that_does_not_tell_its_stage_gets_the_values_and_says_what_was_left_out() {
    let stages = |first: u16, active| {
        let stages = [first, 1600].map(|d| Dpi { x: d, y: d });
        Item::Input(InputSetting::DpiStages(DpiStages {
            stages: stages.to_vec(),
            active,
        }))
    };
    let mut there = mouse(3, "Mouse", vec![says(stages(800, 0), true)]);
    there.stage_unknown = true;
    let id = there.id;
    let here = [there];
    let held = scene("Office", vec![mouse_part(3, vec![stages(900, 1)])]);
    let mut run = Run::new(&held, &here, By::Hand);
    assert_eq!(run.due(&here, FREE), [Do::Read(id)]);
    run.was_read(id, &Ok(()));
    assert_eq!(run.due(&here, FREE), [Do::Set(id, stages(900, 0))]);
    run.answered(id, &CONFIRMED);
    assert!(run.done() && !run.all_set());
    assert_eq!(run.line(), "1 of 2 set");
    let said = "Mouse: the DPI stage was left as it is, because this mouse does not tell which stage is in use.";
    assert_eq!(run.failures(), [said]);
}

#[test]
fn a_mouse_whose_settings_are_changed_by_hand_only_gets_nothing_from_a_scene() {
    let item = dpi(900);
    let mut there = mouse(3, "Mouse", vec![says(dpi(800), true)]);
    there.by_hand_only = true;
    let id = there.id;
    let here = [there];
    let held = scene("Office", vec![mouse_part(3, vec![item])]);
    for by in [By::Hand, By::Program, By::Game] {
        let mut run = Run::new(&held, &here, by);
        assert_eq!(run.due(&here, FREE), [Do::Read(id)]);
        run.was_read(id, &Ok(()));
        assert_eq!(run.due(&here, FREE), [], "{by:?}");
        assert!(run.done() && !run.all_set());
        let said = "Mouse: DPI now was not set, because the settings of this mouse are not set by scenes or game profiles.";
        assert_eq!(run.failures(), [said]);
    }
}

#[test]
fn a_device_that_is_away_is_named_and_not_sent_to_later() {
    let mut away = cans(1);
    away.link = LinkState::NotConnected { last_seen: None };
    let before = places(&[away], &[], &[]);
    let office = scene("Office", vec![cans_part(Some(1), vec![off()])]);
    let mut run = Run::new(&office, &before, By::Hand);
    assert!(run.done());
    assert_eq!(
        run.failures(),
        ["Studio Cans is not connected, so Noise control was not changed."]
    );
    // It comes back: the run is over all the same.
    let after = places(&[cans(1)], &[], &[]);
    assert_eq!(run.due(&after, FREE), []);
}

#[test]
fn a_device_lost_in_the_middle_ends_its_rest() {
    let dsee = Item::Bluetooth(Setting::Dsee(false));
    let here = places(&[cans(1)], &[], &[]);
    let office = scene("Office", vec![cans_part(Some(1), vec![off(), dsee])]);
    let mut run = Run::new(&office, &here, By::Hand);
    let id = here[0].id;
    assert_eq!(run.due(&here, FREE).len(), 1);
    run.answered(id, &CONFIRMED);
    assert_eq!(run.due(&[], FREE), []);
    assert!(run.done());
    assert_eq!(run.line(), "1 of 2 set");
}

#[test]
fn a_change_by_the_person_wins() {
    let dsee = Item::Bluetooth(Setting::Dsee(false));
    let here = places(&[cans(1)], &[], &[]);
    let id = here[0].id;
    let office = scene("Office", vec![cans_part(Some(1), vec![off(), dsee])]);
    let mut run = Run::new(&office, &here, By::Hand);
    assert_eq!(run.due(&here, FREE).len(), 1);
    run.changed_by_hand(id, &Item::Bluetooth(Setting::Dsee(true)));
    run.answered(id, &CONFIRMED);
    assert_eq!(run.due(&here, FREE), []);
    assert_eq!(
        run.failures(),
        ["Studio Cans: you changed DSEE yourself meanwhile."]
    );
}

#[test]
fn a_mouse_is_read_first_and_again_after_its_profile_changed() {
    let name = "Razer Basilisk V3 Pro";
    let profile = Item::Input(InputSetting::Profile(1));
    let one = [mouse(
        7,
        name,
        vec![
            says(Item::Input(InputSetting::Profile(0)), true),
            says(dpi(800), true),
        ],
    )];
    let id = one[0].id;
    // Whatever order the scene has, the profile comes first: the resolution belongs to it.
    let game = scene("Game", vec![mouse_part(7, vec![dpi(800), profile.clone()])]);
    let mut run = Run::new(&game, &one, By::Hand);
    assert_eq!(run.due(&one, FREE), [Do::Read(id)]);
    assert_eq!(run.due(&one, FREE), []);
    run.was_read(id, &Ok(()));
    assert_eq!(run.due(&one, FREE), [Do::Set(id, profile.clone())]);
    run.answered(id, &CONFIRMED);
    assert_eq!(run.due(&one, FREE), [Do::Read(id)]);
    run.was_read(id, &Ok(()));
    // The other profile has another resolution, so it is not "already so".
    let two = [mouse(
        7,
        name,
        vec![says(profile, true), says(dpi(1600), true)],
    )];
    assert_eq!(run.due(&two, FREE), [Do::Set(id, dpi(800))]);
}

#[test]
fn a_mouse_that_cannot_be_read_gets_nothing() {
    let one = [mouse(7, "Razer Basilisk V3 Pro", Vec::new())];
    let game = scene("Game", vec![mouse_part(7, vec![dpi(800)])]);
    let mut run = Run::new(&game, &one, By::Hand);
    assert_eq!(run.due(&one, FREE).len(), 1);
    run.was_read(one[0].id, &Err(ApiError::NotConnected));
    assert_eq!(run.due(&one, FREE), []);
    assert!(run.done());
    assert_eq!(run.line(), "0 of 1 set");
}

#[test]
fn a_switch_by_program_never_sends_what_may_be_stored() {
    let light = Item::Input(InputSetting::Brightness(LightZone::Logo, 40));
    let now = [mouse(
        7,
        "Razer Basilisk V3 Pro",
        vec![
            says(dpi(1600), true),
            says(
                Item::Input(InputSetting::Brightness(LightZone::Logo, 90)),
                false,
            ),
        ],
    )];
    let id = now[0].id;
    let mut all = places(&[cans(1)], &[], &[]);
    all.extend(now);
    let game = scene(
        "Game",
        vec![
            cans_part(Some(1), vec![Item::Bluetooth(Setting::Dsee(false))]),
            mouse_part(7, vec![dpi(800), light.clone()]),
        ],
    );
    let mut run = Run::new(&game, &all, By::Program);
    assert_eq!(
        run.due(&all, FREE),
        [Do::Read(id)],
        "the headphones get nothing"
    );
    run.was_read(id, &Ok(()));
    assert_eq!(run.due(&all, FREE), [Do::Set(id, light)]);
    run.answered(id, &CONFIRMED);
    assert_eq!(run.due(&all, FREE), []);
    assert!(run.done());
    // What is left out on purpose is not counted as failed, and is told.
    assert_eq!((run.line().as_str(), run.all_set()), ("1 of 1 set", true));
    assert_eq!(run.failures().len(), 2);
}

#[test]
fn a_program_changes_the_noise_control_only_when_it_differs_and_seldom() {
    let one = places(&[cans(1)], &[], &[]);
    let id = one[0].id;
    let said = |item: &Item| {
        let mut all = one.clone();
        let title = super::title(item);
        let found = all[0].found.iter_mut().find(|f| f.title == title).unwrap();
        found.now = Ok(item.clone());
        all
    };
    let quiet = scene("Quiet", vec![cans_part(Some(1), vec![off()])]);
    // It is so already.
    let mut run = Run::new(&quiet, &said(&off()), By::Program);
    assert_eq!(run.due(&said(&off()), FREE), []);
    assert!(run.done() && run.all_set());
    // A program changed it a short while ago: this one waits its turn. A person does not.
    let mut run = Run::new(&quiet, &one, By::Program);
    run.rest([id].into());
    assert_eq!(run.due(&one, FREE), []);
    assert!(!run.done());
    run.rest([].into());
    assert_eq!(run.due(&one, FREE), [Do::Set(id, off())]);
    let mut run = Run::new(&quiet, &one, By::Hand);
    run.rest([id].into());
    assert_eq!(run.due(&one, FREE), [Do::Set(id, off())]);
}

#[test]
fn a_change_on_the_headphones_themselves_wins_over_the_program() {
    let one = places(&[cans(1)], &[], &[]);
    let id = one[0].id;
    let quiet = scene("Quiet", vec![cans_part(Some(1), vec![off()])]);
    let mut run = Run::new(&quiet, &one, By::Program);
    run.rest([id].into());
    assert_eq!(run.due(&one, FREE), []);
    let mut pressed = one.clone();
    let title = super::title(&off());
    let found = pressed[0].found.iter_mut().find(|f| f.title == title);
    found.unwrap().now = Ok(Item::Bluetooth(Setting::Listening(NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 3,
    })));
    run.rest([].into());
    assert_eq!(run.due(&pressed, FREE), []);
    assert_eq!(run.steps()[0].state, State::Not(Why::Changed));
    // Without a value nobody knows whether it differs.
    let mut run = Run::new(&quiet, &one, By::Program);
    let mut silent = one.clone();
    silent[0].found.clear();
    assert_eq!(run.due(&silent, FREE), []);
    assert!(run.done() && !run.all_set());
}

#[test]
fn a_scene_from_a_file_finds_the_only_device_of_its_model() {
    let part = cans_part(None, vec![off()]);
    let one = places(&[cans(1)], &[], &[]);
    assert_eq!(meant(&part, &one), Meant::One(&one[0]));
    let two = places(&[cans(1), cans(2)], &[], &[]);
    assert_eq!(meant(&part, &two), Meant::Several);
    assert_eq!(
        meant(&cans_part(Some(2), vec![off()]), &two),
        Meant::One(&two[1])
    );
    assert_eq!(meant(&part, &[]), Meant::None);
}

// ---- The file ----

fn copy_key() -> Item {
    Item::Key {
        position: KeyPosition(3),
        does: KeyChange::Key(KeyStroke::new(1, 0x06).unwrap()),
    }
}

fn library() -> Library {
    let mut library = Library::default();
    let mut office = scene(
        "Office",
        vec![
            cans_part(Some(1), vec![off()]),
            mouse_part(7, vec![dpi(1000)]),
        ],
    );
    office.programs = vec!["libreoffice".to_owned()];
    office.shortcut = Some(2);
    library.keep(Group::Scenes, office).unwrap();
    let keys = scene("My buttons", vec![mouse_part(7, vec![copy_key()])]);
    library.keep(Group::Keys, keys).unwrap();
    let speech = Item::Bluetooth(Setting::EqPreset(EqPreset::Speech));
    let eq = scene("Podcasts", vec![cans_part(Some(1), vec![speech])]);
    library.keep(Group::Equalizers, eq).unwrap();
    library.scenes[0].shortcut = Some(2);
    library.scenes[0].by_program = true;
    library.otherwise = Some("Office".to_owned());
    library
}

#[test]
fn what_this_computer_keeps_is_read_back_whole() {
    let library = library();
    let text = library.to_text(Kind::Local);
    assert_eq!(parse(text.as_bytes(), Kind::Local), Ok(library));
}

// Rule D7: nothing in the file for others tells which device, person or computer it is from.
#[test]
fn the_file_for_others_has_no_id_and_nothing_of_this_computer() {
    let library = library();
    let text = library.to_text(Kind::ForOthers);
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let top: Vec<&String> = value.as_object().unwrap().keys().collect();
    assert_eq!(top, ["equalizers", "format", "keys", "scenes", "version"]);
    let set = value["scenes"][0].as_object().unwrap();
    assert_eq!(
        set.keys().collect::<Vec<_>>(),
        ["devices", "name", "programs"]
    );
    let device = set["devices"][0].as_object().unwrap();
    assert_eq!(
        device.keys().collect::<Vec<_>>(),
        ["by", "model", "settings"]
    );
    assert!(!text.contains("Studio Cans") && !text.contains("\"id\""));
    let back = parse(text.as_bytes(), Kind::ForOthers).unwrap();
    assert_eq!(back.scenes[0].parts[0].id, None);
    assert_eq!(back.scenes[0].parts[0].items, [off()]);
    assert_eq!(back.keys[0].parts[0].items, [copy_key()]);
}

/// "Hades" of Steam, on this computer's mouse, switched on.
fn games() -> Library {
    let mut library = Library::default();
    let mut hades = scene("Hades", vec![mouse_part(7, vec![dpi(800)])]);
    hades.game = Some(Sign::Steam {
        number: 1_145_360,
        folder: "Hades".to_owned(),
    });
    hades.by_program = true;
    library.keep(Group::Games, hades).unwrap();
    library
}

#[test]
fn a_game_travels_with_its_number_and_comes_in_switched_off() {
    let mine = games();
    let here = parse(mine.to_text(Kind::Local).as_bytes(), Kind::Local);
    assert_eq!(here, Ok(mine.clone()));
    let text = mine.to_text(Kind::ForOthers);
    assert!(!text.contains("\"id\"") && !text.contains("by_program"));
    let sent = parse(text.as_bytes(), Kind::ForOthers).unwrap();
    let mut other = Library::default();
    assert_eq!(other.take_in(&sent, &|_, _| true), Ok(1));
    let game = other.get(Group::Games, "Hades").unwrap();
    assert_eq!(
        (game.game.as_ref(), game.by_program),
        (mine.games[0].game.as_ref(), false)
    );
    assert!(lines(game).contains(&"While it runs: Steam, number 1145360".to_owned()));
    // One without games is still a file that versions before them read.
    assert!(!library().to_text(Kind::ForOthers).contains("games"));
}

#[test]
fn a_strange_game_in_a_file_is_refused() {
    let text = games().to_text(Kind::ForOthers);
    let with = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}: {text}");
        parse(text.replacen(from, to, 1).as_bytes(), Kind::ForOthers)
    };
    let folder = "\"folder\": \"Hades\"";
    assert_eq!(with("1145360", "0"), Err(FileError::BadProgram));
    let path = with(folder, "\"folder\": \"/home/somebody/Hades\"");
    assert_eq!(path, Err(FileError::BadProgram));
    assert_eq!(
        with(folder, "\"where\": \"Hades\""),
        Err(FileError::UnknownField)
    );
    // A game among the scenes, and a scene among the games.
    assert_eq!(with("\"games\"", "\"scenes\""), Err(FileError::NotOurs));
    let mut plain = games();
    plain.games[0].game = None;
    let plain = plain.to_text(Kind::ForOthers);
    assert_eq!(
        parse(plain.as_bytes(), Kind::ForOthers),
        Err(FileError::NotOurs)
    );
}

#[test]
fn a_game_gets_a_name_that_fits_and_that_no_other_game_has() {
    let library = games();
    assert_eq!(library.name_for_game("Portal 2"), "Portal 2");
    assert_eq!(library.name_for_game("Hades"), "Hades 2");
    assert_eq!(library.name_for_game("\u{200B} "), "Game");
    let long = library.name_for_game(&"x".repeat(100));
    assert!(super::valid_name(&long));
}

#[test]
fn a_device_without_a_known_model_stays_out_of_the_file() {
    let mut library = Library::default();
    let mut part = cans_part(Some(1), vec![off()]);
    part.model = None;
    library
        .keep(Group::Scenes, scene("Mine", vec![part]))
        .unwrap();
    assert_eq!(library.not_exported(), 1);
    let back = parse(library.to_text(Kind::ForOthers).as_bytes(), Kind::ForOthers).unwrap();
    assert_eq!(back.scenes, []);
}

/// The file for others with `from` replaced by `to`, which must be in it.
fn spoiled(from: &str, to: &str) -> Result<Library, FileError> {
    let text = library().to_text(Kind::ForOthers);
    assert!(text.contains(from), "{from} is not in {text}");
    parse(text.replacen(from, to, 1).as_bytes(), Kind::ForOthers)
}

#[test]
fn a_file_from_a_stranger_is_checked_whole() {
    use FileError as E;
    let is = |got: Result<Library, FileError>, want: &E| assert_eq!(got.as_ref(), Err(want));
    is(spoiled("\"version\": 1", "\"version\": 2"), &E::Newer);
    is(spoiled("\"version\": 1", "\"version\": 0"), &E::NotOurs);
    is(spoiled("\"version\": 1", "\"version\": \"1\""), &E::NotOurs);
    is(spoiled("device-center-scenes", "something"), &E::NotOurs);
    is(
        spoiled(
            "\"name\": \"Office\"",
            "\"name\": \"Office\", \"run\": \"x\"",
        ),
        &E::UnknownField,
    );
    // A field inside a value, which serde would pass over.
    is(
        spoiled("\"ambient_level\"", "\"x\": 1, \"ambient_level\""),
        &E::UnknownField,
    );
    is(spoiled("\"Dpi\"", "\"Firmware\""), &E::UnknownField);
    is(
        spoiled("\"name\": \"Office\"", "\"name\": \"Off\\u202Eice\""),
        &E::BadName,
    );
    is(
        spoiled("\"name\": \"Office\"", "\"name\": \"\""),
        &E::BadName,
    );
    is(
        spoiled("libreoffice", "/home/somebody/game"),
        &E::BadProgram,
    );
    is(
        spoiled("libreoffice", "C:\\\\Users\\\\somebody\\\\game.exe"),
        &E::BadProgram,
    );
    is(
        spoiled("WH-1000XM4", "WH-9000"),
        &E::UnknownModel {
            model: "WH-9000".to_owned(),
        },
    );
    // A Sony setting for a Galaxy model.
    is(
        spoiled("WH-1000XM4", "Galaxy Buds Pro"),
        &E::NotAllowed {
            model: "Galaxy Buds Pro".to_owned(),
        },
    );
    assert!(matches!(
        spoiled("\"x\": 1000", "\"x\": 65000"),
        Err(E::OutOfRange { .. })
    ));
    assert!(matches!(
        spoiled("\"ambient_level\": 12", "\"ambient_level\": 200"),
        Err(E::OutOfRange { .. })
    ));
}

#[test]
fn ids_shortcuts_and_the_own_file_of_a_computer_are_refused() {
    let own = library().to_text(Kind::Local);
    assert_eq!(
        parse(own.as_bytes(), Kind::ForOthers),
        Err(FileError::Local)
    );
    let passed_off = own.replacen(
        "device-center-scenes-of-this-computer",
        "device-center-scenes",
        1,
    );
    assert_eq!(
        parse(passed_off.as_bytes(), Kind::ForOthers),
        Err(FileError::UnknownField)
    );
}

#[test]
fn a_ring_tone_cannot_come_in_with_a_file() {
    let text = r#"{"format":"device-center-scenes","version":1,"scenes":[{"name":"Loud","devices":
        [{"by":"bluetooth","model":"Galaxy Buds Pro","settings":[{"bluetooth":{"Galaxy":{"Find":"Start"}}}]}]}]}"#;
    assert_eq!(
        parse(text.as_bytes(), Kind::ForOthers),
        Err(FileError::NotAllowed {
            model: "Galaxy Buds Pro".to_owned()
        })
    );
}

#[test]
fn sizes_are_bounded() {
    assert_eq!(
        parse(&vec![b' '; MAX_BYTES + 1], Kind::ForOthers),
        Err(FileError::TooLarge)
    );
    let deep = "[".repeat(100_000);
    assert_eq!(
        parse(deep.as_bytes(), Kind::ForOthers),
        Err(FileError::NotOurs)
    );
    let mut many = library();
    let one = many.scenes[0].clone();
    many.scenes = (0..51)
        .map(|n| Scene {
            name: format!("S{n}"),
            ..one.clone()
        })
        .collect();
    let text = many.to_text(Kind::ForOthers);
    assert!(matches!(
        parse(text.as_bytes(), Kind::ForOthers),
        Err(FileError::TooMany { .. })
    ));
    let mut twice = library();
    twice.scenes.push(one);
    let text = twice.to_text(Kind::ForOthers);
    assert!(matches!(
        parse(text.as_bytes(), Kind::ForOthers),
        Err(FileError::SameName { .. })
    ));
}

#[test]
fn an_import_says_what_it_replaces_and_takes_only_what_was_chosen() {
    let mut mine = library();
    let mut theirs = parse(
        library().to_text(Kind::ForOthers).as_bytes(),
        Kind::ForOthers,
    )
    .unwrap();
    theirs.scenes[0].parts[1].items = vec![dpi(1600)];
    let mut travel = theirs.scenes[0].clone();
    travel.name = "Travel".to_owned();
    theirs.scenes.push(travel);
    let shown: Vec<(String, Effect)> = mine
        .compare(&theirs)
        .into_iter()
        .map(|i| (i.name, i.effect))
        .collect();
    let of = |n: &str, e| (n.to_owned(), e);
    assert_eq!(
        shown,
        [
            of("Office", Effect::Replaces),
            of("Travel", Effect::New),
            of("My buttons", Effect::Same),
            of("Podcasts", Effect::Same)
        ]
    );
    let taken = mine.take_in(&theirs, &|_, name| name == "Office");
    assert_eq!(taken, Ok(1));
    assert_eq!(mine.scenes.len(), 1);
    let office = &mine.scenes[0];
    assert_eq!(office.parts[1].items, [dpi(1600)]);
    // It stays with the devices and the shortcut it had.
    assert_eq!(office.parts[1].id, Some(DeviceId::from_bytes([7; 16])));
    assert_eq!(office.shortcut, Some(2));
}

#[test]
fn the_words_of_a_scene_come_from_its_settings() {
    let set = &library().scenes[0];
    assert_eq!(
        lines(set),
        [
            "WH-1000XM4: Noise control: Off",
            "Razer Basilisk V3 Pro: DPI now: 1000",
            "Programs: libreoffice"
        ]
    );
    assert_eq!(value(&copy_key()), "Ctrl + C");
}

#[test]
fn files_are_written_whole_and_never_over_another_ones() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load(dir.path()), Ok(Library::default()));
    save(dir.path(), &library()).unwrap();
    assert_eq!(load(dir.path()), Ok(library()));
    let first = export_into(dir.path(), "2026-12-24", &library()).unwrap();
    let second = export_into(dir.path(), "2026-12-24", &library()).unwrap();
    assert_eq!(first, "device-center-scenes-2026-12-24.json");
    assert_eq!(second, "device-center-scenes-2026-12-24-2.json");
    assert_eq!(import(&dir.path().join(first)).unwrap().scenes.len(), 1);
    std::fs::write(dir.path().join(FILE), "{").unwrap();
    assert!(load(dir.path()).is_err(), "damaged is not empty");
}

// What came from somebody else never starts to switch by itself.
#[test]
fn a_scene_that_was_taken_from_a_file_does_not_follow_programs() {
    let mut mine = library();
    let theirs = mine.to_text(Kind::ForOthers);
    assert!(!theirs.contains("by_program") && !theirs.contains("otherwise"));
    let theirs = parse(theirs.as_bytes(), Kind::ForOthers).unwrap();
    assert!(mine.follows_programs());
    mine.take_in(&theirs, &|_, _| true).unwrap();
    assert!(!mine.follows_programs());
    assert_eq!(mine.for_program("LibreOffice"), None);
}

#[test]
fn a_scene_that_goes_is_not_the_one_for_otherwise_any_more() {
    let mut library = library();
    assert!(library.remove(Group::Scenes, "Office"));
    assert_eq!(library.otherwise, None);
    assert!(!library.remove(Group::Scenes, "Office"));
}

// The Linux driver sets the usual direction again at every connection, which says nothing about where the mouse keeps it
// (Linux 204d9a62, `hid-logitech-hidpp.c` L3915-L3921).
#[test]
fn a_program_leaves_a_direction_that_only_the_computer_sets_back() {
    let reversed = Item::Input(InputSetting::ScrollReversed(true));
    assert_eq!(reversed.memory(Some(false)), Memory::MayBeStored);
}

#[test]
fn a_program_chooses_only_a_step_that_the_mouse_has_stored() {
    let steps = Found {
        for_now: ForNow::OneOf(vec![dpi(400), dpi(800)]),
        ..says(dpi(400), true)
    };
    let of = |item: Item| item.memory(steps.kept(&item));
    assert_eq!(of(dpi(800)), Memory::NotStored);
    assert_eq!(of(dpi(850)), Memory::MayBeStored);
}

#[test]
fn an_offer_decides_what_a_mouse_can_have_in_a_scene() {
    // The offer's own limits (dc-core) are asked, so a read-only setting never gets a place.
    let offer = Offer {
        field: InputField::PollingRate,
        limits: Limits::Choices(vec![500, 1000]),
        read_only: None,
        kept: false,
    };
    assert!(offer.takes(&InputSetting::PollingRate(1000)));
    assert!(!offer.takes(&InputSetting::PollingRate(8000)));
}

proptest::proptest! {
    // Rule D5: no text makes it panic, and what is taken is written and read back the same.
    #[test]
    fn any_text_is_survived(bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..400)) {
        let _ = parse(&bytes, Kind::ForOthers);
        let _ = parse(&bytes, Kind::Local);
    }

    #[test]
    fn a_file_with_one_spoiled_place_is_survived(at in 0..2000_usize, byte in proptest::num::u8::ANY) {
        let mut text = library().to_text(Kind::ForOthers).into_bytes();
        let at = at.checked_rem(text.len()).unwrap();
        text[at] = byte;
        if let Ok(taken) = parse(&text, Kind::ForOthers) {
            let again = taken.to_text(Kind::ForOthers);
            proptest::prop_assert_eq!(parse(again.as_bytes(), Kind::ForOthers), Ok(taken));
        }
    }
}

// The settings that came with Logitech's office devices and the popular mice, in what order they are set.
#[test]
fn the_newer_settings_are_set_after_the_stages_they_count() {
    use crate::input_devices::{DpiStages, LiftOff, NEVER_FREED};
    let stages = InputSetting::DpiStages(DpiStages {
        stages: vec![Dpi { x: 800, y: 800 }, Dpi { x: 1600, y: 1600 }],
        active: 0,
    });
    let newer = [
        (InputSetting::DpiShift(1), "Shift DPI", "Stage 2"),
        (InputSetting::DpiStart(0), "DPI at the start", "Stage 1"),
        (InputSetting::DpiActive(2), "Profile 1 DPI stage", "Stage 3"),
        (
            InputSetting::LiftOff(LiftOff::Medium),
            "Lift-off distance",
            "Medium",
        ),
        (InputSetting::StraightLines(true), "Straight lines", "On"),
        (InputSetting::MotionSync(true), "Motion sync", "On"),
        (InputSetting::RippleControl(false), "Ripple control", "Off"),
        (
            InputSetting::WheelRelease(NEVER_FREED),
            "A fast turn frees the wheel",
            "Never",
        ),
        (
            InputSetting::ScrollReversed(true),
            "Scroll the other way",
            "On",
        ),
        (
            InputSetting::ThumbWheelReversed(false),
            "Thumb wheel the other way",
            "Off",
        ),
        (InputSetting::PointerSpeed(120), "Pointer speed", "120%"),
        (
            InputSetting::FnKeysFirst(true),
            "F1 to F12 without Fn",
            "On",
        ),
    ];
    for (setting, title, value) in newer {
        let item = Item::Input(setting);
        assert!(item.allowed() && super::models::in_range(&item), "{item:?}");
        assert!(item.turn() > Item::Input(stages.clone()).turn());
        assert!(!item.memory(Some(true)).by_program());
        assert_eq!(super::title(&item), title);
        assert_eq!(super::value(&item), value);
    }
    for odd in [
        InputSetting::DpiShift(10),
        InputSetting::DpiActive(10),
        InputSetting::WheelRelease(0),
        InputSetting::PointerSpeed(0),
    ] {
        assert!(!super::models::in_range(&Item::Input(odd)));
    }
}

// A gain of these is in tenths of a decibel, 6 dB either way, and the Momentum 5 has eight bands.
#[test]
fn a_band_of_a_sennheiser_equalizer_goes_as_far_as_the_device() {
    use crate::sennheiser::SennheiserSetting;
    let band = |band, gain| {
        Item::Bluetooth(Setting::Sennheiser(SennheiserSetting::EqualizerBand {
            band,
            gain,
        }))
    };
    for item in [band(0, 60), band(4, -60), band(7, 20)] {
        assert!(super::models::in_range(&item), "{item:?}");
    }
    for item in [band(0, 61), band(8, 0)] {
        assert!(!super::models::in_range(&item), "{item:?}");
    }
    assert_eq!(super::value(&band(0, 20)), "+2.0");
    assert_eq!(super::value(&band(0, -5)), "-0.5");
}

#[test]
fn a_button_that_does_something_to_the_mouse_travels_too() {
    use crate::input_devices::MouseFunction;
    let key = |function| Item::Key {
        position: KeyPosition(4),
        does: KeyChange::Function(function),
    };
    let held = key(MouseFunction::DpiHeld(400));
    assert!(held.allowed() && super::models::in_range(&held));
    assert_eq!(super::value(&held), "DPI 400");
    assert_eq!(super::value(&key(MouseFunction::DpiUp)), "DPI up");
    assert!(!super::models::in_range(&key(MouseFunction::DpiHeld(1))));
}
