//! A long random walk over one colour on all devices: the app and a stand-in for `dcx` with one file, on two mice that
//! are alike, of which one is also used by another connection, and three other devices, one with stored profiles. After every step what the lights were before our first colour is still kept, or was
//! confirmed back, or was given up by the person; nothing goes out after the person chose something else; and "as before"
//! is only said when it is so.
//!
//! The walk has a book of its own, by what each device truly did. It does not ask the code under test what is right.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_api::check::Report;
use dc_api::connected_inputs::ConnectedInput;
use dc_api::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, InputState, KeyCopyChoice, KeyPosition,
    KeyRequest, LightEffect, LightZone, Limits, Macro, MacroEnd, MacroId, Offer,
};
use dc_api::one_colour::{
    Do, Goal, Kept, Losses, MayBeSame, Plan, Run, State, Store, Wish, changes_elsewhere,
    may_be_same, plan, plan_back,
};
use dc_api::peripherals::{Kind, Peripheral};
use dc_api::scenes::{Item, Library, Part, Reach, Scene};
use dc_api::testing::ReplayOptions;
use dc_api::{ApiError, WriteOutcome};
use dc_app::input_devices::{Answer, InputHub, InputService};
use dc_app::one_colour::{OneColour, OneIntent, Step};
use dc_app::route::Route;
use dc_app::scenes::SceneHub;
use dc_core::{DeviceId, ReadError, Reading};
use rig::inputs::{away, can, device, light, percent_offer, settings};
use rig::{Rig, Screen, ThemeMode};

const fn rgb(r: u8, g: u8, b: u8) -> Colour {
    Colour { r, g, b }
}
/// What one colour sends, what the person sets elsewhere, and what the scene has: no two share a colour.
const OURS: [Colour; 3] = [rgb(0, 0, 255), rgb(0, 255, 0), rgb(255, 255, 255)];
const THEIRS: [Colour; 3] = [rgb(255, 0, 0), rgb(255, 128, 0), rgb(255, 255, 0)];
const PURPLE: Colour = rgb(160, 0, 255);
const SCENE: &str = "Purple";
const APP: usize = 0;
const DCX: usize = 1;

type Values = BTreeMap<InputField, InputSetting>;
/// A port, the stored profile in use, and a setting of the device there.
type At = (u8, u8, InputField);

fn id(port: u8) -> DeviceId {
    DeviceId::from_bytes([port; 16])
}

fn port_of(device: DeviceId) -> u8 {
    (0..=u8::MAX).find(|p| id(*p) == device).unwrap()
}

struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 20) % u64::try_from(below).unwrap()).unwrap()
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.next(n) == 0
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.next(all.len())]
    }
}

/// A device as it truly is.
struct Real {
    port: u8,
    /// The two ports it is ever plugged in at.
    ports: [u8; 2],
    /// How it looks, whatever its values.
    looks: InputSnapshot,
    offers: Vec<Offer>,
    has: Values,
    /// The lights of its other stored profile, for one that has two, and which one is in use.
    other: Values,
    in_use: u8,
    awake: bool,
    /// What one colour set and nothing else changed since, by profile.
    ours: BTreeSet<(u8, InputField)>,
}

impl Real {
    /// What it has in this profile.
    fn values(&self, profile: u8) -> &Values {
        if profile == self.in_use {
            &self.has
        } else {
            &self.other
        }
    }

    fn lights(&self) -> Vec<InputField> {
        let all = self.has.keys().copied();
        all.filter(|f| *f != InputField::Profile).collect()
    }
}

/// A change that a program asked for.
struct Asked {
    who: usize,
    port: u8,
    setting: InputSetting,
    /// Once the device got it: its profile, what it had, whether that was ours, and whether it took it.
    came: Option<(u8, InputSetting, bool, bool)>,
    /// Its program ended before it went out.
    dead: bool,
}

#[derive(Default)]
struct World {
    all: Vec<Real>,
    /// What each program read last, by port, and whether that is old.
    read: [BTreeMap<u8, (Values, bool)>; 2],
    asked: Vec<Asked>,
    /// The next change is ignored.
    deaf: bool,
    /// For so many steps the app has no answer to what it reads.
    slow: usize,
    /// For so many readings the question for the profile has no answer.
    mute: usize,
}

impl World {
    fn real(&mut self, port: u8) -> Option<&mut Real> {
        self.all.iter_mut().find(|r| r.port == port)
    }

    /// What a device looks like with these values, at this port.
    fn drawn(real: &Real, port: u8, has: &Values) -> InputSnapshot {
        let mut s = real.looks.clone();
        s.peripheral.id = id(port);
        s.plugged = id(port);
        if port > 10 {
            // By its cable: another number, and the name as another part of the device writes it.
            s.ids.1 ^= 1;
        }
        let said = real.offers.iter().filter(|o| has.contains_key(&o.field));
        let said: Vec<_> = said.map(|o| (o.clone(), has[&o.field].clone())).collect();
        let mut settings = settings(&said);
        if said.len() < real.offers.len() {
            let none = Reading::Error(ReadError::NoReply);
            settings.values.insert(InputField::Profile, none);
            settings.offers.clone_from(&real.offers);
        }
        s.settings = Some(settings);
        s
    }

    fn snapshots(&self, who: usize) -> Vec<InputSnapshot> {
        let of = |real: &Real| {
            let state = if real.awake {
                InputState::On
            } else {
                InputState::Off
            };
            let Some((has, old)) = self.read[who].get(&real.port) else {
                let mut s = Self::drawn(real, real.port, &real.has);
                (s.state, s.settings) = (state, None);
                return s;
            };
            let mut s = Self::drawn(real, real.port, has);
            if *old || !real.awake {
                s = away(s, InputState::Off);
                s.state = state;
            }
            s
        };
        self.all.iter().map(of).collect()
    }

    fn read(&mut self, who: usize, port: u8) -> Result<(), ApiError> {
        let real = self.real(port).ok_or(ApiError::DeviceUnknown)?;
        if !real.awake {
            return Err(ApiError::NotConnected);
        }
        let mut has = real.has.clone();
        if self.mute > 0 && has.remove(&InputField::Profile).is_some() {
            self.mute -= 1;
        }
        self.read[who].insert(port, (has, false));
        Ok(())
    }

