//! What a game changes and how it goes back, on a made-up mouse and headphones. The rules are the ones of the mock
//! (`design/mock/NOTES.md`, "Games").

use std::collections::BTreeSet;

use dc_core::{DeviceId, Timestamp};

use super::dark::SCREEN_OFF;
use super::play::{Act, HELD_FILE, Held, Play, Stands, load_held, save_held};
use super::{ForNow, Found, Group, Item, Library, Part, Place, Reach, Scene, Sign, title};
use crate::input_devices::{Dpi, InputSetting, Light, LightEffect, LightZone};
use crate::{ApiError, ListeningMode, NcAsmSetting, Setting, WriteOutcome};

fn mouse() -> DeviceId {
    DeviceId::from_bytes([7; 16])
}

fn cans() -> DeviceId {
    DeviceId::from_bytes([1; 16])
}

fn dpi(value: u16) -> Item {
    Item::Input(InputSetting::Dpi(Dpi { x: value, y: value }))
}

fn light(effect: LightEffect) -> Item {
    let light = Light {
        effect,
        colour: None,
        second: None,
        speed: None,
    };
    Item::Input(InputSetting::Light(LightZone::Logo, light))
}

fn noise(mode: ListeningMode) -> Item {
    Item::Bluetooth(Setting::Listening(NcAsmSetting {
        mode,
        ambient_level: 0,
        focus_on_voice: false,
    }))
}

fn place(id: DeviceId, reach: Reach, name: &str, items: &[Item]) -> Place {
    let found = items.iter().map(|item| Found {
        title: title(item),
        now: Ok(item.clone()),
        for_now: ForNow::Any,
        tried_for_now: true,
    });
    Place {
        stage_unknown: false,
        by_hand_only: false,
        id,
        reach,
        model: None,
        name: name.to_owned(),
        away: None,
        found: found.collect(),
        keys: Vec::new(),
        key_names: std::collections::BTreeMap::new(),
    }
}

fn game(name: &str, parts: &[(DeviceId, Reach, &[Item])]) -> Scene {
    let part = |(id, reach, items): &(DeviceId, Reach, &[Item])| Part {
        reach: *reach,
        model: None,
        id: Some(*id),
        items: items.to_vec(),
    };
    Scene {
        parts: parts.iter().map(part).collect(),
        game: Some(Sign::Program(name.to_lowercase())),
        by_program: true,
        ..Scene::new(name.to_owned())
    }
}

/// The app, its devices and its disk.
struct World {
    play: Play,
    library: Library,
    places: Vec<Place>,
    now: i64,
    disk: Option<Held>,
    writes: bool,
    resting: BTreeSet<DeviceId>,
    /// Devices that say nothing to a change.
    silent: bool,
    sent: Vec<(DeviceId, Item)>,
}

impl World {
    fn new(games: Vec<Scene>) -> Self {
        Self {
            play: Play::new(None),
            library: Library {
                games,
                ..Library::default()
            },
            places: vec![
                place(
                    mouse(),
                    Reach::Input,
                    "Mouse",
                    &[dpi(1600), light(LightEffect::Off)],
                ),
                place(
                    cans(),
                    Reach::Bluetooth,
                    "Cans",
                    &[noise(ListeningMode::Off)],
                ),
            ],
            now: 1_797_900_000_000,
            disk: None,
            writes: true,
            resting: BTreeSet::new(),
            silent: false,
            sent: Vec::new(),
        }
    }

    fn set(&mut self, id: DeviceId, item: &Item) {
        let place = self.places.iter_mut().find(|p| p.id == id).unwrap();
        let found = place.found.iter_mut().find(|f| f.title == title(item));
        found.unwrap().now = Ok(item.clone());
    }

    fn away(&mut self, id: DeviceId, away: bool) {
        let place = self.places.iter_mut().find(|p| p.id == id).unwrap();
        place.away = away.then_some("is asleep, off or out of reach");
    }

    fn write(&mut self, held: Option<Held>) {
        if self.writes {
            self.disk = held;
        }
        if let Some((id, item)) = self.play.kept(self.writes) {
            self.send(id, &item);
        }
    }

