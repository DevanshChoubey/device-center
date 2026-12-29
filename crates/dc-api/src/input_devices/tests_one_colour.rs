//! One colour on several devices at once, through the whole service with the real conversations: a Razer mouse, a
//! keyboard that speaks VIA, a keyboard with the chip of `MonsGeek` and Akko, and a Logitech mouse with stored profiles.
//! All are synthetic, built from what `docs/input-id-audit.md` and `docs/research/input/` say of real ones: these tests
//! are about what goes out, in which order, and what is said of it.

use std::path::Path;

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find, keys::MOST_A_DAY};
use dc_transport::input::{HidError, InputLink};

use super::tests_logitech::{Mouse as Hero, sealed};
use super::tests_razer::{Mood, Mouse as Basilisk};
use super::tests_via::Keyboard as Via;
use super::*;
use crate::one_colour::{
    Do, End, Goal, Kept, Losses, Plan, Run, State, Store, Wish, changed_elsewhere,
    changes_elsewhere, has_light, plan,
};

const BLUE: Colour = Colour {
    r: 0x2F,
    g: 0x6B,
    b: 0xFF,
};

/// A keyboard of the newer command set on its cable: its model number, its profile and its light.
#[derive(Clone)]
struct Board(Arc<Mutex<(u32, [u8; 7])>>);

impl Board {
    /// The light: effect, speed, brightness, which colours, red, green, blue.
    fn new(id: u32, light: [u8; 7]) -> Self {
        Self(Arc::new(Mutex::new((id, light))))
    }

    fn light(&self) -> [u8; 7] {
        self.0.lock().unwrap().1
    }

    fn respond(&self, sent: &[u8]) -> Vec<u8> {
        let mut state = self.0.lock().unwrap();
        let mut answer = vec![sent[0]];
        match sent[0] {
            0x8F => answer.extend(state.0.to_le_bytes()),
            0x87 => {
                answer.extend(state.1);
                // What nobody knows the meaning of.
                answer.extend([0xC5; 9]);
            }
            0x07 => state.1.copy_from_slice(&sent[1..8]),
            0x89 => answer.extend([0, 0, 0, 0, 1]),
            0x86 | 0x83 => answer.push(4),
            0x84 => answer.push(1),
            0x91 => answer.extend([0, 0, 0, 0, 0, 0, 0, 120, 0, 120, 0, 0x90, 6, 0x90, 6]),
            _ => answer = sent.to_vec(),
        }
        answer.resize(sent.len(), 0);
        answer
    }
}

struct Wire(Board, Vec<u8>);

impl InputLink for Wire {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.respond(frame.bytes());
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

impl InputBus for Board {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let ids = (0x3151, 0x502D);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: b"board".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Wire(self.clone(), Vec::new())))
    }
}

/// Whether a report is the one that something happens at.
type Cue = fn(&[u8]) -> bool;

/// One device of the desk, and what happens to it.
struct Member {
    bus: Mutex<Box<dyn InputBus>>,
    /// Every report it got.
    got: Mutex<Vec<Vec<u8>>>,
    /// It is pulled out when it gets a report that starts so.
    pulled_at: Mutex<Option<Cue>>,
    gone: AtomicBool,
    /// How long each of its answers takes.
    slow: Duration,
}

/// Several devices on one computer.
#[derive(Clone)]
struct Desk(Arc<Vec<Arc<Member>>>);

fn member(bus: impl InputBus + 'static) -> Arc<Member> {
    slow(bus, Duration::ZERO)
}

fn slow(bus: impl InputBus + 'static, slow: Duration) -> Arc<Member> {
    Arc::new(Member {
        bus: Mutex::new(Box::new(bus)),
        got: Mutex::default(),
        pulled_at: Mutex::default(),
        gone: AtomicBool::new(false),
        slow,
    })
}

struct Cable(Arc<Member>, Box<dyn InputLink>);

impl InputLink for Cable {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame.bytes();
        if self.0.pulled_at.lock().unwrap().is_some_and(|at| at(bytes)) {
            self.0.gone.store(true, Ordering::Relaxed);
        }
        if self.0.gone.load(Ordering::Relaxed) {
            return Err(HidError::Unplugged);
        }
        self.0.got.lock().unwrap().push(bytes.to_vec());
        self.1.send(frame)
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        std::thread::sleep(self.0.slow);
        self.1.fetch()
    }
}

