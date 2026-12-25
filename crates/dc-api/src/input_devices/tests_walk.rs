//! Random walks over the service with two made-up mice of one model that take turns at the same port, and another program
//! that writes to them. After every step nothing of the other program may have changed by us, no macro that a button plays
//! may be gone, what the page says is there must be there, and a button that plays a macro of ours must be free again when
//! the person asks for it.
//!
//! The seeds are fixed. `DC_WALK_STEPS`, `DC_WALK_SEEDS` and `DC_WALK_FROM` make it longer by hand.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a random walk"
)]

use std::path::Path;

use dc_core::Timestamp;
use dc_transport::input::HidError;

use super::macro_copies::{Kept, MacroCopies};
use super::*;

/// What goes wrong once, after so many reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trouble {
    /// The mouse refuses one question or command.
    Refuses,
    /// One answer comes with a byte that is wrong.
    Garbles,
    /// The cable is pulled and put back. A command that was on its way arrived, or not.
    Pulled(bool),
}

/// What a mouse has, as nobody but the test can see it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Truth {
    /// By number or sector; one that is empty is not here.
    pub(super) macros: BTreeMap<u16, Vec<u8>>,
    /// Which button plays which of these, in every profile that is stored.
    pub(super) uses: BTreeSet<(u8, KeyPosition, u16)>,
    /// What the buttons of the profile in use hold.
    pub(super) blocks: BTreeMap<KeyPosition, Vec<u8>>,
}

pub(super) trait Walked: InputBus + Clone + Sync + 'static {
    /// The buttons that can be changed.
    const BUTTONS: [KeyPosition; 3];
    /// The numbers another program would take.
    const PLACES: std::ops::Range<u16>;
    fn made(dir: &Path, port: &'static str) -> Self;
    fn truth(&self) -> Truth;
    /// Another program stores a macro there, or deletes the one that is there.
    fn put(&self, place: u16, theirs: Option<u8>);
    /// Another program has a button play that one.
    fn bind(&self, button: KeyPosition, place: u16);
    fn plug_again(&self);
    fn trouble(&self, trouble: Option<(usize, Trouble)>);
    /// A profile that is not in use is damaged, or whole again. Whether this family can tell.
    fn damage(&self, damaged: bool) -> bool;
}

/// The port: one of two mice is there.
struct Port<M>(Arc<[M; 2]>, Arc<AtomicUsize>);

impl<M> Clone for Port<M> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0), Arc::clone(&self.1))
    }
}

impl<M> Port<M> {
    fn mouse(&self) -> &M {
        &self.0[self.1.load(Ordering::Relaxed) % 2]
    }
}

impl<M: Walked> InputBus for Port<M> {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        self.mouse().interfaces()
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.mouse().open(interface)
    }
}

/// xorshift64*: the same walk for the same seed everywhere.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let high = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33;
        usize::try_from(high).unwrap() % n
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> Option<T> {
        let n = of.len();
        (n > 0).then(|| of[self.below(n)])
    }
}

/// What another program did to one mouse: this must stay.
#[derive(Default)]
struct Theirs {
    macros: BTreeMap<u16, Vec<u8>>,
    buttons: BTreeMap<KeyPosition, Vec<u8>>,
}

struct Walk<M> {
    dir: tempfile::TempDir,
    port: Port<M>,
    clock: Clock,
    theirs: [Theirs; 2],
    damaged: [bool; 2],
    dice: Dice,
    service: InputDevices,
    log: Vec<String>,
    counts: BTreeMap<&'static str, usize>,
}

fn start<M: Walked>(port: &Port<M>, clock: &Clock, dir: &Path) -> InputDevices {
    talk::QUICK.set(true);
    let bus = Box::new(port.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir);
    service.listed().wait().unwrap();
    service
}

impl<M: Walked> Walk<M> {
    fn new(seed: u64) -> Self {
        let dir = tempfile::tempdir().unwrap();
        // The second mouse says who it is, or not.
        let second = if seed.is_multiple_of(2) { "" } else { "-2" };
        let mice = [M::made(dir.path(), ""), M::made(dir.path(), second)];
        let port = Port(Arc::new(mice), Arc::default());
        let now = std::sync::atomic::AtomicI64::new(0);
        // Long steps, so that the most changes of a day are never reached.
        let tick = move || Timestamp::from_millis(now.fetch_add(1_200_000, Ordering::Relaxed));
        let clock = Clock::from_source(Arc::new(tick));
        let service = start(&port, &clock, dir.path());
        Self {
            theirs: std::array::from_fn(|at| Theirs {
                macros: port.0[at].truth().macros,
                buttons: BTreeMap::new(),
            }),
            damaged: [false; 2],
            dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            dir,
            port,
            clock,
            service,
            log: vec![format!("seed {seed}")],
            counts: BTreeMap::new(),
        }
    }