    fn send(&mut self, id: DeviceId, item: &Item) {
        // Whatever is sent, the disk has what it takes the place of.
        self.sent.push((id, item.clone()));
        let answer = if self.silent {
            Ok(WriteOutcome::NotConfirmed)
        } else {
            self.set(id, item);
            Ok(WriteOutcome::Confirmed)
        };
        if let Some(Act::Keep(held)) = self.play.answered(id, item, &answer, &self.places) {
            self.write(held);
        }
    }

    /// Does what there is to do until nothing is left, and gives what was sent.
    fn settle(&mut self) -> Vec<Item> {
        self.sent.clear();
        for _ in 0..50 {
            let at = Timestamp::from_millis(self.now);
            let limits = (&self.resting, &BTreeSet::new());
            let acts = self
                .play
                .due(&self.library, &self.places, at, limits, &|_| false);
            if acts.is_empty() {
                return self.sent.iter().map(|(_, item)| item.clone()).collect();
            }
            for act in acts {
                match act {
                    Act::Read(id) => self.play.was_read(id, &Ok(())),
                    Act::Keep(held) => self.write(held),
                    Act::Set(id, item) => self.send(id, &item),
                }
            }
        }
        panic!("it never comes to an end: {:?}", self.play);
    }

    fn runs(&mut self, names: &[&str]) -> Vec<Item> {
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        self.play.looked(&names);
        self.settle()
    }

    /// The game is gone in two looks.
    fn ends(&mut self) -> Vec<Item> {
        assert_eq!(self.runs(&[]), [], "one look is not enough");
        self.runs(&[])
    }

    /// The app is gone and started again; the devices keep what they have.
    fn restart(&mut self) {
        self.play = Play::new(self.disk.clone());
    }
}

fn hades() -> Scene {
    let both: &[Item] = &[dpi(800), light(LightEffect::Static)];
    game("Hades", &[(mouse(), Reach::Input, both)])
}

#[test]
fn a_game_puts_its_values_on_and_the_ones_from_before_go_back() {
    let mut w = World::new(vec![hades()]);
    let on = w.runs(&["Hades"]);
    assert_eq!(on.len(), 2);
    assert!(on.contains(&dpi(800)));
    let held = w.disk.clone().unwrap();
    assert!(
        held.items
            .iter()
            .any(|i| i.before == dpi(1600) && i.now == dpi(800))
    );
    assert!(matches!(w.play.stands(), Stands::On("Hades", run, false) if run.all_set()));
    // It stays while the game runs, whatever is in front.
    assert_eq!(w.runs(&["Hades"]), []);
    let back = w.ends();
    assert_eq!(back.len(), 2);
    assert!(back.contains(&dpi(1600)) && back.contains(&light(LightEffect::Off)));
    assert_eq!(w.disk, None, "nothing is left on the disk");
    assert!(matches!(w.play.stands(), Stands::Ended("Hades", run) if run.all_set()));
}

#[test]
fn nothing_is_sent_before_the_old_value_is_on_the_disk() {
    let mut w = World::new(vec![hades()]);
    w.play.looked(&["Hades".to_owned()]);
    let none = BTreeSet::new();
    let due = |w: &mut World| {
        let at = Timestamp::from_millis(w.now);
        w.play
            .due(&w.library, &w.places, at, (&none, &none), &|_| false)
    };
    assert_eq!(due(&mut w), [Act::Read(mouse())]);
    w.play.was_read(mouse(), &Ok(()));
    let acts = due(&mut w);
    assert!(matches!(&acts[..], [Act::Keep(Some(held))] if held.items.len() == 1));
    assert_eq!(due(&mut w), [], "it waits for the disk");
    assert!(w.play.kept(true).is_some());
}

#[test]
fn without_the_disk_nothing_is_changed_and_it_is_said() {
    let mut w = World::new(vec![hades()]);
    w.writes = false;
    assert_eq!(w.runs(&["Hades"]), []);
    assert!(matches!(w.play.stands(), Stands::On("Hades", _, true)));
    assert_eq!(w.ends(), []);
}