impl Desk {
    fn all(&self) -> Vec<(Interface, Arc<Member>)> {
        let here = |m: &&Arc<Member>| !m.gone.load(Ordering::Relaxed);
        let of = |m: &Arc<Member>| {
            (
                m.bus.lock().unwrap().interfaces().unwrap().remove(0),
                m.clone(),
            )
        };
        self.0.iter().filter(here).map(of).collect()
    }
}

impl InputBus for Desk {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(self.all().into_iter().map(|(i, _)| i).collect())
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        let mut all = self.all().into_iter();
        let (_, member) = all
            .find(|(i, _)| i.identity == interface.identity)
            .ok_or(HidError::Unplugged)?;
        let link = member.bus.lock().unwrap().open(interface)?;
        Ok(Box::new(Cable(member, link)))
    }
}

struct Rig {
    service: InputDevices,
    clock: Clock,
    dir: tempfile::TempDir,
}

fn rig_in(dir: tempfile::TempDir, members: Vec<Arc<Member>>) -> Rig {
    let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
    let bus = Box::new(Desk(Arc::new(members)));
    talk::QUICK.set(true);
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    Rig {
        service,
        clock,
        dir,
    }
}

fn rig(members: Vec<Arc<Member>>) -> Rig {
    rig_in(tempfile::tempdir().unwrap(), members)
}

impl Rig {
    fn devices(&self) -> Vec<(DeviceId, String)> {
        let all = self.service.snapshots().into_iter();
        all.map(|s| (s.peripheral.id, s.peripheral.name.unwrap()))
            .collect()
    }

    fn id(&self, name: &str) -> DeviceId {
        let all = self.devices();
        all.iter().find(|(_, n)| n.contains(name)).unwrap().0
    }

    fn start(&self, wish: Wish, anyway: &[DeviceId]) -> Run {
        let kept = Kept::load(self.dir.path()).unwrap();
        let loses = |s: &InputSnapshot| match plan(s, wish, &kept) {
            Plan::Does(deed) | Plan::Tells(deed) => deed.loses,
            Plan::NotRead | Plan::LeftOut(_) | Plan::Nothing { .. } => Losses::default(),
        };
        let all = self.service.snapshots();
        let named = all.iter().filter(|s| anyway.contains(&s.peripheral.id));
        let agreed = named.map(|s| (s.peripheral.id, loses(s))).collect();
        Run::new(wish, &self.devices(), &agreed, kept)
    }

    /// Does all that is due, as a front end does.
    fn finish(&self, mut run: Run) -> Run {
        let mut store = Store::new(self.dir.path().to_owned());
        while !run.done() {
            let next = run.due(&self.service.snapshots(), self.clock.now());
            match next {
                Some(Do::Read(id)) => {
                    let read = self.service.read_settings(id).wait();
                    run.was_read(id, &read, &self.service.snapshots());
                }
                Some(Do::Keep(edits)) => run.was_kept(store.edit(&edits)),
                Some(Do::Set(id, setting)) => {
                    let kept = Kept::load(self.dir.path()).unwrap();
                    assert!(!kept.is_empty(), "what it had is on disk first");
                    let answer = self.service.set(id, setting).wait();
                    run.answered(id, &answer, &self.service.snapshots(), self.clock.now());
                }
                Some(Do::Tell(id, lights)) => {
                    let end = self.service.tell_lights(id, lights).wait();
                    run.was_told(id, &end, &self.service.snapshots());
                }
                None => self.clock.advance(100),
            }
        }
        run
    }

    fn put(&self, wish: Wish) -> Run {
        self.finish(self.start(wish, &[]))
    }

    fn back(&self) -> Run {
        let kept = Kept::load(self.dir.path()).unwrap();
        let seen = |s: &InputSnapshot| (s.peripheral.id, changes_elsewhere(s, &kept));
        let seen = self.service.snapshots().iter().map(seen).collect();
        let devices = kept.devices().into_iter();
        let devices: Vec<_> = devices.map(|(id, model)| (id, model.to_owned())).collect();
        self.finish(Run::back(kept, &devices, &seen))
    }

