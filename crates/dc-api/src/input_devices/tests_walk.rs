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

use std::collections::VecDeque;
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
    /// It says "busy" so many times before it gives this answer.
    Busy(usize),
    /// The answer from before comes once more, and then this one.
    Late,
    /// It does what it was asked, and its answer is lost.
    Lost,
    /// The same, and from then on every answer is lost until the order is over. The cable stays in.
    Silent,
    /// It says yes to the next command that changes it, and stores nothing.
    KeepsNothing,
    /// The same, and stores half of it.
    KeepsHalf,
    /// Another program stores a macro there, before we wrote anything. What comes after our last look nobody can see.
    Meddles(u16, u8),
}

/// After how many reports, or after how many that change something.
#[derive(Debug, Clone, Copy)]
pub(super) enum When {
    Report(usize),
    Change(usize),
}

/// The troubles of one mouse, and what it did wrong itself.
#[derive(Debug, Default)]
pub(super) struct Upset {
    pub(super) walks: bool,
    due: Option<(When, Trouble)>,
    silent: bool,
    last: Vec<u8>,
    /// What must never happen, and did.
    wrong: Option<String>,
    /// What another program stored in between.
    meddled: Option<u16>,
}

impl Upset {
    pub(super) fn arm(&mut self, trouble: Option<(When, Trouble)>) {
        self.due = trouble;
        self.silent = false;
    }

    /// Notes what must not happen. It is told with the steps before it; in the tests of one thing it stops at once.
    pub(super) fn must(&mut self, holds: bool, what: &str) {
        if !holds && self.wrong.is_none() {
            self.wrong = Some(what.to_owned());
        }
        assert!(holds || self.walks, "{what}");
    }

    /// Why it stopped, for who asks it later.
    pub(super) fn reason(&self) -> &str {
        self.wrong.as_deref().unwrap_or("the reason is above")
    }

    pub(super) fn waits(&self) -> Option<Trouble> {
        self.due.map(|(_, t)| t)
    }

    /// What goes wrong with this report.
    pub(super) fn now(&mut self, changes: bool) -> Option<Trouble> {
        if self.silent {
            return Some(Trouble::Lost);
        }
        let (when, trouble) = self.due.as_mut()?;
        let (after, counts) = match when {
            When::Report(n) => (n, true),
            When::Change(n) => (n, changes),
        };
        if changes && matches!(trouble, Trouble::Meddles(..)) {
            self.due = None;
            return None;
        }
        let keeps = matches!(trouble, Trouble::KeepsNothing | Trouble::KeepsHalf);
        if !counts || (keeps && !changes) {
            return None;
        }
        if *after > 0 {
            *after = after.saturating_sub(1);
            return None;
        }
        let now = self.due.take().map(|(_, t)| t);
        if let Some(Trouble::Meddles(place, _)) = now {
            self.meddled = Some(place);
        }
        self.silent = now == Some(Trouble::Silent);
        now
    }

    /// The answers that come for this one, one after the other; the last one stays.
    pub(super) fn answers(
        &mut self,
        trouble: Option<Trouble>,
        answer: Vec<u8>,
        busy: impl Fn(&[u8]) -> Vec<u8>,
    ) -> VecDeque<Vec<u8>> {
        let before = std::mem::replace(&mut self.last, answer.clone());
        match trouble {
            Some(Trouble::Busy(n)) => {
                let busy = std::iter::repeat_n(busy(&answer), n);
                busy.chain([answer]).collect()
            }
            Some(Trouble::Late) => VecDeque::from([before, answer]),
            Some(Trouble::Lost | Trouble::Silent) => VecDeque::from([Vec::new()]),
            _ => VecDeque::from([answer]),
        }
    }
}

/// The next answer.
pub(super) fn fetched(answers: &mut VecDeque<Vec<u8>>) -> Vec<u8> {
    if answers.len() > 1 {
        answers.pop_front().unwrap()
    } else {
        answers.front().cloned().unwrap_or_default()
    }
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
    /// What else is stored in that profile.
    pub(super) settings: Vec<u8>,
    /// The profile that is damaged.
    pub(super) damaged: Option<u8>,
}