    fn here(&self) -> usize {
        self.port.1.load(Ordering::Relaxed) % 2
    }

    fn mouse(&self) -> &M {
        self.port.mouse()
    }

    fn truth(&self) -> Truth {
        self.mouse().truth()
    }

    fn id(&self) -> DeviceId {
        self.service.listed().wait().unwrap();
        let all = self.service.snapshots();
        let on = all.iter().find(|s| s.state == InputState::On);
        on.unwrap_or(&all[0]).peripheral.id
    }

    fn now(&self) -> InputSnapshot {
        let id = self.id();
        let all = self.service.snapshots();
        all.into_iter().find(|s| s.peripheral.id == id).unwrap()
    }

    fn kept(&self) -> BTreeMap<MacroId, Kept> {
        let all = MacroCopies::in_data_dir(self.dir.path()).all();
        all.into_iter().map(|k| (k.id, k)).collect()
    }

    /// The place and the bytes of a record.
    fn of(kept: &Kept) -> (u16, Vec<u8>) {
        let copy = serde_json::to_value(&kept.copy).unwrap();
        let place = copy["place"].as_object().unwrap().values().next().unwrap();
        let place = u16::try_from(place.as_u64().unwrap()).unwrap();
        (
            place,
            serde_json::from_value(copy["bytes"].clone()).unwrap(),
        )
    }

    /// Whether what is there is one of ours, byte for byte.
    fn is_ours(&self, truth: &Truth, place: u16) -> bool {
        let there = truth.macros.get(&place);
        let mut all = self.kept().into_values().map(|k| Self::of(&k));
        all.any(|(at, bytes)| at == place && Some(&bytes) == there)
    }

    fn listed(&self) -> Vec<StoredMacro> {
        let now = self.now().macros;
        let now = now.and_then(|m| m.value().cloned());
        now.map_or_default(|m| m.stored)
    }

    fn note(&mut self, what: &'static str, how: &dyn std::fmt::Debug) {
        self.log.push(format!("{what}: {how:?}"));
        let count = self.counts.entry(what).or_default();
        *count = count.saturating_add(1);
    }

    fn fail(&self, why: &str) -> ! {
        let last = self.log.iter().rev().take(14).rev();
        let last: Vec<&str> = last.map(String::as_str).collect();
        panic!("{why}\n{}\n{:?}", last.join("\n"), self.truth());
    }

    fn read_keys(&mut self) {
        let id = self.id();
        let read = self.service.read_keys(id).wait();
        if let Err(error) = &read {
            self.fail(&format!("the buttons were not read: {error}"));
        }
        if !self.now().keys.unwrap().older.is_empty() {
            let choice = KeyCopyChoice::New;
            let chosen = self.service.choose_key_copy(id, choice).wait();
            self.note("copy", &chosen);
        }
    }

    fn a_macro(&mut self) -> Macro {
        let steps = 1 + self.dice.below(12);
        let step = |dice: &mut Dice| MacroStep {
            press: MacroPress::Key(
                KeyStroke::new(0, u8::try_from(4 + dice.below(26)).unwrap()).unwrap(),
            ),
            wait_ms: u16::try_from(dice.below(400)).unwrap(),
        };
        let steps = (0..steps).map(|_| step(&mut self.dice)).collect();
        Macro::new(steps, MacroPlay::Times(1)).unwrap()
    }

    /// Something the person asks for, which can go wrong when `trouble`.
    fn asks(&mut self, trouble: bool) {
        if !trouble {
            // A choice between older copies of the buttons comes first, as on the page.
            self.read_keys();
        }
        let id = self.id();
        let button = self.dice.one(&M::BUTTONS).unwrap();
        let all = self.listed();
        let one = self.dice.one(&(0..all.len()).collect::<Vec<_>>());
        let one = one.map(|at| all[at].clone());
        // The other program can come in between, after everything was read and shown.
        let meddled = self.dice.below(4) == 0;
        if meddled {
            self.others();
        }
        let trouble = trouble || meddled;
        let before = self.truth();
        match (self.dice.below(12), one) {
            (0..=3, _) | (_, None) => {
                let new = self.a_macro();
                let end = self.service.store_macro(id, button, "walk", new).wait();
                self.note("store", &(button, &end));
                self.was_given(button, &before, &end, trouble);
            }
            (4..=6, Some(one)) => {
                let end = self.service.give_macro(id, button, one.id).wait();
                self.note("give", &(button, one.id, &end));
                self.was_given(button, &before, &end, trouble);
            }
            (7..=9, Some(one)) => {
                let end = self.service.delete_macro(id, one.id).wait();
                self.note("delete", &(one.id, one.can_delete, &end));
                let undamaged = !self.damaged[self.here()];
                if one.can_delete && !trouble && undamaged && end != Ok(MacroEnd::Done) {
                    self.fail("one that can be deleted was not");
                }
            }
            (_, Some(one)) => {
                let end = self.service.hide_macro(id, one.id).wait();
                self.note("hide", &(one.id, one.there, &end));
                if one.can_hide != end.is_ok() {
                    self.fail("hiding is not what the list offered");
                }
            }
        }
    }