    /// The device says what it has now, and both programs hear it: as when one reads it again after its own change.
    fn says(&mut self, port: u8) {
        let Some(has) = self.real(port).map(|r| r.has.clone()) else {
            return;
        };
        for read in &mut self.read {
            if let Some((heard, _)) = read.get_mut(&port).filter(|(_, old)| !*old) {
                heard.clone_from(&has);
            }
        }
    }

    fn change(&mut self, number: usize) -> Result<WriteOutcome, ApiError> {
        let (who, port) = (self.asked[number].who, self.asked[number].port);
        let setting = self.asked[number].setting.clone();
        if self.asked[number].dead {
            return Err(ApiError::Shutdown);
        }
        let deaf = std::mem::take(&mut self.deaf);
        let gone = self.real(port).is_none();
        let real = self.all.iter_mut().find(|r| r.ports.contains(&port));
        let real = real.unwrap();
        let offer = real.offers.iter().find(|o| o.field == setting.field());
        assert!(offer.unwrap().takes(&setting), "{setting:?}");
        let was = real.has[&setting.field()].clone();
        let profile = real.in_use;
        let was_ours = real.ours.contains(&(profile, setting.field()));
        if gone || !real.awake {
            // It was tried: a program cannot be sure that nothing came through, so it keeps what was there.
            self.asked[number].came = Some((profile, was, was_ours, false));
            return Err(ApiError::NotConnected);
        }
        if !deaf {
            real.has.insert(setting.field(), setting.clone());
        }
        self.asked[number].came = Some((profile, was, was_ours, !deaf));
        if deaf {
            return Ok(WriteOutcome::NotConfirmed);
        }
        let scene = is_purple(&setting);
        for (reader, read) in self.read.iter_mut().enumerate() {
            // The scene is of the app; `dcx` hears of it as of any other change ([`World::says`]).
            if let Some((has, _)) = read.get_mut(&port).filter(|_| reader == who || scene) {
                has.insert(setting.field(), setting.clone());
            }
        }
        Ok(WriteOutcome::Confirmed)
    }
}

#[derive(Clone, Default)]
struct Bench(Arc<Mutex<World>>);

impl Bench {
    fn with<T>(&self, f: impl FnOnce(&mut World) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn ask(&self, who: usize, id: DeviceId, setting: InputSetting) -> usize {
        self.with(|w| {
            w.asked.push(Asked {
                who,
                port: port_of(id),
                setting,
                came: None,
                dead: false,
            });
            w.asked.len() - 1
        })
    }
}

impl InputService for Bench {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.with(|w| w.snapshots(APP))
    }

    fn connected(&self, _system: &[Peripheral]) -> Vec<ConnectedInput> {
        Vec::new()
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        let bench = self.clone();
        Box::new(move || bench.with(|w| (w.slow == 0).then(|| w.read(APP, port_of(id)))))
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        let (bench, number) = (self.clone(), self.ask(APP, id, setting));
        Box::new(move || Some(bench.with(|w| w.change(number))))
    }

    fn read_keys(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Ok(())))
    }

    fn set_keys(&self, _id: DeviceId, _requested: KeyRequest) -> Answer<WriteOutcome> {
        Box::new(|| None)
    }

    fn read_macros(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Ok(())))
    }

    fn store_macro(
        &self,
        _id: DeviceId,
        _to: KeyPosition,
        _name: &str,
        _new: Macro,
    ) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn give_macro(&self, _id: DeviceId, _to: KeyPosition, _given: MacroId) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn delete_macro(&self, _id: DeviceId, _which: MacroId) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn hide_macro(&self, _id: DeviceId, _which: MacroId) -> Answer<MacroEnd> {
        Box::new(|| None)
    }

    fn choose_copy(&self, _id: DeviceId, _choice: KeyCopyChoice) -> Answer<()> {
        Box::new(|| None)
    }

    fn check(&self, _id: DeviceId) -> Answer<Report> {
        Box::new(|| None)
    }
}

const ALL: [LightEffect; 4] = [
    LightEffect::Off,
    LightEffect::Static,
    LightEffect::Breathing,
    LightEffect::Spectrum,
];

fn lamp(zone: LightZone, effects: &[LightEffect]) -> Offer {
    let limits = Limits::Light {
        effects: effects.to_vec(),
        speeds: 0,
        timed: Vec::new(),
        colours: true,
    };
    can(InputField::Light(zone), limits)
}

fn shows(zone: LightZone, effect: LightEffect, colour: Option<Colour>) -> InputSetting {
    InputSetting::Light(zone, light(effect, colour, None))
}

fn is_purple(setting: &InputSetting) -> bool {
    matches!(setting, InputSetting::Light(_, l) if l.colour == Some(PURPLE))
}

fn is_wave(setting: &InputSetting) -> bool {
    matches!(setting, InputSetting::Light(_, l) if l.effect == LightEffect::Wave)
}

/// The steps of 25 percent that a brightness between two of them goes back to.
fn nearest(setting: &InputSetting) -> InputSetting {
    if let InputSetting::Brightness(zone, 40) = setting {
        InputSetting::Brightness(*zone, 50)
    } else {
        setting.clone()
    }
}

/// Two mice alike, a mouse of another model, a keyboard with a brightness and no Off, and a mouse with stored profiles.
fn bench() -> Bench {
    let red = Some(THEIRS[0]);
    let real = |ports: [u8; 2], name, kind, all: Vec<(Offer, InputSetting)>| Real {
        port: ports[0],
        ports,
        looks: device(ports[0], name, kind, true),
        offers: all.iter().map(|(o, _)| o.clone()).collect(),
        has: all.into_iter().map(|(o, v)| (o.field, v)).collect(),
        other: Values::new(),
        in_use: 0,
        awake: true,
        ours: BTreeSet::new(),
    };
    let twin = |ports, wheel| {
        let (logo, wheel) = (
            shows(LightZone::Logo, LightEffect::Spectrum, None),
            shows(LightZone::Wheel, wheel, red),
        );
        let all = vec![
            (lamp(LightZone::Logo, &ALL), logo),
            (lamp(LightZone::Wheel, &ALL), wheel),
        ];
        real(ports, "Twin mouse", Kind::Mouse, all)
    };
    let waving = shows(LightZone::Logo, LightEffect::Wave, None);
    let still = shows(LightZone::Keys, LightEffect::Static, red);
    let dim = InputSetting::Brightness(LightZone::Keys, 40);
    let choices = can(InputField::Profile, Limits::Choices(vec![0, 1]));
    let logo = |colour| shows(LightZone::Logo, LightEffect::Static, Some(colour));
    let first = vec![
        (choices, InputSetting::Profile(0)),
        (lamp(LightZone::Logo, &ALL), logo(THEIRS[1])),
    ];
    let mut stored = real([5, 15], "Stored mouse", Kind::Mouse, first);
    stored.other = stored.has.clone();
    let second = [InputSetting::Profile(1), logo(THEIRS[2])];
    stored.other.extend(second.map(|v| (v.field(), v)));
    let bench = Bench::default();
    bench.with(|w| {
        w.all = vec![
            twin([1, 11], LightEffect::Static),
            twin([2, 12], LightEffect::Breathing),
            real(
                [3, 13],
                "Other mouse",
                Kind::Mouse,
                vec![(lamp(LightZone::Logo, &ALL), waving)],
            ),
            real(
                [4, 14],
                "Keyboard",
                Kind::Keyboard,
                vec![
                    (lamp(LightZone::Keys, &ALL[1..]), still),
                    (percent_offer(LightZone::Keys, 25), dim),
                ],
            ),
            stored,
        ];
    });
    bench
}