impl Truth {
    fn played(&self, button: KeyPosition) -> Option<u16> {
        let mut uses = self.uses.iter();
        uses.find(|u| u.0 == 1 && u.1 == button).map(|u| u.2)
    }
}

pub(super) trait Walked: InputBus + Clone + Sync + 'static {
    /// The buttons that can be changed.
    const BUTTONS: [KeyPosition; 3];
    /// How many walks each test takes, when nobody asks for more.
    const WALKS: u64;
    /// How many of these tests there are.
    const GROUPS: u64;
    /// The numbers another program would take.
    const PLACES: std::ops::Range<u16>;
    /// What a button has that does nothing.
    const OFF: &'static [u8];
    /// How many steps a macro has that is long here.
    const LONG: std::ops::Range<usize>;
    /// About how many questions there are before a button is given a macro.
    const GIVES: usize;
    /// The write of a store at which this leaves something behind; `n` is below 4.
    fn cut(trouble: Trouble, n: usize) -> When;
    fn made(dir: &Path, port: &'static str) -> Self;
    fn truth(&self) -> Truth;
    /// Another program stores a macro there, or deletes the one that is there.
    fn put(&self, place: u16, theirs: Option<u8>);
    /// Another program has a button play that one.
    fn bind(&self, button: KeyPosition, place: u16);
    fn plug_again(&self);
    fn upset<T>(&self, f: impl FnOnce(&mut Upset) -> T) -> T;
    /// The profile in use, or another one, is damaged, or both are whole again. Not every family can tell.
    fn damage(&self, profile: Option<u8>);
    /// Whether it has the 500 or 1000 reports a second that were set; `None` when that is not stored with its buttons.
    fn has_rate(&self, rate: u16) -> Option<bool>;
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

/// What was done to one mouse, noted here and not worked out from anything the service keeps.
#[derive(Default)]
struct Book {
    /// What another program stored: this must stay.
    theirs: BTreeMap<u16, Vec<u8>>,
    /// The buttons that it bound to one of those.
    buttons: BTreeMap<KeyPosition, Vec<u8>>,
    /// What we stored, by what the mouse had before and after a store that was called done.
    ours: BTreeMap<u16, Vec<u8>>,
    /// The places that a store of ours changed and did not call done: what is there must be told.
    begun: BTreeSet<u16>,
}

struct Walk<M> {
    dir: tempfile::TempDir,
    port: Port<M>,
    clock: Clock,
    books: [Book; 2],
    /// What the mouse had when the first copy of its buttons was made, by the id that has the copy.
    originals: BTreeMap<DeviceId, Truth>,
    /// The records that there were after the last step.
    records: BTreeMap<MacroId, (u16, Vec<u8>)>,
    /// What a delete that is called done took away in this step.
    deleted: Option<(u16, Vec<u8>)>,
    /// Whether the two mice say the same of who they are.
    alike: bool,
    /// The mice were exchanged, and the service has not looked since: for a few seconds one has the name of the other.
    unnoticed: bool,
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
        let who = |m: &M| m.interfaces().unwrap()[0].identity.clone();
        let alike = who(&mice[0]) == who(&mice[1]);
        assert_eq!(
            alike,
            second.is_empty(),
            "the walk knows whether they are alike"
        );
        let port = Port(Arc::new(mice), Arc::default());
        let now = std::sync::atomic::AtomicI64::new(0);
        // Long steps, so that the most changes of a day are never reached.
        let tick = move || Timestamp::from_millis(now.fetch_add(1_200_000, Ordering::Relaxed));
        let clock = Clock::from_source(Arc::new(tick));
        let service = start(&port, &clock, dir.path());
        Self {
            books: std::array::from_fn(|at| Book {
                theirs: port.0[at].truth().macros,
                ..Book::default()
            }),
            originals: BTreeMap::new(),
            records: BTreeMap::new(),
            deleted: None,
            alike,
            unnoticed: false,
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

    /// Whether what is there is one of ours: by the book, or, for one whose store was cut off and arrived, by its record.
    fn is_ours(&self, truth: &Truth, place: u16) -> bool {
        let there = truth.macros.get(&place);
        let book = &self.books[self.here()];
        let theirs = book.theirs.get(&place) == there;
        let mut all = self.kept().into_values().map(|k| Self::of(&k));
        let record = all.any(|(at, bytes)| at == place && Some(&bytes) == there);
        there.is_some() && !theirs && (book.ours.get(&place) == there || record)
    }

    /// What a store left at this place in this mouse is not in the list any more, nor in one that cannot be told apart.
    fn not_told(&mut self, place: u16) {
        // Until the service looks again, one has the name of the other here too.
        let (alike, here) = (self.alike || self.unnoticed, self.here());
        for (at, book) in self.books.iter_mut().enumerate() {
            if at == here || alike {
                book.begun.remove(&place);
            }
        }
    }

    fn book(&mut self) -> &mut Book {
        let here = self.here();
        &mut self.books[here]
    }

    /// The first copy of the buttons was made in the last step: from then on this is what can go back.
    fn copied(&mut self, before: &Truth) {
        let id = self.id();
        let backups = super::backups::Backups::in_data_dir(self.dir.path());
        if !self.originals.contains_key(&id) && matches!(backups.load(id, 1), Ok(Some(_))) {
            self.originals.insert(id, before.clone());
        }
    }

    /// Takes in what another program did while we talked.
    fn meddled(&mut self) -> Option<u16> {
        let place = self.mouse().upset(|u| u.meddled.take());
        if let Some(place) = place {
            let bytes = self.truth().macros[&place].clone();
            let book = self.book();
            book.ours.remove(&place);
            book.begun.remove(&place);
            book.theirs.insert(place, bytes);
        }
        place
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
            let before = self.truth();
            let chosen = self.service.choose_key_copy(id, choice).wait();
            self.copied(&before);
            self.note("copy", &chosen);
        }
    }

    fn a_macro(&mut self) -> Macro {
        if self.dice.below(5) == 0 {
            // The same keys again: then two records can be of one macro.
            let press = MacroPress::Key(KeyStroke::new(0, 4).unwrap());
            let step = MacroStep { press, wait_ms: 50 };
            return Macro::new(vec![step], MacroPlay::Times(1)).unwrap();
        }
        let steps = 1 + self.dice.below(12);
        self.a_macro_of(steps)
    }

    fn a_macro_of(&mut self, steps: usize) -> Macro {
        let step = |dice: &mut Dice| MacroStep {
            press: MacroPress::Key(
                KeyStroke::new(0, u8::try_from(4 + dice.below(26)).unwrap()).unwrap(),
            ),
            wait_ms: u16::try_from(dice.below(400)).unwrap(),
        };
        let steps = (0..steps).map(|_| step(&mut self.dice)).collect();
        Macro::new(steps, MacroPlay::Times(1)).unwrap()
    }

    /// The store of a long macro stops after some of its writes, and the cable stays in.
    fn cuts(&mut self) {
        self.read_keys();
        let (id, before) = (self.id(), self.truth());
        let free = |b: &KeyPosition| before.played(*b).is_none();
        let free: Vec<KeyPosition> = M::BUTTONS.into_iter().filter(free).collect();
        let Some(button) = self.dice.one(&free) else {
            return;
        };
        let steps = M::LONG.start + self.dice.below(M::LONG.len());
        let new = self.a_macro_of(steps);
        let trouble = [Trouble::Silent, Trouble::KeepsNothing, Trouble::KeepsHalf];
        let trouble = self.dice.one(&trouble).unwrap();
        let when = M::cut(trouble, self.dice.below(4));
        self.log.push(format!("  after {when:?}: {trouble:?}"));
        self.mouse().upset(|u| u.arm(Some((when, trouble))));
        let end = self.service.store_macro(id, button, "walk", new).wait();
        self.note("cut", &(button, &end));
        self.was_stored(&before, &end);
        self.was_given(button, &before, &end, true);
        self.copied(&before);
    }

    /// A button gets a macro of ours, and another program takes the place of that one before the button is written.
    fn is_overtaken(&mut self) {
        self.read_keys();
        let (id, before) = (self.id(), self.truth());
        let whole = |m: &StoredMacro| m.there == MacroThere::Whole;
        let all: Vec<MacroId> = self
            .listed()
            .into_iter()
            .filter(whole)
            .map(|m| m.id)
            .collect();
        let free = |b: &KeyPosition| before.played(*b).is_none();
        let free: Vec<KeyPosition> = M::BUTTONS.into_iter().filter(free).collect();
        let (Some(one), Some(button)) = (self.dice.one(&all), self.dice.one(&free)) else {
            return;
        };
        let (place, _) = Self::of(&self.kept()[&one]);
        let when = When::Report(self.dice.below(M::GIVES));
        let trouble = Trouble::Meddles(place, 30);
        self.log.push(format!("  after {when:?}: {trouble:?}"));
        self.mouse().upset(|u| u.arm(Some((when, trouble))));
        let end = self.service.give_macro(id, button, one).wait();
        self.note("overtaken", &(button, one, &end));
        self.was_given(button, &before, &end, true);
        self.copied(&before);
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
        // What a store left is there only until the cable is pulled, so it comes first now and then.
        let left = |m: &&StoredMacro| m.there == MacroThere::Part && m.can_delete;
        let left = all.iter().find(left).filter(|_| self.dice.below(2) == 0);
        if left.is_some() {
            *self.counts.entry("a part").or_default() += 1;
        }
        let what = if left.is_some() {
            7
        } else {
            self.dice.below(12)
        };
        let one = left.cloned().or(one);
        // The other program can come in between, after everything was read and shown.
        let meddled = self.dice.below(4) == 0;
        if meddled {
            self.others();
        }
        let before = self.truth();
        let trouble = trouble || meddled || before.damaged.is_some();
        match (what, one) {
            (0..=3, _) | (_, None) => {
                let new = self.a_macro();
                let end = self.service.store_macro(id, button, "walk", new).wait();
                self.note("store", &(button, &end));
                self.was_stored(&before, &end);
                self.was_given(button, &before, &end, trouble);
            }
            (4..=6, Some(one)) => {
                let end = self.service.give_macro(id, button, one.id).wait();
                self.note("give", &(button, one.id, &end));
                self.was_given(button, &before, &end, trouble);
            }
            (7..=9, Some(one)) => {
                let (place, bytes) = Self::of(&self.kept()[&one.id]);
                let end = self.service.delete_macro(id, one.id).wait();
                self.note("delete", &(one.id, one.can_delete, &end));
                // Its handle can be of before a cable was pulled that nobody saw. Then it stays, and is not offered again.
                let dead = one.there == MacroThere::Part && end == Err(ApiError::NotConnected);
                if one.can_delete && !trouble && !dead && end != Ok(MacroEnd::Done) {
                    self.fail("one that can be deleted was not");
                }
                let again = |m: &StoredMacro| m.id == one.id && m.can_delete;
                let read = dead && self.service.read_macros(id).wait().is_ok();
                if read && self.listed().iter().any(again) {
                    self.fail("a part is offered again with a handle that is dead");
                }
                let gone = !self.truth().macros.contains_key(&place);
                if end == Ok(MacroEnd::Done) && !gone {
                    self.fail("a macro is called deleted and is there");
                }
                // One that was cut off or not confirmed may have arrived. After a refusal nothing may be gone.
                if end == Ok(MacroEnd::Done) {
                    self.deleted = Some((place, bytes));
                }
                if end.is_ok() && gone {
                    self.book().ours.remove(&place);
                }
            }
            (_, Some(one)) => {
                let (place, _) = Self::of(&self.kept()[&one.id]);
                let end = self.service.hide_macro(id, one.id).wait();
                if end.is_ok() {
                    self.not_told(place);
                }
                self.note("hide", &(one.id, one.there, &end));
                if one.can_hide != end.is_ok() {
                    self.fail("hiding is not what the list offered");
                }
            }
        }
        self.copied(&before);
    }

    /// Notes what the mouse got by a store that is called done.
    fn was_stored(&mut self, before: &Truth, end: &Result<MacroEnd, ApiError>) {
        self.meddled();
        let stored = matches!(
            end,
            Ok(MacroEnd::Done | MacroEnd::ButtonNotConfirmed | MacroEnd::ButtonRefused(_))
        );
        let after = self.truth();
        let theirs = &self.books[self.here()].theirs;
        let new = after.macros.iter().filter(|(place, bytes)| {
            before.macros.get(place) != Some(bytes) && theirs.get(place) != Some(bytes)
        });
        let new: Vec<_> = new.map(|(place, bytes)| (*place, bytes.clone())).collect();
        if new.len() > 1 {
            self.fail("one store wrote to two places");
        }
        if stored {
            // None when another program took its place in between.
            for (place, _) in &new {
                self.not_told(*place);
            }
            self.book().ours.extend(new);
        } else if !self.unnoticed {
            let places = new.into_iter().map(|(place, _)| place);
            self.book().begun.extend(places);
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
        let meddled = self.meddled();
        let after = self.truth();
        if end == &Ok(MacroEnd::Done) {
            let ours = |place| self.is_ours(&after, place);
            let plays = after.played(button);
            // When the button played it before, nothing was written, and the other program may have come after our last look.
            let later = plays.is_some() && plays == meddled && before.played(button) == plays;
            if !later && !plays.is_some_and(ours) {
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
            let when = self.dice.below(60);
            self.arm(when);
        }
        let end = self.service.set_key(id, button, change).wait();
        self.note("free", &(button, place, change, &end));
        self.copied(&truth);
        self.meddled();
        let after = self.truth();
        if end == Ok(WriteOutcome::Confirmed) {
            let expected = if change == KeyChange::Original {
                self.originals[&id].blocks[&button].clone()
            } else {
                M::OFF.to_vec()
            };
            if after.blocks[&button] != expected {
                self.fail("a button is called changed and is not");
            }
        }
        if trouble {
            return;
        }
        if truth.damaged == Some(1) {
            if end.is_ok() {
                self.fail("a button of a damaged profile was changed");
            }
        } else if self.is_ours(&truth, place) {
            if end != Ok(WriteOutcome::Confirmed) {
                self.fail("a button that plays ours was not freed");
            }
        } else if after.blocks != truth.blocks {
            self.fail("a button that plays no macro of ours was changed");
        }
    }

    /// "Put every original back" is for every button, also one that another program changed.
    fn all_back(&mut self, trouble: bool) {
        self.read_keys();
        let id = self.id();
        if trouble && self.dice.below(2) == 0 {
            // Then often only a setting is not back.
            self.log.push("  it keeps nothing".to_owned());
            let when = When::Change(0);
            self.mouse()
                .upset(|u| u.arm(Some((when, Trouble::KeepsNothing))));
        } else if trouble {
            let when = self.dice.below(60);
            self.arm(when);
        }
        let before = self.truth();
        let end = self.service.restore_keys(id).wait();
        self.note("all back", &(before.damaged, &end));
        self.meddled();
        self.book().buttons.clear();
        if end != Ok(WriteOutcome::Confirmed) {
            return;
        }
        let (after, first) = (self.truth(), &self.originals[&id]);
        let unknown = self.now().keys.unwrap().no_original;
        let differs = |b: &&KeyPosition| after.blocks[b] != first.blocks[b];
        let mut left = first.blocks.keys().filter(differs);
        if left.any(|b| !unknown.contains(b)) || after.settings != first.settings {
            self.fail("everything is called back and is not");
        }
        if after.damaged == Some(1) {
            self.fail("a damaged profile is called back");
        }
    }

    fn rate(&mut self, trouble: bool) {
        if self.mouse().has_rate(0).is_none() {
            return;
        }
        let id = self.id();
        self.read_keys();
        let read = self.service.read_settings(id).wait();
        let rate = [500, 1000][self.dice.below(2)];
        if trouble {
            let when = self.dice.below(60);
            self.arm(when);
        }
        let before = self.truth();
        let end = self.service.set(id, InputSetting::PollingRate(rate)).wait();
        self.note("rate", &(rate, &read, &end));
        self.copied(&before);
        self.meddled();
        if end == Ok(WriteOutcome::Confirmed) && self.mouse().has_rate(rate) != Some(true) {
            self.fail("the rate is called changed and is not");
        }
    }

    fn arm(&mut self, after: usize) {
        let place = u16::try_from(self.dice.below(M::PLACES.len())).unwrap();
        let key = u8::try_from(4 + self.dice.below(26)).unwrap();
        // Best one of ours, which a button of ours could get or has.
        let ours: Vec<u16> = self.books[self.here()].ours.keys().copied().collect();
        let ours = self.dice.one(&ours).filter(|_| self.dice.below(4) > 0);
        let place = ours.unwrap_or(M::PLACES.start + place);
        let trouble = match self.dice.below(17) {
            0 | 1 => Trouble::Refuses,
            2 | 3 => Trouble::Garbles,
            4 => Trouble::Pulled(true),
            5 => Trouble::Pulled(false),
            6 => Trouble::Busy([2, 9, 90][self.dice.below(3)]),
            7 => Trouble::Late,
            8 => Trouble::Lost,
            9 => Trouble::KeepsNothing,
            10 => Trouble::KeepsHalf,
            11..=13 => Trouble::Silent,
            _ => Trouble::Meddles(place, key),
        };
        // Most of what is said are questions, so half of the troubles wait for a change.
        let waits = !matches!(trouble, Trouble::Meddles(..)) && self.dice.below(2) == 0;
        let after = if waits {
            When::Change(self.dice.below(6))
        } else {
            When::Report(after)
        };
        self.log.push(format!("  after {after:?}: {trouble:?}"));
        self.mouse().upset(|u| u.arm(Some((after, trouble))));
    }

    /// Another program.
    fn others(&mut self) {
        let place = u16::try_from(self.dice.below(M::PLACES.len())).unwrap();
        let place = M::PLACES.start + place;
        let button = self.dice.one(&M::BUTTONS).unwrap();
        let what = self.dice.below(5);
        self.note("others", &(what, place, button));
        match what {
            0 | 1 => {
                let theirs = u8::try_from(4 + self.dice.below(26)).unwrap();
                self.mouse().put(place, Some(theirs));
                let bytes = self.truth().macros.remove(&place).unwrap();
                self.book().ours.remove(&place);
                self.book().begun.remove(&place);
                self.book().theirs.insert(place, bytes);
            }
            2 => {
                self.mouse().put(place, None);
                self.book().ours.remove(&place);
                self.book().theirs.remove(&place);
            }
            _ => {
                // Also one of ours, which then is no button of its own.
                let all: Vec<u16> = self.truth().macros.keys().copied().collect();
                if let Some(place) = self.dice.one(&all) {
                    self.mouse().bind(button, place);
                    let block = self.truth().blocks[&button].clone();
                    let book = self.book();
                    book.buttons.remove(&button);
                    if book.theirs.contains_key(&place) {
                        book.buttons.insert(button, block);
                    }
                }
            }
        }
    }

    fn step(&mut self) {
        let before = self.truth();
        let here = self.here();
        let bound = self.log.len();
        if self.unnoticed && self.dice.below(3) > 0 {
            self.service.refresh();
            self.service.listed().wait().unwrap();
            self.unnoticed = false;
        }
        match self.dice.below(29) {
            0..=6 => self.asks(false),
            7..=10 => {
                let when = self.dice.below(220);
                self.arm(when);
                self.asks(true);
            }
            11..=13 => self.frees(false),
            14 => self.frees(true),
            15 => self.others(),
            16 => {
                self.service = start(&self.port, &self.clock, self.dir.path());
                self.unnoticed = false;
                self.note("restart", &());
            }
            17 => {
                self.mouse().plug_again();
                self.port.1.fetch_add(1, Ordering::Relaxed);
                self.mouse().plug_again();
                self.note("other mouse", &self.here());
                self.unnoticed = true;
            }
            18 | 19 => {
                let profile = [None, Some(1), Some(3)][self.dice.below(3)];
                self.mouse().damage(profile);
                self.note("damage", &self.truth().damaged);
            }
            20 => self.all_back(false),
            21 => self.all_back(true),
            22 => self.rate(false),
            23 => self.rate(true),
            24 => {
                self.all_back(false);
                self.rate(false);
                self.all_back(true);
            }
            25 | 26 => self.cuts(),
            _ => self.is_overtaken(),
        }
        self.mouse().upset(|u| u.arm(None));
        self.meddled();
        let not_ours = |l: &String| l.starts_with("others") || l.starts_with("damage");
        let by_others = self.log[bound..].iter().any(not_ours);
        if here == self.here() && !by_others {
            self.points_to_ours(&before);
        }
        self.holds();
    }

    /// No order of ours may have a button play what is not ours.
    fn points_to_ours(&self, before: &Truth) {
        let after = self.truth();
        let new = after.uses.iter().filter(|u| !before.uses.contains(u));
        for (_, button, place) in new {
            if !self.is_ours(&after, *place) {
                self.fail(&format!("{button:?} got a macro that is not ours: {place}"));
            }
        }
    }

    /// A record goes only with a macro that is called deleted, never because of what was read.
    fn keeps_records(&mut self) {
        let now = self.kept();
        let deleted = self.deleted.take();
        let mut gone = self.records.iter().filter(|(id, _)| !now.contains_key(id));
        if gone.any(|(_, of)| Some(of) != deleted.as_ref()) {
            self.fail("a record of a macro is gone");
        }
        self.records = now.into_iter().map(|(id, k)| (id, Self::of(&k))).collect();
    }

    /// What must hold after every step.
    fn holds(&mut self) {
        self.keeps_records();
        for (book, mouse) in self.books.iter().zip(&*self.port.0) {
            if let Some(wrong) = mouse.upset(|u| u.wrong.take()) {
                self.fail(&wrong);
            }
            let truth = mouse.truth();
            for (place, bytes) in &book.theirs {
                if truth.macros.get(place) != Some(bytes) {
                    self.fail("a macro of another program was changed");
                }
            }
            for (place, bytes) in &book.ours {
                if truth.macros.get(place) != Some(bytes) {
                    self.fail("a macro of ours is gone or changed without a delete");
                }
            }
            for (button, block) in &book.buttons {
                if truth.blocks.get(button) != Some(block) {
                    self.fail("a button of another program was changed");
                }
            }
        }
        let id = self.id();
        let read = self.service.read_macros(id).wait();
        let truth = self.truth();
        if truth.damaged.is_some() {
            let why = read.err().map_or_default(|e| e.to_string());
            if !why.contains("damaged") {
                self.fail(&format!("a damaged profile is not told: {why}"));
            }
            return;
        }
        if let Err(error) = read {
            self.fail(&format!("the macros were not read: {error}"));
        }
        let kept = self.kept();
        let said = self.now().macros.unwrap().value().unwrap().clone();
        let (mut places, mut told) = (Vec::new(), BTreeSet::new());
        for one in &said.stored {
            let (place, bytes) = Self::of(&kept[&one.id]);
            let there = truth.macros.get(&place);
            let right = match one.there {
                MacroThere::Whole => there == Some(&bytes) && !places.contains(&place),
                MacroThere::Part | MacroThere::Other | MacroThere::Damaged => {
                    there.is_some_and(|t| *t != bytes)
                }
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
            if one.there != MacroThere::Gone {
                told.insert(place);
            }
            if matches!(one.there, MacroThere::Whole | MacroThere::Part) {
                places.push(place);
            }
        }
        for place in self.books[self.here()].ours.keys() {
            if !places.contains(place) {
                self.fail(&format!("a macro of ours is not shown: {place}"));
            }
        }
        for place in &self.books[self.here()].begun {
            // The entry is of the other mouse until the service looks again.
            if !self.unnoticed && truth.macros.contains_key(place) && !told.contains(place) {
                self.fail(&format!("what a store left is not shown: {place}"));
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

/// Walks with the seeds of one group.
fn walk<M: Walked>(group: u64) {
    let steps = from_env("DC_WALK_STEPS", 60);
    let seeds = from_env("DC_WALK_SEEDS", M::WALKS);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for n in 0..seeds {
        let from = from_env("DC_WALK_FROM", 0);
        let seed = group.saturating_add(from.saturating_add(n).saturating_mul(M::GROUPS));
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
    razer_4: tests_macros::Mouse, 4;
    razer_5: tests_macros::Mouse, 5;
    razer_6: tests_macros::Mouse, 6;
    razer_7: tests_macros::Mouse, 7;
    razer_8: tests_macros::Mouse, 8;
    razer_9: tests_macros::Mouse, 9;
    logitech_0: tests_logitech::Mouse, 0;
    logitech_1: tests_logitech::Mouse, 1;
    logitech_2: tests_logitech::Mouse, 2;
    logitech_3: tests_logitech::Mouse, 3;
    logitech_4: tests_logitech::Mouse, 4;
    logitech_5: tests_logitech::Mouse, 5;
    logitech_6: tests_logitech::Mouse, 6;
    logitech_7: tests_logitech::Mouse, 7;
}