    fn setting(&self, id: DeviceId, field: InputField) -> InputSetting {
        self.service.read_settings(id).wait().unwrap();
        let all = self.service.snapshots();
        let one = all.into_iter().find(|s| s.peripheral.id == id).unwrap();
        one.settings.unwrap().values[&field]
            .value()
            .unwrap()
            .shown()
            .clone()
    }
}

fn end(run: &Run, name: &str) -> End {
    let line = run.lines().iter().find(|l| l.name.contains(name)).unwrap();
    let State::Ended(end) = &line.state else {
        panic!("{:?}", line.state);
    };
    end.clone()
}

/// A G502 HERO whose logo breathes red and whose DPI lights go through all colours.
fn hero(dir: &Path) -> Hero {
    let hero = Hero::named(dir, b"G502 HERO");
    hero.with(|m| {
        let mut profile = m.profile.clone();
        profile.splice(208..219, [0x0A, 255, 0, 0, 0x13, 0x88, 0, 100, 0, 0, 0]);
        profile.splice(219..230, [3, 0, 0, 0, 0, 0, 0x13, 0x88, 100, 0, 0]);
        m.profile = sealed(profile);
    });
    hero
}

/// A YUNZII RT75 PRO.
const RT75: u32 = 2865;
const M1: u32 = 4211;

/// Whether a report changes something, by the maker's own numbers.
fn changes(maker: &str, report: &[u8]) -> bool {
    match maker {
        "razer" => report[7] & 0x80 == 0,
        "via" => matches!(report[1], 7 | 9),
        // Its stored profiles, the second of its features: begin, write and end.
        "logitech" => report[2] == 2 && (6..=8).contains(&(report[3] >> 4)),
        _ => report[0] & 0x80 == 0,
    }
}

fn changing(member: &Member, maker: &str) -> Vec<Vec<u8>> {
    let got = member.got.lock().unwrap();
    got.iter().filter(|r| changes(maker, r)).cloned().collect()
}

#[test]
fn four_makers_get_one_colour_and_have_their_own_again() {
    let dir = tempfile::tempdir().unwrap();
    let (razer, via) = (Basilisk::new(), Via::new((0x3434, 0x0B10)));
    let board = Board::new(RT75, [4, 2, 0, 8, 1, 2, 3]);
    let hero = hero(dir.path());
    let was = (hero.with(|m| m.profile.clone()), via.with(|k| k.light));
    let rig = rig_in(
        dir,
        vec![
            member(razer.clone()),
            slow(via.clone(), Duration::from_millis(5)),
            member(board.clone()),
            member(hero.clone()),
        ],
    );
    let run = rig.put(Wish::Colour(BLUE));
    assert_eq!(run.count(), (4, 4), "{:?}", run.lines());
    // Razer: the wheel, the logo and the strip. `0F:02`, effect 1.
    razer.with(|m| {
        for led in [1, 4, 0x0A] {
            assert_eq!(
                m.says[&(0x0F82, 1, led)][2..9],
                [1, 0, 0, 1, 0x2F, 0x6B, 0xFF]
            );
        }
    });
    // The keyboard was dark: it has the colour and is bright.
    assert_eq!(board.light(), [1, 2, 4, 7, 0x2F, 0x6B, 0xFF]);
    // The other one keeps a hue and a saturation, once.
    via.with(|k| {
        assert_eq!((k.light[0], k.light[1], k.kept), ([255, 0], [1, 0], 1));
        assert_ne!(k.light[3], was.1[3]);
    });
    hero.with(|m| {
        assert_eq!(m.stored, 2);
        assert_eq!(m.profile[208..212], [1, 0x2F, 0x6B, 0xFF]);
        assert_eq!(m.profile[219..223], [1, 0x2F, 0x6B, 0xFF]);
    });
    // Again: nothing is sent, and what there is to go back to stays.
    let again = rig.put(Wish::Colour(BLUE));
    for name in ["Basilisk", "Hobby", "YUNZII", "HERO"] {
        assert_eq!(end(&again, name), End::Already);
    }
    assert_eq!(hero.with(|m| m.stored), 2);

    let back = rig.back();
    assert_eq!(
        (back.goal(), back.count()),
        (Goal::Back, (4, 4)),
        "{:?}",
        back.lines()
    );
    assert!(back.kept().is_empty());
    assert!(!rig.dir.path().join(crate::one_colour::FILE).exists());
    assert_eq!(hero.with(|m| m.profile.clone()), was.0);
    assert_eq!(via.with(|k| k.light), was.1);
    assert_eq!(
        board.light(),
        [4, 2, 0, 8, 0x2F, 0x6B, 0xFF],
        "its wave keeps the colour below it"
    );
    razer.with(|m| assert_eq!(m.says[&(0x0F82, 1, 4)][2], 3));
}