/// What a light was at a port before our first colour there.
#[derive(Debug, Clone, PartialEq)]
enum First {
    Had(InputSetting),
    /// It cannot be set again, and the person said yes to that.
    Wave,
    /// It was one of ours, from the other port: that is not to be called what it had.
    Ours,
}

fn first_of(was: &InputSetting, was_ours: bool) -> First {
    if was_ours {
        First::Ours
    } else if is_wave(was) {
        First::Wave
    } else {
        First::Had(was.clone())
    }
}

/// What the person said to one program.
#[derive(Default)]
struct Said {
    /// Something may go out: they pressed a button that sends, and chose nothing else since.
    may_send: bool,
    /// The lights whose wave, or colour from another port, they gave up: on the page, and for the run that goes.
    yes: BTreeSet<At>,
    run_yes: BTreeSet<At>,
    /// The changes of something else that they saw before they put back.
    seen: Vec<(u8, InputSetting)>,
}

struct Walk {
    dice: Dice,
    bench: Bench,
    rig: Rig,
    dir: PathBuf,
    /// The run of `dcx`, one step at a time, and its hold on the file.
    dcx: Option<Run>,
    store: Store,
    first: BTreeMap<At, First>,
    said: [Said; 2],
    /// How many changes the book has the goal of, and those that did not come yet.
    booked: usize,
    waiting: Vec<(usize, Goal)>,
    /// The lines of each program whose end was looked at.
    ended: [BTreeSet<DeviceId>; 2],
    /// The ports whose lights a scene set since the last run of each program began: its lines can be older than that.
    scened: [BTreeSet<u8>; 2],
    /// Whether the app was sending when the book was last kept.
    sending: bool,
    /// What the person said is one device, and to whom: the program, its port then, its port now, and the profile.
    pairs: Vec<(usize, u8, u8, u8)>,
    seed: u64,
    trace: Vec<String>,
    /// The app ends now: what is confirmed at this moment stays in the file, for nobody is there to take it out.
    ends: bool,
    /// What the walk came by, so that a test can tell that it was not idle.
    pub met: BTreeMap<&'static str, usize>,
}

impl Walk {
    fn new(seed: u64, dir: PathBuf) -> Self {
        let bench = bench();
        let mut rig = Rig::without_pictures(
            "xm4_mock_base_derived.txt",
            ReplayOptions::default(),
            ThemeMode::Dark,
        );
        rig.at("14:31:00");
        rig.use_inputs(InputHub::on(bench.clone()));
        rig.show(Screen::Home);
        let purple = |ports: &[u8], name: &str, zones: &[LightZone]| {
            let of = |port: &u8| {
                let zones = zones.iter();
                let items =
                    zones.map(|z| Item::Input(shows(*z, LightEffect::Static, Some(PURPLE))));
                Part {
                    reach: Reach::Input,
                    model: Some(name.to_owned()),
                    id: Some(id(*port)),
                    items: items.collect(),
                }
            };
            ports.iter().map(of).collect::<Vec<_>>()
        };
        let mut scene = Scene::new(SCENE.to_owned());
        let both = [LightZone::Logo, LightZone::Wheel];
        scene.parts = purple(&[1, 2, 11, 12], "Twin mouse", &both);
        scene
            .parts
            .extend(purple(&[4, 14], "Keyboard", &[LightZone::Keys]));
        scene
            .parts
            .extend(purple(&[5, 15], "Stored mouse", &[LightZone::Logo]));
        rig.core_mut().scenes = SceneHub::with(Library {
            scenes: vec![scene],
            ..Library::default()
        });
        let mut walk = Self {
            dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            bench,
            rig,
            store: Store::new(dir.clone()),
            dir,
            dcx: None,
            first: BTreeMap::new(),
            said: Default::default(),
            booked: 0,
            waiting: Vec::new(),
            ended: Default::default(),
            scened: Default::default(),
            sending: false,
            pairs: Vec::new(),
            ends: false,
            seed,
            trace: Vec::new(),
            met: BTreeMap::new(),
        };
        walk.restart();
        walk.tick();
        walk
    }

    fn fail(&self, why: &str) -> ! {
        let from = self.trace.len().saturating_sub(40);
        let trace = self.trace[from..].join("\n");
        let file = std::fs::read_to_string(self.dir.join(dc_api::one_colour::FILE));
        let file = file.unwrap_or_default();
        panic!(
            "walk {}: {why}\nbook: {:?}\nfile: {file}\n{trace}",
            self.seed, self.first
        );
    }

    fn check(&self, well: bool, why: &str) {
        if !well {
            self.fail(why);
        }
    }

    fn note(&mut self, what: &'static str) {
        *self.met.entry(what).or_default() += 1;
    }

    // What the programs do.

    fn restart(&mut self) {
        // What was asked of a device goes out before the program is gone.
        for (number, _) in self.waiting.clone() {
            if self.bench.with(|w| w.asked[number].who) == APP {
                let _ = self.bench.with(|w| w.change(number));
                self.bench.with(|w| w.asked[number].dead = true);
            }
        }
        self.ends = true;
        self.keep_book();
        self.ends = false;
        let repaint: dc_api::Repaint = Arc::new(|| {});
        self.rig.core_mut().one_colour = OneColour::start(self.dir.clone(), repaint);
        self.said[APP] = Said {
            run_yes: std::mem::take(&mut self.said[APP].run_yes),
            seen: std::mem::take(&mut self.said[APP].seen),
            ..Said::default()
        };
        self.ended[APP].clear();
        self.new_run();
    }