    /// The mouse must agree with a "done".
    fn was_given(
        &mut self,
        button: KeyPosition,
        before: &Truth,
        end: &Result<MacroEnd, ApiError>,
        trouble: bool,
    ) {
        let after = self.truth();
        let plays = |t: &Truth| {
            let mut uses = t.uses.iter();
            uses.find(|u| u.0 == 1 && u.1 == button).map(|u| u.2)
        };
        if end == &Ok(MacroEnd::Done) {
            if !plays(&after).is_some_and(|place| self.is_ours(&after, place)) {
                self.fail("the button does not play a macro of ours");
            }
        } else if !trouble && before.blocks != after.blocks {
            self.fail("a button changed without a yes");
        }
    }

    /// A button that plays one of ours gets its original back, or something plain when that is not known.
    fn frees(&mut self, trouble: bool) {
        self.read_keys();
        let id = self.id();
        let truth = self.truth();
        let used = truth.uses.iter().filter(|u| u.0 == 1);
        let used: Vec<(KeyPosition, u16)> = used.map(|u| (u.1, u.2)).collect();
        let Some((button, place)) = self.dice.one(&used) else {
            return;
        };
        let keys = self.now().keys.unwrap();
        let known = keys.has_backup && !keys.no_original.contains(&button);
        let change = if known && self.dice.below(3) > 0 {
            KeyChange::Original
        } else {
            KeyChange::Off
        };
        if trouble {
            let when = self.dice.below(20);
            self.arm(when);
        }
        let end = self.service.set_key(id, button, change).wait();
        self.note("free", &(button, place, change, &end));
        if trouble {
            return;
        }
        if self.is_ours(&truth, place) {
            if end != Ok(WriteOutcome::Confirmed) {
                self.fail("a button that plays ours was not freed");
            }
        } else if self.truth().blocks != truth.blocks {
            self.fail("a button that plays no macro of ours was changed");
        }
    }

    fn arm(&mut self, after: usize) {
        let trouble = match self.dice.below(4) {
            0 => Trouble::Refuses,
            1 => Trouble::Garbles,
            n => Trouble::Pulled(n == 2),
        };
        self.log.push(format!("  after {after}: {trouble:?}"));
        self.mouse().trouble(Some((after, trouble)));
    }

    /// Another program.
    fn others(&mut self) {
        let here = self.here();
        let place = M::PLACES.start
            + u16::try_from(
                self.dice
                    .below(usize::from(M::PLACES.end - M::PLACES.start)),
            )
            .unwrap();
        let button = self.dice.one(&M::BUTTONS).unwrap();
        let what = self.dice.below(5);
        self.note("others", &(what, place, button));
        match what {
            0 | 1 => {
                let theirs = u8::try_from(4 + self.dice.below(26)).unwrap();
                self.mouse().put(place, Some(theirs));
                let bytes = self.truth().macros.remove(&place).unwrap();
                self.theirs[here].macros.insert(place, bytes);
            }
            2 => {
                self.mouse().put(place, None);
                self.theirs[here].macros.remove(&place);
            }
            _ => {
                // Also one of ours, which then is no button of its own.
                let all: Vec<u16> = self.truth().macros.keys().copied().collect();
                if let Some(place) = self.dice.one(&all) {
                    self.mouse().bind(button, place);
                    self.theirs[here].buttons.remove(&button);
                    if !self.theirs[here].macros.contains_key(&place) {
                        return;
                    }
                    let block = self.truth().blocks[&button].clone();
                    self.theirs[here].buttons.insert(button, block);
                }
            }
        }
    }