#[test]
fn off_and_then_a_colour_goes_back_to_what_was_before_both() {
    let via = Via::new((0x3434, 0x0B10));
    via.with(|k| k.light[0] = [204, 0]);
    let board = Board::new(M1, [2, 2, 3, 7, 9, 9, 9]);
    let rig = rig(vec![member(via.clone()), member(board.clone())]);
    assert_eq!(rig.put(Wish::Off).count(), (2, 2));
    assert_eq!(via.with(|k| k.light[1]), [0, 0]);
    // It has no effect that is off.
    assert_eq!(board.light(), [2, 2, 0, 7, 9, 9, 9]);
    let run = rig.put(Wish::Colour(BLUE));
    // Which byte is one colour is not certain on this one.
    assert!(matches!(end(&run, "MonsGeek"), End::LeftOut(why) if why.contains("not certain")));
    assert_eq!(board.light(), [2, 2, 0, 7, 9, 9, 9]);
    assert_eq!(rig.back().count(), (2, 2));
    assert_eq!(board.light(), [2, 2, 3, 7, 9, 9, 9]);
    assert_eq!(
        via.with(|k| k.light),
        [[204, 0], [1, 0], [128, 0], [0, 255]]
    );
}

#[test]
fn one_is_pulled_out_one_forgets_one_is_refused_and_the_rest_goes_on() {
    let (razer, via) = (Basilisk::new(), Via::new((0x3434, 0x0B10)));
    razer.with(|m| m.mood = Mood::Forgetful);
    let pulled = member(Board::new(RT75, [4, 2, 4, 8, 1, 2, 3]));
    *pulled.pulled_at.lock().unwrap() = Some(|r| r[0] == 0x07);
    let dir = tempfile::tempdir().unwrap();
    let hero = hero(dir.path());
    let rig = rig_in(
        dir,
        vec![
            member(razer.clone()),
            pulled.clone(),
            member(hero.clone()),
            member(via.clone()),
        ],
    );
    // Its memory was written to as often as it may be in a day.
    let hero_id = rig.id("HERO");
    for n in 0..MOST_A_DAY {
        rig.clock.advance(2_000);
        let dpi = InputSetting::PollingRate(if n % 2 == 0 { 1000 } else { 500 });
        rig.service.set(hero_id, dpi).wait().unwrap();
    }
    let stored = hero.with(|m| m.stored);
    let mut run = rig.put(Wish::Colour(BLUE));
    assert_eq!(run.count(), (1, 4), "{:?}", run.lines());
    assert_eq!(end(&run, "Basilisk"), End::NotConfirmed);
    assert_eq!(end(&run, "YUNZII"), End::Unplugged);
    assert!(
        matches!(end(&run, "HERO"), End::Refused(_)),
        "{:?}",
        end(&run, "HERO")
    );
    assert_eq!(end(&run, "Hobby"), End::Confirmed);
    assert_eq!(hero.with(|m| m.stored), stored);

    // Only the failed ones are taken up again, and the one that is well gets nothing more.
    let kept = via.with(|k| k.kept);
    razer.with(|m| m.mood = Mood::Well);
    *pulled.pulled_at.lock().unwrap() = None;
    pulled.gone.store(false, Ordering::Relaxed);
    // One that is still away is not among them.
    let (there, away) = run.failed(&rig.service.snapshots());
    assert_eq!((there.len(), away.len()), (2, 1));
    let words = |run: &Run, name: &str| {
        let line = run.lines().iter().find(|l| l.name.contains(name)).unwrap();
        line.outcome(run.goal()).unwrap()
    };
    assert_eq!(words(&run, "YUNZII"), "Is not plugged in");
    assert_eq!(
        words(&run, "Basilisk"),
        "Sent, and it did not say that it has it"
    );
    assert_eq!(words(&run, "Hobby"), "Keys");
    rig.service.refresh();
    rig.service.listed().wait().unwrap();
    assert_eq!(run.failed(&rig.service.snapshots()).0.len(), 3);
    run.again(&rig.service.snapshots());
    let run = rig.finish(run);
    assert_eq!(run.count(), (3, 4), "{:?}", run.lines());
    assert!(matches!(end(&run, "HERO"), End::Refused(_)));
    assert_eq!(via.with(|k| k.kept), kept);
}