    /// The app goes on until it waits for something other than its own disk.
    fn tick(&mut self) {
        for _ in 0..20_000 {
            self.rig.core_mut().tick();
            self.keep_book();
            if !self.rig.core().one_colour.waits_for_disk() {
                return;
            }
            std::thread::sleep(Duration::from_micros(50));
        }
        self.fail("the disk never answers");
    }

    fn does(&mut self, intent: OneIntent) {
        self.rig.core_mut().one_colour_does(intent);
    }

    fn step_of(&self) -> Step {
        self.rig.core().one_colour.step()
    }

    fn list(&self, who: usize) -> Vec<InputSnapshot> {
        self.bench.with(|w| w.snapshots(who))
    }

    /// One thing of the run of `dcx`.
    fn step_dcx(&mut self) {
        let Some(mut run) = self.dcx.take() else {
            return;
        };
        let now = self.rig.core().now().0;
        match run.due(&self.list(DCX), now) {
            Some(Do::Keep(edits)) => {
                run.was_kept(self.store.edit(&edits));
                if edits.len() == 1 && run.turn().is_some() {
                    if run.goal() != Goal::Back && self.dice.one_in(12) {
                        return self.killed_after_the_note(&run, &format!("{edits:?}"));
                    }
                    // The change follows at once.
                    self.dcx = Some(run);
                    return self.step_dcx();
                }
            }
            Some(Do::Read(id)) => {
                let read = self.bench.with(|w| w.read(DCX, port_of(id)));
                run.was_read(id, &read, &self.list(DCX));
            }
            Some(Do::Set(id, setting)) => {
                let number = self.bench.ask(DCX, id, setting);
                self.dcx = Some(run);
                self.keep_book();
                run = self.dcx.take().unwrap();
                let answer = self.bench.with(|w| w.change(number));
                run.answered(id, &answer, &self.list(DCX), now);
                if run.goal() == Goal::Back && answer == Ok(WriteOutcome::Confirmed) {
                    // It is taken out of the file at once.
                    self.dcx = Some(run);
                    return self.step_dcx();
                }
            }
            Some(Do::Tell(..)) => panic!("every device here says what it has"),
            None => self.check(run.done(), "dcx is stuck"),
        }
        let done = run.done();
        self.dcx = Some(run);
        self.keep_book();
        if done {
            self.dcx = None;
            self.store.end();
        }
    }

    /// `dcx` ends after it has noted a light and before it changes it. What it noted is what the light has now.
    fn killed_after_the_note(&mut self, run: &Run, noted: &str) {
        self.trace.push("dcx: killed after a note".to_owned());
        self.note("killed after a note");
        self.store.end();
        let kept = Kept::load(&self.dir).unwrap();
        let line = run.lines().iter().find(|l| Some(l.id) == run.turn());
        let line = line.unwrap();
        let port = port_of(line.id);
        // The note has this light's change.
        let next = |t: &&InputSetting| noted.contains(&format!("becomes: {t:?}"));
        let field = line.targets.iter().find(next).map(InputSetting::field);
        if let Some(field) = field {
            let (profile, ours) = self.bench.with(|w| {
                let real = w.all.iter().find(|r| r.ports.contains(&port)).unwrap();
                (real.in_use, real.ours.contains(&(real.in_use, field)))
            });
            let at = (port, profile, field);
            let first = first_of(&self.has(at), ours);
            if !self.first.contains_key(&at) && self.is_kept(&kept, at, &first) {
                self.first.insert(at, first);
            }
        }
        self.keep_book();
    }

    // The book.

    /// Takes in what was asked, what came of it, and how lines ended.
    fn keep_book(&mut self) {
        let sending = self.step_of() == Step::Sending;
        if sending && !self.sending {
            // It was asked for while a scene was put on, and begins after that.
            self.scened[APP].clear();
        }
        self.sending = sending;
        let goals = [
            self.rig.core().one_colour.run().map(Run::goal),
            self.dcx.as_ref().map(Run::goal),
        ];
        let asked = self.bench.with(|w| {
            let new = w.asked[self.booked..].iter();
            let new = new.map(|a| (a.who, a.port, a.setting.clone()));
            new.collect::<Vec<_>>()
        });
        for (who, port, setting) in asked {
            let number = self.booked;
            self.booked += 1;
            // A run can put back what the scene had set before.
            let run = self.rig.core().one_colour.run().and_then(Run::asked);
            let of_run = who == DCX || run == Some(Do::Set(id(port), setting.clone()));
            if is_purple(&setting) && !of_run {
                self.note("scene");
                self.trace.push(format!("  the scene sets {port}"));
                self.scened.iter_mut().for_each(|s| {
                    s.insert(port);
                });
                continue;
            }
            self.check(
                who == DCX || !self.scened[APP].contains(&port),
                "the run goes on with a device that a scene has set since",
            );
            self.trace
                .push(format!("  {who} sends {setting:?} to {port}"));
            self.check(
                self.said[who].may_send,
                "something goes out after the person chose something else",
            );
            self.waiting.push((number, goals[who].unwrap()));
        }
        for (number, goal) in std::mem::take(&mut self.waiting) {
            let came = self.bench.with(|w| {
                let a = &w.asked[number];
                (a.who, a.port, a.setting.clone(), a.came.clone())
            });
            match came {
                (_, _, _, None) => self.waiting.push((number, goal)),
                (who, port, setting, Some((profile, was, was_ours, taken))) => {
                    let at = (port, profile, setting.field());
                    match goal {
                        Goal::Set(_) => self.coloured(who, at, &was, was_ours, taken),
                        Goal::Back => self.put_back(who, at, &setting, &was, was_ours, taken),
                    }
                }
            }
        }
        self.scene_took();
        for who in [APP, DCX] {
            self.look_at_ends(who);
        }
        self.look_at_file();
    }

    /// What a scene set is the person's.
    fn scene_took(&mut self) {
        self.bench.with(|w| {
            for real in &mut w.all {
                let (has, in_use) = (&real.has, real.in_use);
                real.ours
                    .retain(|(p, f)| *p != in_use || !is_purple(&has[f]));
            }
        });
    }

    /// The book has nothing of this light any more. It is still ours while the book has it for the other port.
    fn release(&mut self, at: At) {
        self.first.remove(&at);
        let ports = self.bench.with(|w| {
            let real = w.all.iter().find(|r| r.ports.contains(&at.0));
            real.unwrap().ports
        });
        let left = |port: &u8| self.first.contains_key(&(*port, at.1, at.2));
        if !ports.iter().any(left) {
            self.mark(at, false);
        }
    }