    fn step(&mut self) {
        match self.dice.below(20) {
            0..=6 => self.asks(false),
            7..=9 => {
                let when = self.dice.below(220);
                self.arm(when);
                self.asks(true);
            }
            10..=12 => self.frees(false),
            13 => self.frees(true),
            14 | 15 => self.others(),
            16 => {
                self.service = start(&self.port, &self.clock, self.dir.path());
                self.note("restart", &());
            }
            17 => {
                self.mouse().plug_again();
                self.port.1.fetch_add(1, Ordering::Relaxed);
                self.mouse().plug_again();
                self.note("other mouse", &self.here());
                if self.dice.below(2) == 0 {
                    self.service.listed().wait().unwrap();
                }
            }
            18 => {
                let here = self.here();
                let damaged = !self.damaged[here];
                self.damaged[here] = self.mouse().damage(damaged) && damaged;
                let damaged = self.damaged[here];
                self.note("damage", &damaged);
            }
            _ => {
                // "Put every original back" is for every button, also one that another program changed.
                self.read_keys();
                let id = self.id();
                let end = self.service.restore_keys(id).wait();
                self.note("all back", &end);
                let here = self.here();
                self.theirs[here].buttons.clear();
            }
        }
        self.mouse().trouble(None);
        self.holds();
    }

    /// What must hold after every step.
    fn holds(&mut self) {
        for (theirs, mouse) in self.theirs.iter().zip(&*self.port.0) {
            let truth = mouse.truth();
            for (place, bytes) in &theirs.macros {
                if truth.macros.get(place) != Some(bytes) {
                    self.fail("a macro of another program was changed");
                }
            }
            for (button, block) in &theirs.buttons {
                if truth.blocks.get(button) != Some(block) {
                    self.fail("a button of another program was changed");
                }
            }
        }
        let id = self.id();
        let read = self.service.read_macros(id).wait();
        if self.damaged[self.here()] {
            let why = read.err().map_or_default(|e| e.to_string());
            if !why.contains("rofile 3 in the mouse is damaged") {
                self.fail(&format!("a damaged profile is not told: {why}"));
            }
            return;
        }
        if let Err(error) = read {
            self.fail(&format!("the macros were not read: {error}"));
        }
        let (truth, kept) = (self.truth(), self.kept());
        let said = self.now().macros.unwrap().value().unwrap().clone();
        let mut places = Vec::new();
        for one in &said.stored {
            let (place, bytes) = Self::of(&kept[&one.id]);
            let there = truth.macros.get(&place);
            let right = match one.there {
                MacroThere::Whole => there == Some(&bytes) && !places.contains(&place),
                MacroThere::Part => there.is_some_and(|t| *t != bytes),
                MacroThere::Other => there.is_some_and(|t| *t != bytes),
                MacroThere::Gone => there.is_none(),
                MacroThere::Unsure => false,
            };
            let on: BTreeSet<_> = one.on.iter().filter(|u| u.profile != 0).copied().collect();
            let uses = truth.uses.iter().filter(|u| u.2 == place);
            let uses: BTreeSet<_> = uses
                .map(|(profile, position, _)| MacroUse {
                    profile: *profile,
                    position: *position,
                })
                .collect();
            if !right || on != uses || (one.can_delete && !uses.is_empty()) {
                self.fail(&format!("the list is not what is there: {one:?} {uses:?}"));
            }
            if matches!(one.there, MacroThere::Whole | MacroThere::Part) {
                places.push(place);
            }
        }
        for place in truth.macros.keys() {
            if self.is_ours(&truth, *place) && !places.contains(place) {
                self.fail(&format!("a macro of ours is not shown: {place}"));
            }
        }
        if usize::from(said.others) != truth.macros.len().saturating_sub(places.len()) {
            self.fail(&format!("others: {}", said.others));
        }
    }
}

fn from_env(name: &str, otherwise: u64) -> u64 {
    let set = std::env::var(name).ok();
    set.and_then(|n| n.parse().ok()).unwrap_or(otherwise)
}

/// Walks with the seeds of one group of four.
fn walk<M: Walked>(group: u64) {
    let steps = from_env("DC_WALK_STEPS", 60);
    let seeds = from_env("DC_WALK_SEEDS", 2);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for n in 0..seeds {
        let from = from_env("DC_WALK_FROM", 0);
        let seed = group.saturating_add(from.saturating_add(n).saturating_mul(4));
        let mut walk = Walk::<M>::new(seed.saturating_add(1));
        for _ in 0..steps {
            walk.step();
        }
        for (what, n) in walk.counts {
            *counts.entry(what).or_default() += n;
        }
    }
    println!("{} steps: {counts:?}", steps.saturating_mul(seeds));
}

macro_rules! walks {
    ($($name:ident: $mouse:ty, $group:expr;)*) => {
        $(#[test]
        fn $name() {
            walk::<$mouse>($group);
        })*
    };
}

walks! {
    razer_0: tests_macros::Mouse, 0;
    razer_1: tests_macros::Mouse, 1;
    razer_2: tests_macros::Mouse, 2;
    razer_3: tests_macros::Mouse, 3;
    logitech_0: tests_logitech::Mouse, 0;
    logitech_1: tests_logitech::Mouse, 1;
    logitech_2: tests_logitech::Mouse, 2;
    logitech_3: tests_logitech::Mouse, 3;
}