#[test]
fn an_effect_that_cannot_be_set_again_needs_a_yes() {
    let via = Via::new((0x3434, 0x0B10));
    via.with(|k| k.light[1] = [17, 0]);
    let rig = rig(vec![member(via.clone())]);
    let run = rig.put(Wish::Colour(BLUE));
    assert!(
        matches!(end(&run, "Hobby"), End::LeftOut(why) if why.contains("could not be put back"))
    );
    assert_eq!(
        (via.with(|k| k.light[1]), run.kept().is_empty()),
        ([17, 0], true)
    );
    // Off leaves the effect and dims it, so that goes back.
    assert_eq!(rig.put(Wish::Off).count(), (1, 1));
    assert_eq!(via.with(|k| (k.light[0], k.light[1])), ([0, 0], [17, 0]));
    assert_eq!(rig.back().count(), (1, 1));
    // This one rounds every brightness down by a little.
    assert_eq!(via.with(|k| (k.light[0], k.light[1])), ([252, 0], [17, 0]));
    let run = rig.finish(rig.start(Wish::Colour(BLUE), &[rig.id("Hobby")]));
    assert_eq!(run.count(), (1, 1));
    assert_eq!(via.with(|k| k.light[1]), [1, 0]);
    // That it had something else is kept, and named; the colour does not count as what it had.
    let lost = End::LeftOut(
        "Does not come back, because it could not be kept: an effect that Device Center cannot set"
            .to_owned(),
    );
    assert_eq!(end(&rig.back(), "Hobby"), lost);
    let green = Wish::Colour(Colour { r: 0, g: 255, b: 0 });
    assert_eq!(
        rig.put(green).count(),
        (1, 1),
        "nothing is lost by this one"
    );
    assert_eq!(end(&rig.back(), "Hobby"), lost);
    // It has such an effect again: the yes was for the first one.
    via.with(|k| k.light[1] = [18, 0]);
    let run = rig.put(Wish::Colour(BLUE));
    assert!(
        matches!(end(&run, "Hobby"), End::LeftOut(why) if why.contains("could not be put back"))
    );
    assert_eq!(via.with(|k| k.light[1]), [18, 0]);
}