    fn mark(&self, (port, profile, field): At, ours: bool) {
        self.bench.with(|w| {
            // By the port where it is: it can have been moved since.
            if let Some(real) = w.all.iter_mut().find(|r| r.ports.contains(&port)) {
                if ours {
                    real.ours.insert((profile, field));
                } else {
                    real.ours.remove(&(profile, field));
                }
            }
        });
    }

    fn coloured(&mut self, who: usize, at: At, was: &InputSetting, was_ours: bool, taken: bool) {
        self.note("coloured");
        let new = !self.first.contains_key(&at);
        // Our colour can also be the very one that it had at its other port before.
        let had_it = |((port, _, field), first): (&At, &First)| {
            let same = self.bench.with(|w| {
                let real = w.all.iter().find(|r| r.ports.contains(&at.0));
                real.unwrap().ports.contains(port)
            });
            same && *field == at.2 && *first == First::Had(was.clone())
        };
        let was_ours = was_ours && !(new && self.first.iter().any(had_it));
        let from_other_port = was_ours && new;
        if is_wave(was) || (from_other_port && matches!(was, InputSetting::Light(..))) {
            let what = if from_other_port { "moved" } else { "wave" };
            self.note(what);
            self.check(
                self.said[who].run_yes.contains(&at),
                &format!(
                    "a light that cannot be put back was changed without a yes: {at:?} {was:?}"
                ),
            );
        }
        if new {
            self.first.insert(at, first_of(was, was_ours));
        }
        if taken {
            self.said[who].run_yes.remove(&at);
            self.mark(at, true);
        }
    }

    fn put_back(
        &mut self,
        who: usize,
        at: At,
        setting: &InputSetting,
        was: &InputSetting,
        was_ours: bool,
        taken: bool,
    ) {
        self.note("put back");
        self.said_the_same(|(by, _, is, _)| (by, is) == (who, at.0));
        match self.first.get(&at) {
            None => self.fail("something is put back that nobody changed"),
            Some(First::Had(had)) => self.check(
                had == setting || nearest(had) == *setting,
                &format!("{setting:?} is put back, and it had {had:?}"),
            ),
            // It cannot be told from the person's own brightness.
            Some(First::Ours) if matches!(at.2, InputField::Brightness(_)) => {}
            Some(first @ (First::Wave | First::Ours)) => {
                self.fail(&format!("{setting:?} is put back for {first:?}"));
            }
        }
        if !was_ours && was != setting {
            self.check(
                self.said[who].seen.contains(&(at.0, was.clone())),
                &format!("{was:?} of something else was undone, and nobody was asked"),
            );
        }
        if taken {
            if !self.ends {
                self.first.remove(&at);
            }
            self.mark(at, false);
        }
    }

    /// Every line that ended says what is so.
    fn look_at_ends(&mut self, who: usize) {
        if who == APP && !matches!(self.step_of(), Step::Sending | Step::Ended(_)) {
            // The page does not show the last run any more.
            self.ended[APP].clear();
            return;
        }
        let run = if who == APP {
            self.rig.core().one_colour.run()
        } else {
            self.dcx.as_ref()
        };
        let Some(run) = run else { return };
        let goal = run.goal();
        let new = run
            .lines()
            .iter()
            .filter(|l| matches!(l.state, State::Ended(_)) && !self.ended[who].contains(&l.id));
        let new: Vec<_> = new
            .map(|l| {
                (
                    l.id,
                    l.outcome(goal).unwrap(),
                    l.targets.clone(),
                    l.is_well(),
                )
            })
            .collect();
        for (id, said, targets, well) in new {
            self.ended[who].insert(id);
            let port = port_of(id);
            // What a device did not say, because it slept, nobody can know.
            let heard = self.bench.with(|w| {
                let awake = w.real(port).is_some_and(|r| r.awake);
                awake && w.read[who].get(&port).is_some_and(|(_, old)| !*old)
            });
            // A scene comes right behind the last change of a run, whose end is told a moment later.
            if !well || !heard || self.scened[who].contains(&port) {
                continue;
            }
            let real = self
                .bench
                .with(|w| w.real(port).map(|r| (r.in_use, r.has.clone())));
            let Some((in_use, has)) = real else { continue };
            for target in &targets {
                self.check(
                    has[&target.field()] == *target,
                    &format!("{said:?}, and it has {has:?}"),
                );
            }
            if goal != Goal::Back {
                self.note("confirmed");
                continue;
            }
            self.note("as before");
            let lost = |((p, profile, field), first): (&At, &First)| {
                (*p, *profile) == (port, in_use) && *first == First::Wave && !is_wave(&has[field])
            };
            let left = self.first.iter().any(lost);
            self.check(
                !left || said.contains("could not be kept"),
                &format!("{said:?} says nothing of the wave"),
            );
        }
    }

    /// Whether the file has this.
    fn is_kept(&self, kept: &Kept, (port, profile, field): At, first: &First) -> bool {
        let probe = self.bench.with(|w| {
            let real = w.all.iter().find(|r| r.ports.contains(&port)).unwrap();
            World::drawn(real, port, real.values(profile))
        });
        let (targets, said) = match plan_back(&probe, kept) {
            Plan::Does(deed) | Plan::Tells(deed) => (deed.targets, deed.line),
            Plan::Nothing { targets, line, .. } => (targets, line),
            Plan::LeftOut(why) => (Vec::new(), why),
            Plan::NotRead => panic!("it was read"),
        };
        let target = targets.iter().find(|t| t.field() == field);
        match first {
            First::Had(had) => {
                // One of our colours, given up at another port or the twin's: the app cannot tell, and says so.
                let like_ours = matches!(had, InputSetting::Light(_, l)
                    if l.effect == LightEffect::Off || l.colour.is_some_and(|c| OURS.contains(&c)));
                target.is_some_and(|t| t == had || *t == nearest(had))
                    || (like_ours && said.contains("is not known here"))
            }
            First::Wave => target.is_some_and(is_wave) || said.contains("could not be kept"),
            First::Ours => {
                // A full brightness cannot be told from the person's own.
                let vague = matches!(field, InputField::Brightness(_));
                self.check(
                    target.is_none() || vague,
                    &format!("a colour of ours counts as what {port} had: {target:?}"),
                );
                true
            }
        }
    }