#[test]
fn what_the_person_changed_meanwhile_stays() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.set(mouse(), &dpi(3200));
    assert_eq!(w.ends(), [light(LightEffect::Off)]);
    let Stands::Ended(_, run) = w.play.stands() else {
        panic!("it has not ended");
    };
    assert_eq!(
        run.failures(),
        ["Mouse: you changed DPI now yourself meanwhile."]
    );
    assert_eq!(w.disk, None);
}

// Seen in the built app, 2026-12-27: "1 of 1 set" stood there with the mouse unplugged, and after its DPI was changed by hand.
#[test]
fn only_what_the_devices_have_now_is_said_to_be_set() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    let says = |w: &World| {
        let now = w.play.standing(&w.places).unwrap();
        (now.line(), now.end(), now.notes)
    };
    let all = Some("They go back when it ends.");
    assert_eq!(says(&w), ("2 of 2 set.".to_owned(), all, Vec::new()));
    w.play.changed_by_hand(mouse(), &dpi(3200));
    w.set(mouse(), &dpi(3200));
    let changed = "You changed DPI now on Mouse yourself, so it stays.".to_owned();
    let one = Some("It goes back when the game ends.");
    assert_eq!(says(&w), ("1 of 2 set.".to_owned(), one, vec![changed]));
    // By hand to the value of the game.
    w.set(mouse(), &dpi(800));
    assert_eq!(says(&w).0, "2 of 2 set.");
    w.away(mouse(), true);
    let away = "Mouse is asleep, off or out of reach now.".to_owned();
    assert_eq!(says(&w), ("0 of 2 set.".to_owned(), None, vec![away]));
}

#[test]
fn a_device_that_is_away_is_named_and_waits_for_the_person() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.away(mouse(), true);
    assert_eq!(w.ends(), []);
    assert_eq!(w.play.left().len(), 2);
    // It comes back with the game's values: nothing is sent, also not after a restart.
    w.away(mouse(), false);
    assert_eq!(w.settle(), []);
    w.restart();
    assert_eq!(w.runs(&[]), []);
    w.now += 60_000;
    assert_eq!(w.settle(), []);
    assert_eq!(w.play.left().len(), 2);
    w.play.put_back(&w.places.clone());
    assert_eq!(w.settle().len(), 2);
    assert_eq!((w.play.left(), w.disk.clone()), (Vec::new(), None));
}

#[test]
fn a_device_that_forgot_the_value_by_itself_is_not_named_any_more() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.away(mouse(), true);
    w.ends();
    w.away(mouse(), false);
    w.set(mouse(), &dpi(1600));
    w.set(mouse(), &light(LightEffect::Off));
    assert_eq!(w.settle(), []);
    assert_eq!((w.play.left(), w.disk.clone()), (Vec::new(), None));
}

#[test]
fn a_device_that_does_not_confirm_is_named_and_not_asked_again() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.silent = true;
    assert_eq!(w.ends().len(), 2, "each value once");
    assert_eq!(w.settle(), []);
    assert_eq!(w.play.left().len(), 2);
}

#[test]
fn after_a_crash_the_values_go_back_at_the_next_start() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.restart();
    assert_eq!(
        w.settle(),
        [],
        "it does not know yet whether the game still runs"
    );
    assert_eq!(w.runs(&[]).len(), 2);
    assert_eq!(w.disk, None);
}

#[test]
fn after_a_crash_it_waits_a_while_for_a_device_and_then_names_it() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.restart();
    w.away(mouse(), true);
    assert_eq!(w.runs(&[]), []);
    assert_eq!(w.play.left(), []);
    w.now += 30_000;
    assert_eq!(w.settle(), []);
    assert_eq!(w.play.left().len(), 2);
}

#[test]
fn a_game_that_still_runs_after_a_restart_keeps_its_values() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.restart();
    assert_eq!(w.runs(&["Hades"]), []);
    // The values from before the first start are the ones that go back.
    assert!(w.ends().contains(&dpi(1600)));
}