/// Every report that changes something is one that the page of the device sends for a value it offers.
#[test]
fn nothing_goes_out_that_the_devices_own_pages_could_not_send() {
    type Make = fn() -> Arc<Member>;
    let all: [(&str, Make); 3] = [
        ("razer", || member(Basilisk::new())),
        ("via", || member(Via::new((0x3434, 0x0B10)))),
        ("board", || member(Board::new(RT75, [4, 2, 4, 8, 1, 2, 3]))),
    ];
    std::thread::scope(|scope| {
        for (maker, make) in all {
            scope.spawn(move || {
                let page = make();
                let own = rig(vec![page.clone()]);
                let id = own.devices()[0].0;
                own.service.read_settings(id).wait().unwrap();
                let offers = own.service.snapshots().remove(0).settings.unwrap().offers;
                // What a person can choose there: the colour, off, each brightness this uses, and the effect it had.
                for offer in offers.iter().filter(|o| o.read_only.is_none()) {
                    let mut values = Vec::new();
                    if let InputField::Light(zone) = offer.field {
                        for (effect, colour) in [
                            (LightEffect::Static, Some(BLUE)),
                            (LightEffect::Off, None),
                            (LightEffect::Spectrum, None),
                            (LightEffect::Wave, None),
                            (LightEffect::Static, Some(Colour { r: 255, g: 0, b: 0 })),
                        ] {
                            let speed =
                                (maker == "board" && effect == LightEffect::Wave).then_some(2);
                            values.push(InputSetting::Light(
                                zone,
                                Light {
                                    effect,
                                    colour,
                                    second: None,
                                    speed,
                                },
                            ));
                        }
                    } else if let InputField::Brightness(zone) = offer.field {
                        values.extend([0, 100].map(|p| InputSetting::Brightness(zone, p)));
                    }
                    for value in values.into_iter().filter(|v| offer.takes(v)) {
                        own.service.set(id, value).wait().unwrap();
                    }
                }
                let allowed = changing(&page, maker);
                let device = make();
                let desk = rig(vec![device.clone()]);
                assert_eq!(desk.put(Wish::Colour(BLUE)).count(), (1, 1), "{maker}");
                assert_eq!(desk.back().count(), (1, 1), "{maker}");
                assert_eq!(desk.put(Wish::Off).count(), (1, 1), "{maker}");
                assert_eq!(desk.back().count(), (1, 1), "{maker}");
                let sent = changing(&device, maker);
                assert_ne!(sent.len(), 0);
                // The light of a board is one report, which also has the bytes that stay.
                let same = |a: &[u8], b: &[u8]| match maker {
                    "board" => a[0] == b[0] && (1..=4).contains(&b[1]) && b[4] & 0x0F != 0,
                    _ => a == b,
                };
                for report in sent {
                    assert!(
                        allowed.iter().any(|a| same(a, &report)),
                        "{maker} {report:02X?}"
                    );
                }
            });
        }
    });
}

#[test]
fn what_was_before_the_first_colour_comes_back_and_a_change_in_between_is_told() {
    let razer = Basilisk::new();
    let rig = rig(vec![member(razer)]);
    let id = rig.id("Basilisk");
    let told = || {
        rig.service.read_settings(id).wait().unwrap();
        let kept = Kept::load(rig.dir.path()).unwrap();
        changed_elsewhere(&rig.service.snapshots()[0], &kept)
    };
    assert_eq!(rig.put(Wish::Colour(BLUE)).count(), (1, 1));
    let first = Kept::load(rig.dir.path()).unwrap().read_at().unwrap();
    assert_eq!(told(), None);
    let field = InputField::Light(LightZone::Wheel);
    let green = Light {
        effect: LightEffect::Breathing,
        colour: Some(Colour { r: 0, g: 255, b: 0 }),
        second: None,
        speed: None,
    };
    let green = InputSetting::Light(LightZone::Wheel, green);
    rig.service.set(id, green).wait().unwrap();
    let words =
        "Was changed elsewhere since: Breathing, #00FF00. Put back goes to what it had before that";
    assert_eq!(told().as_deref(), Some(words));
    rig.clock.advance(60_000);
    assert_eq!(rig.put(Wish::Off).count(), (1, 1));
    assert_eq!(told().as_deref(), Some(words), "also after another one");
    assert_eq!(Kept::load(rig.dir.path()).unwrap().read_at(), Some(first));
    assert_eq!(rig.back().count(), (1, 1));
    for zone in [LightZone::Wheel, LightZone::Logo] {
        let light = rig.setting(id, InputField::Light(zone));
        assert!(matches!(light, InputSetting::Light(_, l) if l.effect == LightEffect::Spectrum));
    }
    assert_eq!(rig.setting(id, field).field(), field);
}