    fn has(&self, (port, profile, field): At) -> InputSetting {
        self.bench.with(|w| {
            let real = w.all.iter().find(|r| r.ports.contains(&port));
            real.unwrap().values(profile)[&field].clone()
        })
    }

    /// What was before our first colour is in the file, or the light has it again.
    fn look_at_file(&mut self) {
        let kept = Kept::load(&self.dir).unwrap();
        // Whether the file has one of the pairs under its port now yet.
        let moved = |(_, was, _, profile): &(usize, u8, u8, u8)| {
            let mut first = self.first.iter();
            first.any(|(at, first)| {
                (at.0, at.1) == (*was, *profile) && !self.is_kept(&kept, *at, first)
            })
        };
        let moved: Vec<_> = self.pairs.iter().copied().filter(moved).collect();
        self.said_the_same(|pair| moved.contains(&pair));
        for (at, first) in self.first.clone() {
            let now = self.has(at);
            let again = match &first {
                // The nearest is all that a put back can do.
                First::Had(had) => now == *had || now == nearest(had),
                First::Wave => is_wave(&now),
                First::Ours => false,
            };
            if self.is_kept(&kept, at, &first) {
                continue;
            }
            if self.pairs.iter().any(|(_, was, ..)| *was == at.0) {
                // It is kept at the port where the person said that this device is now.
                self.said_the_same(|(_, was, ..)| was == at.0);
                return self.look_at_file();
            }
            self.check(again, &format!("{at:?} had {first:?}, and that is lost"));
            self.release(at);
        }
    }

    /// The file has it now that these are one device.
    fn said_the_same(&mut self, which: impl Fn((usize, u8, u8, u8)) -> bool) {
        let (now, later) = self.pairs.iter().copied().partition(|p| which(*p));
        self.pairs = later;
        let now: Vec<(usize, u8, u8, u8)> = now;
        for (_, was, is, profile) in now {
            self.note("the same");
            for (at, first) in self.first.clone() {
                let to = (is, profile, at.2);
                let free = matches!(self.first.get(&to), None | Some(First::Ours));
                if (at.0, at.1) == (was, profile) && free {
                    self.first.remove(&at);
                    self.first.insert(to, first);
                }
            }
        }
    }

    // What the person does.

    fn wish(&mut self) -> Wish {
        if self.dice.one_in(3) {
            Wish::Off
        } else {
            Wish::Colour(self.dice.of(&OURS))
        }
    }

    /// Something else was chosen: nothing may go out, and no yes counts any more.
    fn chose(&mut self) {
        self.said[APP].may_send = false;
        self.said[APP].yes.clear();
    }

    /// The app's last run is gone, and with it what was said of which device is which. Until then it can be tried again.
    fn new_run(&mut self) {
        self.pairs.retain(|(who, ..)| *who != APP);
    }

    /// The lights that `deed` would lose, which the person says yes to.
    fn lost(one: &InputSnapshot, loses: &Losses, plan: &Plan) -> Vec<At> {
        let Plan::Does(deed) = plan else {
            return Vec::new();
        };
        assert_eq!(*loses, deed.loses);
        let port = port_of(one.peripheral.id);
        let profile = &one.settings.as_ref().unwrap().values;
        let profile = profile.get(&InputField::Profile).and_then(Reading::value);
        let profile = profile.map_or(0, |p| u8::from(*p.shown() == InputSetting::Profile(1)));
        let gone =
            |c: &&dc_api::one_colour::Change| c.before.as_ref().is_some_and(|b| !b.goes_back());
        let gone = deed.changes.iter().filter(gone);
        gone.map(|c| (port, profile, c.becomes.field())).collect()
    }

    fn on_the_page(&mut self) {
        let sending = self.step_of() == Step::Sending;
        match self.dice.next(10) {
            0 | 1 if !sending => {
                let wish = self.wish();
                self.trace.push(format!("app: chooses {wish:?}"));
                self.chose();
                self.does(OneIntent::Choose(wish));
            }
            2 | 3 => self.says_yes(),
            4..=6 if !sending && self.step_of() == Step::Before => self.send(),
            7 if !sending => {
                self.trace.push("app: looks again".to_owned());
                self.chose();
                self.does(OneIntent::Look);
            }
            8 if matches!(self.step_of(), Step::Ended(_)) => {
                self.trace.push("app: again".to_owned());
                // The yes of this run still counts for what it did not change.
                self.said[APP].may_send = true;
                let run = self.rig.core().one_colour.run();
                let lines = run.into_iter().flat_map(Run::lines);
                let failed = lines.filter(|l| !l.is_well()).map(|l| l.id);
                for id in failed.collect::<Vec<_>>() {
                    self.ended[APP].remove(&id);
                }
                self.said[APP].seen.clear();
                self.scened[APP].clear();
                self.does(OneIntent::Again);
            }
            _ => {
                self.trace.push("app: stop after this one".to_owned());
                self.does(OneIntent::Stop);
            }
        }
    }

    /// Turns on every device that would lose something.
    fn says_yes(&mut self) {
        let sending = self.step_of() == Step::Sending;
        self.trace.push("app: a yes for all".to_owned());
        let kept = self.rig.core().one_colour.kept();
        let kept = kept.and_then(|k| k.clone().ok()).unwrap_or_default();
        let Some(wish) = self.rig.core().one_colour.wish() else {
            return;
        };
        for one in self.list(APP) {
            let told = plan(&one, wish, &kept);
            let Plan::Does(deed) = &told else { continue };
            let loses = deed.loses.clone();
            if sending || loses.is_empty() {
                continue;
            }
            self.said[APP].yes.extend(Self::lost(&one, &loses, &told));
            self.does(OneIntent::Turn(one.peripheral.id, true, loses));
        }
    }

    fn send(&mut self) {
        if self.dice.one_in(2) {
            self.says_yes();
        }
        let page = &self.rig.core().one_colour;
        let (Some(wish), Some(Ok(kept))) = (page.wish(), page.kept()) else {
            return;
        };
        let goes = |s: &InputSnapshot| match plan(s, wish, kept) {
            Plan::Does(d) | Plan::Tells(d) => page.is_on(s.peripheral.id, &d.loses),
            Plan::NotRead | Plan::LeftOut(_) | Plan::Nothing { .. } => false,
        };
        let list = self.list(APP);
        let list = list.iter().filter(|s| goes(s));
        let list: Vec<_> = list
            .map(|s| (s.peripheral.id, s.peripheral.name.clone().unwrap()))
            .collect();
        if list.is_empty() {
            return;
        }
        self.trace
            .push(format!("app: sends {wish:?} to {}", list.len()));
        self.said[APP].may_send = true;
        self.said[APP].run_yes = std::mem::take(&mut self.said[APP].yes);
        self.scened[APP].clear();
        self.new_run();
        self.does(OneIntent::Send(list));
    }