#[test]
fn closing_the_app_puts_everything_back() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    assert!(!w.play.is_done());
    w.play.close(&w.places.clone());
    assert_eq!(w.settle().len(), 2);
    assert!(w.play.is_done());
    assert_eq!(w.disk, None);
}

#[test]
fn the_game_that_was_started_last_counts_and_then_the_other_one() {
    let slow: &[Item] = &[dpi(400)];
    let other = game("Kart", &[(mouse(), Reach::Input, slow)]);
    let mut w = World::new(vec![hades(), other]);
    w.runs(&["Hades"]);
    let turn = w.runs(&["Hades", "Kart"]);
    assert_eq!(turn.last(), Some(&dpi(400)));
    assert_eq!(w.play.others(), ["Hades"]);
    // Between the two everything went back, so the value from before is still the person's.
    assert!(
        w.disk
            .as_ref()
            .unwrap()
            .items
            .iter()
            .all(|i| i.before == dpi(1600))
    );
    w.runs(&["Hades"]);
    assert!(w.runs(&["Hades"]).contains(&dpi(800)));
    assert!(w.ends().contains(&dpi(1600)));
}

#[test]
fn noise_control_waits_for_its_rest_also_on_the_way_back() {
    let quiet: &[Item] = &[noise(ListeningMode::NoiseCancelling)];
    let mut w = World::new(vec![game("Hades", &[(cans(), Reach::Bluetooth, quiet)])]);
    assert_eq!(w.runs(&["Hades"]), quiet);
    w.resting.insert(cans());
    assert_eq!(w.ends(), []);
    assert!(w.play.only_waits());
    w.resting.clear();
    assert_eq!(w.settle(), [noise(ListeningMode::Off)]);
}

#[test]
fn a_mouse_that_slept_gets_the_values_again_but_not_what_the_person_chose() {
    let forgets = |w: &mut World| {
        w.away(mouse(), true);
        w.settle();
        w.away(mouse(), false);
        w.set(mouse(), &dpi(1600));
        w.set(mouse(), &light(LightEffect::Off));
        w.settle()
    };
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    assert_eq!(forgets(&mut w).len(), 2);
    assert_eq!(w.settle(), [], "once for each return");
    // Changed with its own button, and that was seen: it is the person's.
    w.set(mouse(), &dpi(3200));
    w.now += 120_000;
    assert_eq!(w.settle(), []);
    assert_eq!(forgets(&mut w), []);
    // Changed here.
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.play.changed_by_hand(mouse(), &dpi(1600));
    w.set(mouse(), &dpi(1600));
    assert_eq!(forgets(&mut w), []);
}

#[test]
fn the_same_value_without_a_return_is_a_change_by_the_person() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.set(mouse(), &dpi(1600));
    w.set(mouse(), &light(LightEffect::Off));
    w.now += 120_000;
    assert_eq!(w.settle(), []);
}

#[test]
fn a_mouse_gets_them_again_only_so_often_in_an_hour() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    let mut times = 0;
    for _ in 0..10 {
        w.away(mouse(), true);
        w.settle();
        w.away(mouse(), false);
        w.set(mouse(), &dpi(1600));
        w.set(mouse(), &light(LightEffect::Off));
        times += usize::from(!w.settle().is_empty());
    }
    assert_eq!(times, super::play::AGAIN_AN_HOUR);
}

#[test]
fn turning_a_game_off_or_removing_it_puts_its_values_back() {
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    w.library.get_mut(Group::Games, "Hades").unwrap().by_program = false;
    assert_eq!(w.settle().len(), 2);
    assert_eq!(w.disk, None);
}

#[test]
fn what_is_held_is_read_back_whole_and_a_strange_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load_held(dir.path(), HELD_FILE), Ok(None));
    let mut w = World::new(vec![hades()]);
    w.runs(&["Hades"]);
    save_held(dir.path(), HELD_FILE, w.disk.as_ref()).unwrap();
    assert_eq!(load_held(dir.path(), HELD_FILE).unwrap(), w.disk);
    let file = dir.path().join(super::play::HELD_FILE);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("800", "90000")).unwrap();
    assert!(load_held(dir.path(), HELD_FILE).is_err());
    save_held(dir.path(), HELD_FILE, None).unwrap();
    save_held(dir.path(), HELD_FILE, None).unwrap();
    assert_eq!(load_held(dir.path(), HELD_FILE), Ok(None));
}