#[test]
fn a_plan_names_what_each_device_does() {
    let dir = tempfile::tempdir().unwrap();
    let hero = hero(dir.path());
    let board = Board::new(RT75, [1, 2, 0, 7, 1, 2, 3]);
    let rig = rig_in(
        dir,
        vec![
            member(Basilisk::new()),
            member(Via::new((0x3434, 0x0B10))),
            member(board),
            member(hero),
        ],
    );
    for (id, _) in rig.devices() {
        rig.service.read_settings(id).wait().unwrap();
    }
    let lines = |wish| -> Vec<String> {
        let all = rig.service.snapshots();
        let line = |s: &InputSnapshot| match plan(s, wish, &Kept::default()) {
            Plan::Does(deed) | Plan::Tells(deed) => deed.line,
            Plan::Nothing { line, .. } => line,
            Plan::LeftOut(why) => why,
            Plan::NotRead => panic!("it was read"),
        };
        all.iter().map(line).collect()
    };
    let stored = "Stored in the device: 2 of its 100 changes a day. Its effect can come back with another speed or direction";
    assert_eq!(
        lines(Wish::Colour(BLUE)),
        [
            "Gets the nearest colour it can show: keys".to_owned(),
            format!("Gets this colour: logo and DPI lights. {stored}"),
            "Gets this colour: logo, wheel and strip".to_owned(),
            "Gets this colour: keys. Its brightness goes from 0% to 100%, or it would stay dark"
                .to_owned(),
        ]
    );
    assert_eq!(
        lines(Wish::Off),
        [
            "Goes off: keys".to_owned(),
            format!("Goes off: logo and DPI lights. {stored}"),
            "Goes off: logo, wheel and strip".to_owned(),
            "Is dark already. Nothing is sent".to_owned(),
        ]
    );
}

#[test]
fn a_brightness_that_the_keyboard_rounds_does_not_become_the_one_to_go_back_to() {
    let via = Via::new((0x3434, 0x0B10));
    // An effect that Off leaves as it is, at 60%.
    via.with(|k| (k.light[0], k.light[1]) = ([153, 0], [17, 0]));
    let rig = rig(vec![member(via.clone())]);
    let id = rig.id("Hobby");
    let run = rig.put(Wish::Off);
    assert_eq!(run.count(), (1, 1), "{:?}", run.lines());
    // The colour makes it bright again, and the keyboard says a little less than it was told.
    let run = rig.finish(rig.start(Wish::Colour(BLUE), &[id]));
    assert_eq!(run.count(), (1, 1), "{:?}", run.lines());
    assert_eq!(via.with(|k| k.light[0]), [150, 0]);
    via.with(|k| k.light[1] = [17, 0]);
    let run = rig.put(Wish::Off);
    assert_eq!(run.count(), (1, 1), "{:?}", run.lines());
    let back = rig.back();
    assert_eq!(back.count(), (1, 1), "{:?}", back.lines());
    assert_eq!(
        via.with(|k| k.light[0]),
        [150, 0],
        "60%, and not what it was rounded to"
    );
}

#[test]
fn a_device_with_a_light_is_known_before_it_is_asked_for_its_settings() {
    let dir = tempfile::tempdir().unwrap();
    let other = Hero::named(dir.path(), b"G502 X LIGHTSPEED");
    let hero = hero(dir.path());
    let lit = |bus: Arc<Member>| {
        let rig = rig(vec![bus]);
        let device = rig.service.snapshots().remove(0);
        assert_eq!(device.settings, None);
        let before = has_light(&device);
        rig.service
            .read_settings(device.peripheral.id)
            .wait()
            .unwrap();
        // Its settings say the same.
        assert_eq!(has_light(&rig.service.snapshots()[0]), before);
        before
    };
    assert!(lit(member(Basilisk::new())));
    assert!(lit(member(Via::new((0x3434, 0x0B10)))));
    assert!(lit(member(Board::new(M1, [2, 2, 3, 7, 9, 9, 9]))));
    assert!(lit(member(hero)));
    assert!(!lit(member(other)));
}