    /// Everything that `kept` can undo of something else, as the person is shown it.
    fn shown(&self, who: usize, kept: &Kept) -> Vec<(u8, InputSetting)> {
        let list = self.list(who);
        let of = |s: &InputSnapshot| {
            let port = port_of(s.peripheral.id);
            let all = changes_elsewhere(s, kept).into_iter();
            all.map(|e| (port, e)).collect::<Vec<_>>()
        };
        list.iter().flat_map(of).collect()
    }

    fn puts_back(&mut self) {
        match self.step_of() {
            Step::Sending => {}
            Step::AskBack if self.dice.one_in(4) => {
                self.trace.push("app: does not put back".to_owned());
                self.chose();
                self.does(OneIntent::Cancel);
            }
            Step::AskBack => {
                self.trace.push("app: puts back all the same".to_owned());
                let kept = self.rig.core().one_colour.kept().unwrap().clone().unwrap();
                self.new_run();
                let pairs = self.truly_same(APP, self.rig.core().may_be_same());
                for pair in &pairs {
                    self.does(OneIntent::Same(pair.was, pair.is, true));
                }
                let edits: Vec<_> = pairs.into_iter().map(|p| p.edit).collect();
                self.said[APP].seen = self.shown(APP, &kept.with(&edits));
                self.said[APP].may_send = true;
                self.ended[APP].clear();
                self.scened[APP].clear();
                self.note("asked");
                self.does(OneIntent::PutBackNow);
            }
            Step::Before | Step::AskForget | Step::Ended(_) => {
                self.trace.push("app: put back".to_owned());
                if self.dice.one_in(3) {
                    self.bench.with(|w| w.slow = 8);
                }
                self.chose();
                self.said[APP].seen.clear();
                self.said[APP].may_send = true;
                self.ended[APP].clear();
                self.scened[APP].clear();
                self.does(OneIntent::PutBack);
            }
        }
    }

    /// Those of `pairs` that are one device in truth, each once: the person knows. At times they do not say so.
    fn truly_same(&mut self, who: usize, pairs: Vec<MayBeSame>) -> Vec<MayBeSame> {
        let mut taken = BTreeSet::new();
        let mut same = Vec::new();
        for pair in pairs {
            let (was, is) = (port_of(pair.was), port_of(pair.is));
            let real = self.bench.with(|w| {
                let real = w.all.iter().find(|r| r.ports.contains(&is)).unwrap();
                real.ports.contains(&was).then_some(real.in_use)
            });
            let Some(profile) = real else { continue };
            if self.dice.one_in(4) || !taken.insert(is) {
                continue;
            }
            self.pairs.push((who, was, is, profile));
            same.push(pair);
        }
        same
    }

    /// What was shown is given up: what is gone from the file then was given up by the person.
    fn gave_up(&mut self, shown: &Kept) {
        self.note("given up");
        let kept = Kept::load(&self.dir).unwrap();
        for (at, first) in self.first.clone() {
            let had = shown.devices().iter().any(|(i, _)| *i == id(at.0));
            if had && (first == First::Ours || !self.is_kept(&kept, at, &first)) {
                self.release(at);
            }
        }
    }

    fn forgets(&mut self) {
        if self.dice.one_in(2) {
            self.trace.push("dcx: forget".to_owned());
            let shown = Kept::load(&self.dir).unwrap();
            let edit = dc_api::one_colour::Edit::forget(shown.clone());
            // Not while a run goes.
            if Store::new(self.dir.clone()).edit(&[edit]).is_ok() {
                self.gave_up(&shown);
            }
            return;
        }
        let kept = self.rig.core().one_colour.kept().cloned();
        if let (Some(Ok(shown)), false) = (kept, self.step_of() == Step::Sending) {
            self.trace.push("app: forget".to_owned());
            self.chose();
            self.does(OneIntent::Forget);
            self.does(OneIntent::ForgetNow);
            // The thread that has the file is done before the book looks at it.
            while self.rig.core().one_colour.waits_for_disk() {
                std::thread::sleep(Duration::from_micros(50));
                self.rig.core_mut().one_colour_polls();
            }
            if self.rig.core().one_colour.kept().is_some_and(Result::is_ok) {
                self.gave_up(&shown);
            }
        }
    }

    fn starts_dcx(&mut self) {
        if self.dcx.is_some() {
            if self.dice.one_in(6) {
                self.trace.push("dcx: killed".to_owned());
                self.keep_book();
                self.dcx = None;
                self.store.end();
            }
            return;
        }
        for port in self
            .bench
            .with(|w| w.all.iter().map(|r| r.port).collect::<Vec<_>>())
        {
            let _ = self.bench.with(|w| w.read(DCX, port));
        }
        let (list, named) = (self.list(DCX), self.dice.one_in(2));
        let kept = Kept::load(&self.dir).unwrap();
        // What was said to the last one and not written down is forgotten.
        self.pairs.retain(|(who, ..)| *who != DCX);
        let mut said = Said {
            may_send: true,
            ..Said::default()
        };
        self.ended[DCX].clear();
        self.scened[DCX].clear();
        let run = if self.dice.one_in(2) {
            let wish = self.wish();
            self.trace
                .push(format!("dcx: {wish:?}, yes to all: {named}"));
            let (mut go, mut agreed) = (Vec::new(), BTreeMap::new());
            for one in &list {
                let told = plan(one, wish, &kept);
                let Plan::Does(deed) = &told else { continue };
                if !named && !deed.loses.is_empty() {
                    continue;
                }
                let id = one.peripheral.id;
                let given_up = Self::lost(one, &deed.loses, &told);
                said.run_yes.extend(given_up);
                agreed.insert(id, deed.loses.clone());
                go.push((id, one.peripheral.name.clone().unwrap()));
            }
            Run::new(wish, &go, &agreed, kept)
        } else {
            self.trace
                .push(format!("dcx: put back, yes to all: {named}"));
            let (mut go, mut seen) = (Vec::new(), BTreeMap::new());
            let pairs = if named {
                self.truly_same(DCX, may_be_same(&list, &kept))
            } else {
                Vec::new()
            };
            let same: Vec<_> = pairs.into_iter().map(|p| p.edit).collect();
            let kept = kept.with(&same);
            for (id, model) in kept.devices() {
                let one = list.iter().find(|s| s.peripheral.id == id);
                let changes = one.map_or_else(Vec::new, |s| changes_elsewhere(s, &kept));
                if changes.is_empty() || named {
                    go.push((id, model.to_owned()));
                    seen.insert(id, changes);
                }
            }
            if named {
                said.seen = self.shown(DCX, &kept);
            }
            Run::back(kept, &go, &seen).after(same)
        };
        self.said[DCX] = said;
        self.dcx = Some(run);
    }