#[test]
fn a_change_that_is_refused_is_no_change() {
    let mut w = World::new(vec![hades()]);
    w.play.looked(&["Hades".to_owned()]);
    let answer = Err(ApiError::NotConnected);
    assert_eq!(
        w.play.answered(mouse(), &dpi(800), &answer, &w.places),
        None
    );
}

fn brightness(percent: u8) -> Item {
    Item::Input(InputSetting::Brightness(LightZone::Keys, percent))
}

/// A keyboard at 60 %, whose light goes off with the screen.
fn dark_world() -> World {
    let off: &[Item] = &[brightness(0)];
    let mut w = World::new(vec![game(SCREEN_OFF, &[(mouse(), Reach::Input, off)])]);
    w.places = vec![place(mouse(), Reach::Input, "Keyboard", &[brightness(60)])];
    w.play = Play::of_the_screen(None);
    w
}

impl World {
    fn screen(&mut self, off: bool) -> Vec<Item> {
        if off {
            self.play.looked(&[SCREEN_OFF.to_owned()]);
        } else {
            self.play.no_looks();
        }
        self.play.bring_back(&self.places);
        self.settle()
    }
}

#[test]
fn the_lights_go_off_with_the_screen_and_come_back_at_once() {
    let mut w = dark_world();
    assert_eq!(w.screen(false), []);
    assert_eq!(w.screen(true), [brightness(0)]);
    assert_eq!(w.disk.as_ref().unwrap().items[0].before, brightness(60));
    // Through the night: nothing is sent, and nothing read that keeps a keyboard awake.
    for _ in 0..5 {
        w.now += 3_600_000;
        assert_eq!(w.screen(true), []);
        assert_eq!(w.play.due_at(), None);
    }
    assert_eq!(w.screen(false), [brightness(60)]);
    assert_eq!(w.disk, None);
}

#[test]
fn nothing_goes_dark_without_the_disk() {
    let mut w = dark_world();
    w.writes = false;
    assert_eq!(w.screen(true), []);
    assert_eq!(w.screen(false), []);
}

#[test]
fn a_keyboard_that_slept_gets_its_light_when_it_is_here_again() {
    let mut w = dark_world();
    w.screen(true);
    w.away(mouse(), true);
    assert_eq!(w.screen(false), []);
    assert!(w.disk.is_some(), "it is not forgotten");
    assert_eq!(w.screen(false), []);
    w.away(mouse(), false);
    assert_eq!(w.screen(false), [brightness(60)]);
    assert_eq!(w.disk, None);
}

#[test]
fn a_light_that_does_not_come_back_is_asked_once_for_each_time_it_is_here() {
    let mut w = dark_world();
    w.screen(true);
    w.away(mouse(), true);
    w.screen(false);
    w.away(mouse(), false);
    w.silent = true;
    assert_eq!(w.screen(false), [brightness(60)]);
    assert_eq!(w.screen(false), [], "no message again and again");
    w.away(mouse(), true);
    w.screen(false);
    w.away(mouse(), false);
    w.silent = false;
    assert_eq!(w.screen(false), [brightness(60)]);
}

#[test]
fn after_a_crash_the_lights_come_back_and_what_the_person_chose_stays() {
    let mut w = dark_world();
    w.screen(true);
    w.play = Play::of_the_screen(w.disk.clone());
    // The switch can be off by now: they come back all the same.
    assert_eq!(w.screen(false), [brightness(60)]);
    w.screen(true);
    w.play = Play::of_the_screen(w.disk.clone());
    w.set(mouse(), &brightness(30));
    assert_eq!(w.screen(false), []);
    // The next look of the app forgets the old value, and sends nothing either.
    assert_eq!(w.screen(false), []);
    assert_eq!(w.disk, None);
    assert!(w.play.is_quiet());
}