/// The report has what a person needs to show which byte is one colour, and asks for nothing new.
#[test]
fn a_report_has_the_light_byte_by_byte() {
    for (id, light, asks) in [
        (M1, [1, 2, 4, 8, 0, 0, 0xFF], true),
        (RT75, [1, 2, 4, 7, 0, 0, 0xFF], false),
    ] {
        let keyboard = member(Board::new(id, light));
        let rig = rig(vec![keyboard.clone()]);
        let device = rig.devices()[0].0;
        rig.service.read_settings(device).wait().unwrap();
        let known: BTreeSet<u8> = keyboard.got.lock().unwrap().iter().map(|r| r[0]).collect();
        let text = rig.service.check(device).wait().unwrap().text;
        let colours = light[3];
        let bytes = format!(
            "light bytes, model {id}: 01 02 04 {colours:02x} 00 00 ff (effect, speed, brightness, colours, red, green, blue)\n"
        );
        assert!(text.contains(&bytes), "{text}");
        assert!(!text.contains("c5"), "{text}");
        let words = "Set the light to one still colour with the keyboard's own keys, then press Check again.";
        assert_eq!(text.contains(words), asks, "{text}");
        assert_eq!(changing(&keyboard, "board").len(), 0);
        // The question for the light is the one that reading the settings asks already.
        assert!(known.contains(&0x87));
    }
}

/// The same for a mouse whose lights are in its stored profile. Each write has the whole profile in it, so the page gets
/// the same changes in the same order, and then every report has to be the same.
#[test]
fn a_stored_profile_is_written_as_the_page_of_the_mouse_writes_it() {
    let desk = || {
        let dir = tempfile::tempdir().unwrap();
        let mouse = member(hero(dir.path()));
        (rig_in(dir, vec![mouse.clone()]), mouse)
    };
    let (all, sent) = desk();
    for wish in [Wish::Colour(BLUE), Wish::Off] {
        assert_eq!(all.put(wish).count(), (1, 1));
        assert_eq!(all.back().count(), (1, 1));
    }
    let (page, own) = desk();
    let id = page.id("HERO");
    page.service.read_settings(id).wait().unwrap();
    let red = Colour { r: 255, g: 0, b: 0 };
    let had = [
        (LightEffect::Breathing, Some(red)),
        (LightEffect::Spectrum, None),
    ];
    for (effect, colour) in [(LightEffect::Static, Some(BLUE)), (LightEffect::Off, None)] {
        for lights in [[(effect, colour); 2], had] {
            for (zone, (effect, colour)) in
                [LightZone::Logo, LightZone::Stages].into_iter().zip(lights)
            {
                let light = Light {
                    effect,
                    colour,
                    second: None,
                    speed: None,
                };
                let setting = InputSetting::Light(zone, light);
                let offers = page.service.snapshots().remove(0).settings.unwrap().offers;
                assert!(offers.iter().any(|o| o.takes(&setting)));
                page.clock.advance(2_000);
                let answer = page.service.set(id, setting).wait();
                assert_eq!(answer, Ok(WriteOutcome::Confirmed));
            }
        }
    }
    let (sent, own) = (changing(&sent, "logitech"), changing(&own, "logitech"));
    assert_ne!(sent.len(), 0);
    assert_eq!(sent, own);
}

/// Each stored profile has lights of its own: what one had never goes to the other.
#[test]
fn what_one_stored_profile_had_does_not_go_to_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let hero = hero(dir.path()).with_two();
    let was = hero.with(|m| (m.profile.clone(), m.second.clone()));
    let rig = rig_in(dir, vec![member(hero.clone())]);
    assert_eq!(rig.put(Wish::Colour(BLUE)).count(), (1, 1));
    hero.with(|m| m.on_second = true);
    let back = rig.back();
    assert!(
        matches!(end(&back, "HERO"), End::LeftOut(why) if why.contains("another stored profile")),
        "{:?}",
        back.lines()
    );
    assert_eq!(hero.with(|m| m.second.clone()), was.1);
    // The second one gets a colour too, and each has its own again.
    let run = rig.put(Wish::Colour(BLUE));
    assert_eq!(run.count(), (1, 1), "{:?}", run.lines());
    assert_eq!(rig.back().count(), (1, 1));
    assert_eq!(hero.with(|m| m.second.clone()), was.1);
    hero.with(|m| m.on_second = false);
    assert_eq!(rig.back().count(), (1, 1));
    assert_eq!(hero.with(|m| m.profile.clone()), was.0);
}