    /// Whether a change for this port is on its way. Nobody can tell a change of something else in that moment.
    fn on_its_way(&self, port: u8) -> bool {
        self.bench.with(|w| {
            let waits = |(number, _): &(usize, Goal)| w.asked[*number].port == port;
            self.waiting.iter().any(waits)
        })
    }

    /// Whether a program is at this device, between its reading and its last change.
    fn in_turn(&self, port: u8) -> bool {
        let app = self.rig.core().one_colour.run().and_then(Run::turn);
        let dcx = self.dcx.as_ref().and_then(Run::turn);
        [app, dcx].contains(&Some(id(port)))
    }

    /// Something happens to a device, or to its lights, that no colour of ours did.
    fn meanwhile(&mut self) {
        // Rather to the one whose turn it is.
        let ports = self
            .bench
            .with(|w| w.all.iter().map(|r| r.port).collect::<Vec<_>>());
        let at = ports.iter().position(|p| self.in_turn(*p));
        let which = self.dice.next(ports.len());
        let which = at.filter(|_| self.dice.one_in(2)).unwrap_or(which);
        let port = ports[which];
        if self.on_its_way(port) {
            self.bench.with(|w| w.deaf = true);
            return;
        }
        let kind = self.dice.next(9);
        let theirs = self.dice.of(&THEIRS);
        let zone = self.dice.next(2);
        let turn = self.in_turn(port);
        if turn && kind > 3 {
            self.note("changed in its turn");
        }
        let trace = self.bench.with(|w| {
            if kind == 0 {
                w.deaf = zone == 0;
                w.slow = zone * 6;
                w.mute = zone * 2;
                return "the next change is ignored, or the answers take a while".to_owned();
            }
            let real = &mut w.all[which];
            match kind {
                1 | 2 => {
                    // It sleeps for a short time only.
                    real.awake = !real.awake || kind == 2;
                    for read in &mut w.read {
                        if let Some((_, old)) = read.get_mut(&port) {
                            *old = true;
                        }
                    }
                    format!("{port} sleeps or wakes")
                }
                3 => {
                    real.port = real.ports[usize::from(port == real.ports[0])];
                    for read in &mut w.read {
                        read.remove(&port);
                    }
                    format!("{port} is plugged in at its other port")
                }
                4 | 5 if !real.other.is_empty() => {
                    std::mem::swap(&mut real.has, &mut real.other);
                    real.in_use ^= 1;
                    let said = format!("{port} uses its stored profile {}", real.in_use);
                    if turn {
                        w.says(port);
                    }
                    said
                }
                _ => {
                    let fields = real.lights();
                    let field = fields[zone % fields.len()];
                    let new = if let InputField::Light(zone) = field {
                        if which == 2 && kind < 6 {
                            shows(zone, LightEffect::Wave, None)
                        } else {
                            shows(zone, LightEffect::Static, Some(theirs))
                        }
                    } else {
                        InputSetting::Brightness(LightZone::Keys, 40)
                    };
                    let said = format!("{port}: something else sets {new:?}");
                    real.has.insert(field, new);
                    real.ours.remove(&(real.in_use, field));
                    // What a device says between two changes is heard; else it is heard at the next reading.
                    if turn {
                        w.says(port);
                    }
                    said
                }
            }
        });
        self.trace.push(trace);
    }

    fn step(&mut self) {
        self.bench.with(|w| w.slow = w.slow.saturating_sub(1));
        match self.dice.next(40) {
            0..=8 | 37.. => self.on_the_page(),
            9..=11 => self.puts_back(),
            12 if self.dice.one_in(5) => self.forgets(),
            13 | 14 => {
                let sending = self.step_of() == Step::Sending;
                let route = self
                    .dice
                    .of(&[Route::Home, Route::OneColour, Route::OneColour]);
                self.trace.push(format!("app: goes to {route:?}"));
                if !sending && *self.rig.core().route() != route {
                    self.chose();
                }
                self.rig.core_mut().go(route);
            }
            15 if self.dice.one_in(3) => {
                if self.dice.one_in(2) {
                    self.trace.push("app: the scene".to_owned());
                    self.chose();
                    self.rig.core_mut().scene_by_hand(SCENE);
                } else {
                    self.trace.push("a program: the scene".to_owned());
                    self.note("by a program");
                    self.rig.core_mut().scene_by_program(SCENE);
                }
            }
            16 if self.dice.one_in(3) => {
                self.trace.push("app: starts again".to_owned());
                self.restart();
            }
            17..=20 => self.starts_dcx(),
            21..=25 => self.meanwhile(),
            26..=32 => self.step_dcx(),
            _ => {}
        }
        self.keep_book();
        self.tick();
    }
}

fn walk(seed: u64, steps: usize) -> BTreeMap<&'static str, usize> {
    let dir = tempfile::tempdir().unwrap();
    let mut walk = Walk::new(seed, dir.path().to_owned());
    for _ in 0..steps {
        walk.step();
    }
    walk.met
}

#[test]
fn what_was_before_is_never_lost() {
    let threads = 4_u64;
    let met = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for thread in 0..threads {
            let met = &met;
            scope.spawn(move || {
                for seed in (1..=90).filter(|s| s % threads == thread) {
                    for (what, n) in walk(seed, 400) {
                        *met.lock().unwrap().entry(what).or_insert(0) += n;
                    }
                }
            });
        }
    });
    let met = met.into_inner().unwrap();
    for what in [
        "coloured",
        "put back",
        "as before",
        "asked",
        "wave",
        "moved",
        "given up",
        "scene",
        "confirmed",
        "changed in its turn",
        "by a program",
        "the same",
        "killed after a note",
    ] {
        assert!(met.get(what).is_some_and(|n| *n > 10), "{what}: {met:?}");
    }
}
