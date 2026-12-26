//! A made-up mouse with a memory for macros. Synthetic, built from the behaviour that `docs/research/stored-macros.md`
//! describes: it drops commands while it is busy, refuses to give the length of a macro that is not there, and refuses to
//! make one whose number is taken.

use std::collections::BTreeMap;

use dc_core::Timestamp;
use dc_core::input_keys::{KeyChange, KeyPosition, KeyStroke, MediaKey, MouseButton};
use dc_core::macros::{Macro, MacroPlay, MacroPress, MacroStep};
use proptest::prelude::*;

use super::super::super::settings::{Command, PROFILE, PROFILES};
use super::super::super::{
    CHECKSUM, CLASS, ID, NEVER_SENT, REPORT, STATUS, TRANSACTION, checksum, report,
};
use super::super::{ARGS_LEN, SET};
use super::proof::{Before, MacroUse, Numbers, Uses, part};
use super::steps::{MOST_BYTES, with_hold};
use super::*;
use crate::input::guard::{Frame, Refused, never_sent};
use crate::input::keys::{KeyBackup, KeyDialog, KeyOutcome, Layout, NotChanged, back_up};
use crate::input::macros::{self as api, ButtonTo};
use crate::input::{Family, find};

const NOTHING: [u16; 0] = [];
const V3: u16 = 0x0099;
const NAGA: u16 = 0x00A7;
const V3_PRO: u16 = 0x00AB;

fn model(product: u16) -> &'static Model {
    find(0x1532, product).unwrap()
}

const NONE: [KeyPosition; 0] = [];

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn key(modifiers: u8, usage: u8, wait_ms: u16) -> MacroStep {
    MacroStep {
        press: MacroPress::Key(KeyStroke::new(modifiers, usage).unwrap()),
        wait_ms,
    }
}

fn click(button: MouseButton, wait_ms: u16) -> MacroStep {
    MacroStep {
        press: MacroPress::Mouse(button),
        wait_ms,
    }
}

fn new_macro(steps: usize) -> Macro {
    Macro::new(vec![key(0, 4, 50); steps], MacroPlay::Times(2)).unwrap()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// It says yes to every part and keeps nothing.
    Blank,
    /// It loses the bytes from this offset on.
    LosesFrom(usize),
    /// It says yes to a delete and does nothing.
    KeepsAll,
}

/// What another program does meanwhile.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Rival {
    None,
    /// It makes this macro once the last button of the last profile was asked for.
    AfterButtons(Vec<u8>),
    /// It makes this macro just before ours is made, which is dropped as "busy".
    AtCreate(Vec<u8>),
    /// It puts this in the place of the macro once its last part was read.
    AfterRead(Vec<u8>),
}

#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent moods of a made-up mouse"
)]
struct Mouse {
    product: u16,
    macros: BTreeMap<u16, Vec<u8>>,
    buttons: BTreeMap<(u8, u8, u8), Block>,
    profile: u8,
    /// Most, all and free bytes, recycled ones; `None` when it does not know the question.
    memory: Option<(u16, u32, u32)>,
    /// How many profiles it has.
    profiles: u8,
    /// Numbers that its list leaves out.
    hidden: Vec<u16>,
    /// Buttons it refuses to tell.
    refuses: Vec<u8>,
    /// Profiles of which it refuses to tell any button.
    silent_profiles: Vec<u8>,
    /// So many times it refuses to give the length of a macro that is there.
    refuses_size: u32,
    /// So many times it refuses to give a part of a macro.
    refuses_part: u32,
    /// After a delete it keeps the macro, and gives its length only so many times more.
    lengths_left: Option<u32>,
    refuses_length_later: bool,
    /// Its refusals name this number.
    names: Option<u16>,
    rival: Rival,
    asked_buttons: bool,
    asked_parts: bool,
    fault: Fault,
    /// How many commands after a write it is busy for.
    works: u32,
    busy: u32,
    /// While it is busy it does not answer at all.
    drops: bool,
    /// It answers a write with "busy".
    says_busy: bool,
    /// So many times it says "busy" to a write before it says "done" to it.
    busy_first: u32,
    /// The button it refuses, and how many times.
    refuses_first: Option<(u8, u32)>,
    /// So many times its list leaves out the last macro.
    lags: u32,
    /// The places that the kept copy of its buttons has.
    copied: Vec<(u8, u8)>,
    /// The same, only for the parts of a macro.
    busy_parts: bool,
    /// How often it refuses to give a length after a delete.
    refuses_after_delete: u32,
    away_after: Option<u32>,
    asked: u32,
    /// A write went out that did not reach it.
    lost: bool,
    writes: Vec<(u16, Vec<u8>)>,
}

impl Mouse {
    fn new(product: u16) -> Self {
        let mouse = super::mouse(model(product)).unwrap();
        let mut buttons = BTreeMap::new();
        for profile in 0..=5 {
            for (layer, position) in mouse.places(BOTH) {
                let does = if position <= 5 { position } else { 3 };
                buttons.insert((profile, layer, position), [1, 1, does, 0, 0, 0, 0]);
            }
        }
        // Two macros of another program.
        let macros = BTreeMap::from([(1, vec![1, 9, 2, 9]), (5, vec![1, 7, 0x11, 3, 2, 7])]);
        Self {
            product,
            macros,
            buttons,
            profile: 1,
            memory: Some((100, 90 * 1024, 80 * 1024)),
            profiles: 5,
            hidden: Vec::new(),
            refuses: Vec::new(),
            silent_profiles: Vec::new(),
            refuses_size: 0,
            refuses_part: 0,
            lengths_left: None,
            refuses_length_later: false,
            names: None,
            rival: Rival::None,
            asked_buttons: false,
            asked_parts: false,
            fault: Fault::None,
            works: 0,
            busy: 0,
            drops: false,
            says_busy: false,
            busy_first: 0,
            refuses_first: None,
            lags: 0,
            copied: mouse.places(BOTH).collect(),
            busy_parts: false,
            refuses_after_delete: 0,
            away_after: None,
            asked: 0,
            lost: false,
            writes: Vec::new(),
        }
    }

    fn model(&self) -> &'static Model {
        model(self.product)
    }

    /// Its list, which can lag.
    fn listed(&mut self, from: u16, said: &mut [u8]) {
        let last = self.macros.keys().last().copied();
        let lags = self.lags > 0;
        self.lags = self.lags.saturating_sub(1);
        let hides = |n: &u16| self.hidden.contains(n) || (lags && last == Some(*n));
        let zero = |n: &u16| if hides(n) { 0 } else { *n };
        let all: Vec<u16> = self.macros.keys().map(zero).collect();
        said[2..4].copy_from_slice(&self.count().to_be_bytes());
        let from = all.iter().skip(from.into()).take(32);
        for (n, at) in from.zip((4..).step_by(2)) {
            said[at..][..2].copy_from_slice(&n.to_be_bytes());
        }
    }

    /// The arguments of the answer; `None` when it refuses.
    fn said(&mut self, id: u16, a: &[u8]) -> Option<Vec<u8>> {
        let number = u16::from_be_bytes([a[0], a[1]]);
        let mut said = a.to_vec();
        match id {
            STORAGE => {
                let (most, all, free) = self.memory?;
                said[..2].copy_from_slice(&most.to_be_bytes());
                said[2..6].copy_from_slice(&all.to_be_bytes());
                said[6..10].copy_from_slice(&free.to_be_bytes());
            }
            COUNT => said[..2].copy_from_slice(&self.count().to_be_bytes()),
            LIST => self.listed(number, &mut said),
            SIZE if self.refuses_size > 0 => {
                self.refuses_size = self.refuses_size.saturating_sub(1);
                return None;
            }
            SIZE if self.lengths_left == Some(0) => return None,
            SIZE => {
                self.lengths_left = self.lengths_left.map(|n| n.saturating_sub(1));
                let size = u32::try_from(self.macros.get(&number)?.len()).unwrap();
                said[2..6].copy_from_slice(&size.to_be_bytes());
            }
            READ if self.refuses_part > 0 => {
                self.refuses_part = self.refuses_part.saturating_sub(1);
                return None;
            }
            READ => {
                let from = usize::from(u16::from_be_bytes([a[4], a[5]]));
                let part = self.macros.get(&number)?.get(from..)?.get(..a[6].into())?;
                said[7..][..part.len()].copy_from_slice(part);
            }
            PROFILE => said[0] = self.profile,
            PROFILES => {
                let all = [1, 2, 3, 4, 5].map(|n| if n <= self.profiles { n } else { 0 });
                said[0] = 5;
                said[1..6].copy_from_slice(&all);
            }
            GET if self.refuses.contains(&a[1]) => return None,
            GET if self.refuses_first.is_some_and(|(b, n)| b == a[1] && n > 0) => {
                self.refuses_first = self.refuses_first.map(|(b, n)| (b, n.saturating_sub(1)));
                return None;
            }
            GET if self.silent_profiles.contains(&a[0]) => return None,
            // It refuses to tell of a button it does not have.
            GET => said[3..10].copy_from_slice(self.buttons.get(&(a[0], a[2], a[1]))?),
            CREATE if self.macros.contains_key(&number) => return None,
            CREATE => {
                let size = usize::from(u16::from_be_bytes([a[4], a[5]]));
                // What was there before, as far as the mouse knows.
                self.macros.insert(number, vec![0xA5; size]);
            }
            WRITE => {
                let (from, count) = (
                    usize::from(u16::from_be_bytes([a[4], a[5]])),
                    usize::from(a[6]),
                );
                let kept = match self.fault {
                    Fault::Blank => 0,
                    Fault::LosesFrom(end) => end.saturating_sub(from).min(count),
                    Fault::None | Fault::KeepsAll => count,
                };
                let there = self.macros.get_mut(&number)?.get_mut(from..)?;
                let there = there.get_mut(..count)?;
                there[..kept].copy_from_slice(&a[7..][..kept]);
            }
            DELETE if self.fault == Fault::KeepsAll => {
                self.lengths_left = self.refuses_length_later.then_some(1);
                self.refuses_size = self.refuses_after_delete;
            }
            DELETE => {
                self.macros.remove(&number)?;
            }
            SET => {
                let block = a[3..10].try_into().unwrap();
                self.buttons.insert((a[0], a[2], a[1]), block);
                if a[0] == self.profile {
                    self.buttons.insert((0, a[2], a[1]), block);
                }
            }
            other => panic!("{other:04X} was sent"),
        }
        Some(said)
    }

    fn count(&self) -> u16 {
        self.macros.len().try_into().unwrap()
    }

    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        assert_eq!(frame[TRANSACTION], 0x1F);
        self.asked = self.asked.saturating_add(1);
        if self.away_after.is_some_and(|n| self.asked > n) {
            self.lost |= frame[ID] & 0x80 == 0;
            return Vec::new();
        }
        let id = u16::from_be_bytes([frame[CLASS], frame[ID]]);
        let write = id & 0x80 == 0;
        let mut answer = frame.to_vec();
        if self.busy > 0 {
            self.busy = self.busy.saturating_sub(1);
            assert!(!write, "a write while it is busy is lost");
            if self.drops {
                return vec![0; REPORT];
            }
            answer[STATUS] = 1;
            answer[8..CHECKSUM].fill(0);
            return answer;
        }
        if let Some(theirs) = self.meanwhile(id, &frame[8..CHECKSUM]) {
            // Ours was not looked at.
            if theirs {
                self.writes.push((id, frame[8..CHECKSUM].to_vec()));
                answer[STATUS] = 1;
                answer[CHECKSUM] = checksum(&answer);
                return answer;
            }
        }
        if write {
            self.writes.push((id, frame[8..CHECKSUM].to_vec()));
            self.busy = if id == SET { 0 } else { self.works };
        }
        match self.said(id, &frame[8..CHECKSUM]) {
            Some(_) if write && self.says_busy && id != SET => answer[STATUS] = 1,
            Some(_) if self.busy_parts && id == WRITE => answer[STATUS] = 1,
            Some(said) => {
                answer[STATUS] = 2;
                answer[8..CHECKSUM].copy_from_slice(&said);
            }
            None => {
                answer[STATUS] = 3;
                if let Some(number) = self.names {
                    answer[8..10].copy_from_slice(&number.to_be_bytes());
                }
            }
        }
        answer[CHECKSUM] = checksum(&answer);
        answer
    }

    /// What another program does before this is answered; whether it kept the mouse from looking at a write of ours.
    fn meanwhile(&mut self, id: u16, a: &[u8]) -> Option<bool> {
        let number = u16::from_be_bytes([a[0], a[1]]);
        match self.rival.clone() {
            Rival::AfterButtons(theirs) if id != GET && self.asked_buttons => {
                self.macros.insert(2, theirs);
            }
            Rival::AtCreate(theirs) if id == CREATE => {
                self.macros.insert(number, theirs);
                self.rival = Rival::None;
                return Some(true);
            }
            Rival::AfterRead(theirs) if id != READ && self.asked_parts => {
                self.macros.insert(2, theirs);
            }
            Rival::None | Rival::AfterButtons(_) | Rival::AtCreate(_) | Rival::AfterRead(_) => {
                self.asked_buttons |= id == GET;
                self.asked_parts |= id == READ;
                return None;
            }
        }
        self.rival = Rival::None;
        Some(false)
    }

    fn wrote(&self) -> Vec<u16> {
        self.writes.iter().map(|w| w.0).collect()
    }

    fn talk(&mut self, mut talk: Box<dyn MacroDialog>) -> MacroOutcome {
        let (mut last, mut exchanges, mut late) = (Vec::new(), 0, 0);
        while let Some(next) = talk.next() {
            exchanges = 1_u32.saturating_add(exchanges);
            assert!(exchanges < 20_000, "it never ends");
            if let Some(frame) = next.frame {
                last = self.respond(frame.bytes());
                let write = frame.bytes()[ID] & 0x80 == 0 && last.len() == REPORT;
                late = if write { self.busy_first } else { 0 };
            }
            if next.read && late > 0 {
                late = late.saturating_sub(1);
                let mut busy = last.clone();
                busy[STATUS] = 1;
                busy[CHECKSUM] = checksum(&busy);
                talk.answer(&busy);
            } else if next.read {
                talk.answer(&last);
            }
        }
        talk.outcome()
    }

    fn talk_keys(&mut self, mut talk: Box<dyn KeyDialog>) -> KeyOutcome {
        let mut last = Vec::new();
        while let Some(next) = talk.next() {
            if let Some(frame) = next.frame {
                last = self.respond(frame.bytes());
            }
            talk.answer(&last);
        }
        talk.outcome()
    }

    fn outcome_of_read(&mut self, ours: &[MacroCopy]) -> MacroOutcome {
        let talk = api::read(self.model(), 0, ours).unwrap();
        self.talk(talk)
    }

    fn read(&mut self, ours: &[MacroCopy]) -> MacroReading {
        let outcome = self.outcome_of_read(ours);
        let MacroOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    fn backup(&mut self) -> KeyBackup {
        let talk = crate::input::keys::read(self.model(), 0, (0, 0)).unwrap();
        let KeyOutcome::Read(reading) = self.talk_keys(talk) else {
            panic!("not read");
        };
        back_up(&reading).unwrap()
    }

    fn store(&mut self, copy: &MacroCopy) -> MacroOutcome {
        let talk = Macros::store(self.model(), copy, self.copied.clone()).unwrap();
        self.talk(Box::new(talk))
    }

    fn remove(&mut self, copy: &MacroCopy) -> MacroOutcome {
        let talk = Macros::remove(self.model(), copy, self.copied.clone()).unwrap();
        self.talk(Box::new(talk))
    }

    /// Finds a place for a macro and stores it.
    fn stored(&mut self, new: &Macro) -> InMouse {
        let copy = api::place(&self.read(&[]), new).unwrap();
        let outcome = self.store(&copy);
        let MacroOutcome::Stored(there) = outcome else {
            panic!("{outcome:?}");
        };
        there
    }

    fn give(&mut self, position: u8, to: ButtonTo<'_>, ours: &[InMouse]) -> KeyOutcome {
        let mut backup = self.backup();
        let place = KeyPosition::from(position);
        let talk = api::set_button(self.model(), 0, &mut backup, place, to, (ours, &[]), at(0));
        self.talk_keys(talk.unwrap())
    }
}

// derived-upstream: MatthewSaintBull/freenapse 29577169, src/macros.rs lines 526 and 536 (its own test vector, whose steps
// come from the maker's program), and openrazer/openrazer 0f267ea8, driver/razerchromacommon.c line 1852 (01 and 02 for a
// key, 11 and 12 for a wait).
#[test]
fn steps_are_the_ones_of_the_sources() {
    let bytes = |steps: &[MacroStep]| with_hold(steps, 0).unwrap();
    assert_eq!(bytes(&[key(0, 4, 50)]), [1, 4, 2, 4, 0x11, 50]);
    assert_eq!(bytes(&[key(0, 4, 300)]), [1, 4, 2, 4, 0x12, 1, 0x2C]);
    assert_eq!(bytes(&[key(1, 0, 0)]), [1, 0xE0, 2, 0xE0]);
    assert_eq!(bytes(&[click(MouseButton::Left, 0)]), [8, 1, 8, 0]);
}

// By the same facts: the modifiers are keys, E0 to E7, and go down first and up last. The hold is ours.
#[test]
fn a_key_is_held_and_everything_is_let_go() {
    let both = [key(0b1000_0011, 6, 0)];
    assert_eq!(
        with_hold(&both, 20).unwrap(),
        [
            1, 0xE0, 1, 0xE1, 1, 0xE7, 1, 6, 0x11, 20, 2, 6, 2, 0xE7, 2, 0xE1, 2, 0xE0
        ]
    );
    for (button, bit) in [
        (MouseButton::Left, 1),
        (MouseButton::Right, 2),
        (MouseButton::Back, 8),
        (MouseButton::Forward, 0x10),
    ] {
        let bytes = with_hold(&[click(button, 7)], 20).unwrap();
        assert_eq!(bytes, [8, bit, 0x11, 20, 8, 0, 0x11, 7]);
    }
}

#[test]
fn what_no_two_sources_show_is_refused() {
    let media = MacroStep {
        press: MacroPress::Media(MediaKey::Mute),
        wait_ms: 0,
    };
    for step in [
        click(MouseButton::Middle, 0),
        click(MouseButton::WheelUp, 0),
        click(MouseButton::WheelDown, 0),
        media,
    ] {
        let one = Macro::new(vec![step], MacroPlay::Times(1)).unwrap();
        assert!(matches!(encode(&one), Err(NotStored::NotPossible(_))));
        assert!(!api::can_press(steps::TAKES, step.press));
    }
}

#[test]
fn a_copy_that_leaves_something_down_is_no_copy() {
    let layout = super::mouse(model(V3)).unwrap().layout.unwrap();
    assert!(is_whole(layout, 3, &[1, 4, 0x11, 5, 2, 4]));
    for bad in [
        &[][..],
        &[1, 4],
        &[2, 4],
        &[1, 4, 1, 4, 2, 4],
        &[8, 1],
        &[1, 4, 2, 4, 0x77],
        &[1, 4, 2],
        &[5, 0, 0xE9],
    ] {
        assert!(!is_whole(layout, 3, bad), "{bad:?}");
    }
    assert!(!is_whole(layout, 0, &[1, 4, 2, 4]));
    assert!(is_whole(layout, 3, &[1, 4, 2, 4].repeat(1023)));
    let long: Vec<u8> = [1, 4, 2, 4].repeat(1024);
    assert!(!is_whole(layout, 3, &long));
    // A keyboard has none.
    assert!(!is_whole(Layout::HuntsmanV2, 3, &[1, 4, 2, 4]));
}

#[test]
fn a_new_macro_gets_a_free_number_and_nothing_else_changes() {
    for product in [V3, NAGA, V3_PRO] {
        let mut mouse = Mouse::new(product);
        let before = mouse.clone();
        let reading = mouse.read(&[]);
        assert_eq!((reading.most, reading.free, reading.others), (100, 98, 2));
        assert_eq!((reading.unread, reading.combos_not_tried), (false, true));
        assert_eq!(reading.not_tried, product == V3_PRO);
        let copy = api::place(&reading, &new_macro(20)).unwrap();
        assert_eq!(copy.place(), Place::Number(2));
        assert_eq!(copy.progress(), Progress::Begun(0));
        let MacroOutcome::Stored(there) = mouse.store(&copy) else {
            panic!("not stored");
        };
        assert_eq!(there.copy().progress(), Progress::Whole);
        // 160 bytes are three parts.
        assert_eq!(mouse.wrote(), [CREATE, WRITE, WRITE, WRITE]);
        assert_eq!(mouse.macros.remove(&2).unwrap(), copy.bytes());
        assert_eq!(mouse.macros, before.macros);
        assert_eq!(mouse.buttons, before.buttons);
    }
}

#[test]
fn it_waits_while_the_mouse_is_busy_and_never_writes_twice() {
    for (drops, busy_parts) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut mouse = Mouse::new(V3);
        let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
        (mouse.works, mouse.drops, mouse.busy_parts) = (6, drops, busy_parts);
        assert!(matches!(mouse.store(&copy), MacroOutcome::Stored(_)));
        assert_eq!(mouse.wrote(), [CREATE, WRITE, WRITE, WRITE]);
        assert_eq!(mouse.macros[&2], copy.bytes());
    }
    // When the mouse was busy as the macro was to be made, nobody can tell whose macro has the number now.
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    mouse.says_busy = true;
    let not_kept = MacroOutcome::NotKept(Progress::Begun(0));
    assert_eq!(mouse.store(&copy), not_kept);
    assert_eq!(mouse.wrote(), [CREATE]);
    // One that is busy for ever: the rest is not sent, and nothing is called done.
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    mouse.works = u32::MAX;
    assert_eq!(
        mouse.store(&copy),
        MacroOutcome::NotConfirmed(ReadError::NoReply, Progress::Begun(0))
    );
    assert_eq!(mouse.wrote(), [CREATE]);
}

#[test]
fn a_macro_that_the_mouse_did_not_keep_is_not_called_stored() {
    for (fault, seen) in [
        (Fault::Blank, 0),
        (Fault::LosesFrom(64), 64),
        (Fault::LosesFrom(100), 64),
    ] {
        let mut mouse = Mouse::new(V3);
        let mut copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
        mouse.fault = fault;
        let progress = Progress::Begun(seen);
        assert_eq!(mouse.store(&copy), MacroOutcome::NotKept(progress));
        // It is there, and shown as cut off.
        copy.came_to(progress);
        let reading = mouse.read(std::slice::from_ref(&copy));
        assert_eq!(reading.ours[0].there, There::Part);
        assert_eq!(reading.next, Some(Place::Number(3)));
        // Only what was seen to be ours is deleted, and only of one of which something was seen.
        mouse.writes.clear();
        let gone = mouse.remove(&copy);
        if seen == 0 {
            assert_eq!(gone, MacroOutcome::Refused(NotStored::NotOurs));
            assert_eq!(mouse.wrote(), NOTHING);
        } else {
            assert_eq!(gone, MacroOutcome::Removed);
            assert_eq!(mouse.wrote(), [DELETE]);
        }
    }
}

#[test]
fn a_cut_off_macro_is_deleted_only_on_the_same_connection() {
    let mut mouse = Mouse::new(V3);
    let mut copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    mouse.fault = Fault::LosesFrom(64);
    let _ = mouse.store(&copy);
    copy.came_to(Progress::Begun(64));
    let mut backup = mouse.backup();
    let later = api::remove(mouse.model(), 0, &mut backup, &copy, false, at(0));
    assert_eq!(later.err(), Some(NotStored::NotOurs));
    let talk = api::remove(mouse.model(), 0, &mut backup, &copy, true, at(0)).unwrap();
    assert_eq!(mouse.talk(talk), MacroOutcome::Removed);
}

#[test]
fn a_macro_that_is_there_is_not_written_again() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    mouse.writes.clear();
    let again = mouse.store(there.copy());
    assert_eq!(again, MacroOutcome::Stored(there));
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn a_number_taken_meanwhile_is_left_alone() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    for theirs in [vec![1, 8, 2, 8], vec![0; copy.bytes().len()]] {
        mouse.macros.insert(2, theirs);
        let before = mouse.macros.clone();
        let taken = MacroOutcome::Refused(NotStored::PlaceTaken);
        assert_eq!(mouse.store(&copy), taken);
        assert_eq!((mouse.wrote().len(), &mouse.macros), (0, &before));
    }
}

#[test]
fn nothing_is_stored_while_the_list_leaves_out_a_macro() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    mouse.hidden = vec![5];
    let reading = mouse.read(&[]);
    assert_eq!((reading.free, reading.unread, reading.others), (0, true, 2));
    let why = NotStored::Mouse(proof::LISTS);
    assert_eq!(api::place(&reading, &new_macro(3)), Err(why));
    assert!(matches!(
        mouse.store(&copy),
        MacroOutcome::Refused(NotStored::Mouse(_))
    ));
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn a_mouse_without_the_memory_says_so() {
    // The second is one that answered "yes" with zeros everywhere.
    for memory in [None, Some((0, 0, 0))] {
        let mut mouse = Mouse::new(V3_PRO);
        mouse.memory = memory;
        let none = MacroOutcome::Refused(NotStored::NoMemory);
        assert_eq!(mouse.outcome_of_read(&[]), none);
    }
    assert!(Macros::read(model(0x026C), &[]).is_none(), "a keyboard");
    let of_layout = |p| super::mouse(model(p)).unwrap().layout;
    assert!(of_layout(0x00BE).is_none() && Macros::read(model(0x00BE), &[]).is_none());
}

#[test]
fn a_full_mouse_takes_no_more() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    // One page would do for the macro, and one must stay.
    mouse.memory = Some((100, 90 * 1024, 511));
    assert_eq!(mouse.read(&[]).free, 0);
    assert_eq!(mouse.store(&copy), MacroOutcome::Refused(NotStored::NoRoom));
    mouse.memory = Some((2, 90 * 1024, 80 * 1024));
    assert_eq!(mouse.read(&[]).free, 0);
    assert_eq!(mouse.store(&copy), MacroOutcome::Refused(NotStored::NoRoom));
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn the_list_is_read_to_its_end() {
    let mut mouse = Mouse::new(V3);
    mouse.macros = (1..=70).map(|n| (n, vec![1, 9, 2, 9])).collect();
    let reading = mouse.read(&[]);
    assert_eq!(
        (reading.others, reading.free, reading.unread),
        (70, 30, false)
    );
    assert_eq!(reading.next, Some(Place::Number(71)));
}

#[test]
fn the_longest_macro_is_4093_bytes() {
    let mouse = Mouse::new(V3);
    let layout = super::mouse(mouse.model()).unwrap().layout.unwrap();
    // 1,022 taps of four bytes and one with a wait instead of its last.
    let mut bytes = [1, 4, 2, 4].repeat(1021);
    bytes.extend([1, 4, 0x11, 9, 0x12, 0, 9, 2, 4]);
    assert_eq!(bytes.len(), MOST_BYTES);
    let copy = MacroCopy::begun(layout, Place::Number(2), bytes, new_macro(1));
    let mut mouse = mouse;
    assert!(matches!(mouse.store(&copy), MacroOutcome::Stored(_)));
    assert_eq!(mouse.wrote().len(), 65);
    assert_eq!(mouse.macros[&2], copy.bytes());
    let mut reading = mouse.read(&[]);
    assert_eq!(reading.room, MOST_BYTES);
    reading.room = 23;
    // Three taps of eight bytes.
    assert_eq!(api::place(&reading, &new_macro(3)), Err(NotStored::TooLong));
}

/// Pulls the cable at every exchange. Nothing but the macro of `copy` may change, and nothing is called done that is not.
fn pull(mouse: &Mouse, copy: &MacroCopy, does: fn(&mut Mouse, &MacroCopy) -> MacroOutcome) {
    let mut whole = mouse.clone();
    whole.asked = 0;
    let _ = does(&mut whole, copy);
    let Place::Number(number) = copy.place() else {
        panic!("no number");
    };
    for after in 0..whole.asked {
        let mut pulled = mouse.clone();
        (pulled.asked, pulled.away_after) = (0, Some(after));
        pulled.writes.clear();
        let outcome = does(&mut pulled, copy);
        if pulled.writes.is_empty() && !pulled.lost {
            assert_eq!(outcome, MacroOutcome::NotRead(ReadError::NoReply));
        } else {
            let not_sure = matches!(outcome, MacroOutcome::NotConfirmed(ReadError::NoReply, _));
            assert!(not_sure, "{after}: {outcome:?}");
        }
        let others = |m: &Mouse| {
            let mut all = m.macros.clone();
            all.remove(&number);
            all
        };
        assert_eq!(others(&pulled), others(mouse));
        assert_eq!(pulled.buttons, mouse.buttons);
        // It can be read again, and whatever is left is not taken for a free place.
        pulled.away_after = None;
        let mut left = copy.clone();
        if let MacroOutcome::NotConfirmed(_, progress) = outcome {
            left.came_to(progress);
        }
        let reading = pulled.read(&[left]);
        assert_ne!(reading.next, Some(copy.place()));
        let there = reading.ours[0].there;
        assert_eq!(
            there == There::Nothing,
            !pulled.macros.contains_key(&number)
        );
    }
}

#[test]
fn a_cable_pulled_at_any_moment_harms_nothing_else() {
    // One profile: the others are only more of the same questions.
    let mut mouse = Mouse::new(V3);
    (mouse.works, mouse.profiles) = (1, 1);
    let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    pull(&mouse, &copy, Mouse::store);
    let there = mouse.stored(&new_macro(20));
    pull(&mouse, there.copy(), Mouse::remove);
}

// Synthetic: the table of this mouse leaves out its wheel, its profile button and its wheel mode button, which others list.
#[test]
fn a_macro_on_a_button_that_only_other_mice_list_is_in_use_too() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    let table = super::mouse(mouse.model()).unwrap();
    for position in [0x09, 0x0A, 0x0E, 0x6A] {
        let mut used = mouse.clone();
        assert!(!table.has(position), "{position:#x}");
        let plays = [3, 3, 0, 2, 2, 0, 0];
        used.buttons.insert((3, 1, position), plays);
        let end = used.remove(there.copy());
        assert!(
            matches!(end, MacroOutcome::Refused(NotStored::InUse(_))),
            "{position:#x}"
        );
    }
    assert_eq!(mouse.remove(there.copy()), MacroOutcome::Removed);
}

#[test]
fn a_macro_is_confirmed_without_a_write() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(20));
    mouse.writes.clear();
    let confirm = |mouse: &mut Mouse| {
        let dialog = api::confirm(mouse.model(), 0, there.copy()).unwrap();
        mouse.talk(dialog)
    };
    assert_eq!(confirm(&mut mouse), MacroOutcome::Stored(there.clone()));
    mouse.macros.get_mut(&2).unwrap()[100] ^= 1;
    let not_ours = MacroOutcome::Refused(NotStored::NotOurs);
    assert_eq!(confirm(&mut mouse), not_ours);
    mouse.macros.remove(&2);
    assert_eq!(confirm(&mut mouse), not_ours);
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn only_a_macro_of_ours_that_nothing_plays_is_deleted() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(20));
    let copy = there.copy();
    let theirs = Mouse::new(V3).macros;
    mouse.writes.clear();
    // One byte of it is another, or its length.
    for change in [
        |bytes: &mut Vec<u8>| bytes[70] ^= 1,
        |bytes: &mut Vec<u8>| bytes.push(0),
        |bytes: &mut Vec<u8>| bytes.truncate(64),
    ] {
        let mut other = mouse.clone();
        change(other.macros.get_mut(&2).unwrap());
        assert_eq!(
            other.remove(copy),
            MacroOutcome::Refused(NotStored::NotOurs)
        );
        assert_eq!(other.wrote(), NOTHING);
    }
    // A button plays it: in another profile, in the second layer, and in every way there is.
    for (profile, layer) in [(1, 0), (4, 0), (1, 1), (5, 1)] {
        for kind in [3, 4, 5, 0x0F] {
            let mut used = mouse.clone();
            used.buttons
                .insert((profile, layer, 4), [kind, 2, 0, 2, 0, 0, 0]);
            let MacroOutcome::Refused(NotStored::InUse(by)) = used.remove(copy) else {
                panic!("it is in use");
            };
            assert_eq!(by.profile, profile);
            assert_eq!(used.wrote(), NOTHING);
            let reading = used.read(std::slice::from_ref(copy));
            assert_eq!(reading.ours[0].on, [by]);
        }
    }
    let kept = MacroOutcome::StillThere;
    let mut stubborn = mouse.clone();
    stubborn.fault = Fault::KeepsAll;
    assert_eq!(stubborn.remove(copy), kept);
    assert_eq!(stubborn.wrote(), [DELETE]);
    // The list leaves out another one after a macro was deleted: that does not matter here.
    mouse.hidden = vec![5];
    assert_eq!(mouse.remove(copy), MacroOutcome::Removed);
    assert_eq!(mouse.macros, theirs);
    // And when it is gone already nothing is sent, and nothing is called removed.
    mouse.writes.clear();
    assert!(matches!(
        mouse.remove(copy),
        MacroOutcome::Refused(NotStored::Mouse(_))
    ));
    mouse.hidden.clear();
    let not_there = MacroOutcome::Refused(NotStored::NotThere);
    assert_eq!(mouse.remove(copy), not_there);
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn a_button_that_is_not_told_stops_everything_but_reading() {
    // This one has every button of its table, so that a refusal is no "it does not have it".
    let mut mouse = Mouse::new(V3_PRO);
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    let there = mouse.clone().stored(&new_macro(3));
    mouse.refuses = vec![0x34];
    let reading = mouse.read(&[]);
    assert_eq!((reading.free, reading.unread), (0, true));
    let refused = |outcome| matches!(outcome, MacroOutcome::Refused(NotStored::Mouse(_)));
    assert!(refused(mouse.store(&copy)));
    mouse.macros.insert(2, there.copy().bytes().to_vec());
    assert!(refused(mouse.remove(there.copy())));
    assert_eq!(mouse.wrote(), NOTHING);
    // The V3 can lack a button of its table.
    let mut mouse = Mouse::new(V3);
    mouse.refuses = vec![0x34];
    assert_eq!(mouse.read(&[]).free, 98);
}

#[test]
fn a_number_that_a_button_still_plays_is_not_free() {
    let mut mouse = Mouse::new(V3);
    // Bound to a macro that was deleted.
    mouse.buttons.insert((3, 1, 5), [3, 3, 0, 2, 1, 0, 0]);
    let reading = mouse.read(&[]);
    assert_eq!(reading.next, Some(Place::Number(3)));
}

// The blocks: derived-upstream, Renari/naga-synapse 75329d1f, PROTOCOL.md lines 110 and 111, and MatthewSaintBull/freenapse
// 29577169, src/config.rs lines 1529 to 1531.
#[test]
fn a_button_gets_the_macro_and_its_original_back() {
    let held = Macro::new(vec![key(0, 5, 0)], MacroPlay::WhileHeld).unwrap();
    for (new, does) in [
        (new_macro(3), [3, 3, 0, 2, 2, 0, 0]),
        (held, [4, 2, 0, 2, 0, 0, 0]),
    ] {
        let mut mouse = Mouse::new(V3);
        let there = mouse.stored(&new);
        let before = mouse.buttons.clone();
        let mut backup = mouse.backup();
        let place = KeyPosition(4);
        let set = |backup: &mut KeyBackup, to, ours: &[InMouse], ms| {
            api::set_button(model(V3), 0, backup, place, to, (ours, &[]), at(ms))
        };
        let talk = set(&mut backup, ButtonTo::Macro(&there), &[], 0).unwrap();
        assert!(matches!(mouse.talk_keys(talk), KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.buttons[&(1, 0, 4)], does);
        // Without the macro beside it, it is one that could not be put back.
        let original = ButtonTo::Key(KeyChange::Original);
        let talk = set(&mut backup, original, &[], 10_000).unwrap();
        let refused = KeyOutcome::Refused(NotChanged::NoWayBack);
        assert_eq!(mouse.talk_keys(talk), refused);
        let ours = std::slice::from_ref(&there);
        let talk = set(&mut backup, original, ours, 20_000).unwrap();
        assert!(matches!(mouse.talk_keys(talk), KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.buttons, before);
    }
}

#[test]
fn main_buttons_and_macros_of_others_stay() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    let mut backup = mouse.backup();
    for main in [1, 2] {
        let to = ButtonTo::Macro(&there);
        let refused = api::set_button(
            model(V3),
            0,
            &mut backup,
            main.into(),
            to,
            (&[], &[]),
            at(0),
        );
        assert!(matches!(refused.err(), Some(NotChanged::ReadOnly(_))));
    }
    // Another program put its own macro there since, or plays ours in a way that we did not choose.
    for theirs in [[3, 3, 0, 5, 1, 0, 0], [5, 2, 0, 2, 0, 0, 0]] {
        for profile in [0, 1] {
            mouse.buttons.insert((profile, 0, 4), theirs);
        }
        let ours = std::slice::from_ref(&there);
        for to in [ButtonTo::Macro(&there), ButtonTo::Key(KeyChange::Off)] {
            let place = KeyPosition(4);
            let mut backup = backup.clone();
            let talk =
                api::set_button(model(V3), 0, &mut backup, place, to, (ours, &[]), at(0)).unwrap();
            let refused = KeyOutcome::Refused(NotChanged::NoWayBack);
            assert_eq!(mouse.talk_keys(talk), refused);
        }
        assert_eq!(mouse.buttons[&(1, 0, 4)], theirs);
    }
    // And no macro takes the last left click.
    let mut mouse = Mouse::new(V3);
    for profile in [0, 1] {
        mouse.buttons.insert((profile, 0, 1), [0; 7]);
        mouse.buttons.insert((profile, 0, 4), [1, 1, 1, 0, 0, 0, 0]);
    }
    let there = mouse.stored(&new_macro(3));
    let last = mouse.give(4, ButtonTo::Macro(&there), &[]);
    assert_eq!(last, KeyOutcome::Refused(NotChanged::LeftClick));
}

/// The report of a write about a macro.
fn frame(id: u16, arguments: Vec<u8>) -> Vec<u8> {
    let key = Key {
        id,
        arguments,
        round: 0,
    };
    report(0x1F, &Command::new(id, proof::length(&key), key.arguments))
}

fn copy_of(number: u16) -> MacroCopy {
    let layout = super::mouse(model(V3)).unwrap().layout.unwrap();
    let new = new_macro(20);
    MacroCopy::begun(layout, Place::Number(number), encode(&new).unwrap(), new)
}

fn of_v3() -> (&'static super::Mouse, &'static Model) {
    (super::mouse(model(V3)).unwrap(), model(V3))
}

fn unused() -> Uses {
    Uses {
        all: Vec::new(),
        whole: true,
    }
}

#[test]
fn no_write_about_a_macro_is_a_frame_by_itself() {
    let copy = copy_of(2);
    let create = proof::create(&copy).unwrap();
    let write = part(&copy, 0, true).unwrap();
    let button = vec![1, 4, 0, 3, 3, 0, 2, 1, 0, 0];
    let mut all = vec![
        frame(CREATE, create),
        frame(WRITE, write),
        frame(SET, button),
    ];
    // Deleting: whatever the number and however long it says it is.
    for length in [0, 2, 3, 6, ARGS_LEN] {
        for number in [0_u16, 1, 2, 0xFFFF] {
            let command = Command::new(DELETE, length, number.to_be_bytes().to_vec());
            all.push(report(0x1F, &command));
        }
    }
    for bytes in all {
        assert_eq!(Frame::new(Family::Razer, bytes), Err(Refused));
    }
    // And what stays closed is on the list of what is never sent.
    for never in [0x0604, 0x060A, 0x060C] {
        assert!(never_sent(Family::Razer).iter().any(|n| n.command == never));
    }
    assert!(NEVER_SENT.iter().all(|n| n.command != DELETE));
}

#[test]
fn a_new_macro_needs_every_proof_that_its_number_is_free() {
    let copy = copy_of(2);
    let numbers = Numbers {
        count: 2,
        total: 2,
        all: vec![1, 5],
    };
    let uses = unused();
    let good = || Before {
        numbers: &numbers,
        most: 100,
        free: 512,
        size: None,
        uses: &uses,
    };
    let check = |now: &Before<'_>| MacroUse::store(of_v3(), &copy, now).err();
    assert_eq!(check(&good()), None);
    let listed = |count, total, all: &[u16]| Numbers {
        count,
        total,
        all: all.to_vec(),
    };
    // A count that differs, a hidden number, one listed twice.
    for bad in [
        listed(3, 2, &[1, 5]),
        listed(2, 3, &[1, 5]),
        listed(2, 2, &[1]),
        listed(2, 2, &[1, 1]),
    ] {
        let now = Before {
            numbers: &bad,
            ..good()
        };
        assert!(matches!(check(&now), Some(NotStored::Mouse(_))));
    }
    let taken = listed(2, 2, &[1, 2]);
    let now = Before {
        numbers: &taken,
        ..good()
    };
    assert_eq!(check(&now), Some(NotStored::PlaceTaken));
    let now = Before {
        size: Some(0),
        ..good()
    };
    assert_eq!(check(&now), Some(NotStored::PlaceTaken));
    for (most, free) in [(2, 512), (100, 511)] {
        let now = Before {
            most,
            free,
            ..good()
        };
        assert_eq!(check(&now), Some(NotStored::NoRoom));
    }
    let unread = Uses::default();
    let now = Before {
        uses: &unread,
        ..good()
    };
    assert!(matches!(check(&now), Some(NotStored::Mouse(_))));
    let by = Use {
        profile: 3,
        position: KeyPosition(4),
    };
    let played = Uses {
        all: vec![(2, by)],
        whole: true,
    };
    let now = Before {
        uses: &played,
        ..good()
    };
    assert_eq!(check(&now), Some(NotStored::InUse(by)));
    let other = (super::mouse(model(NAGA)).unwrap(), model(NAGA));
    let wrong = MacroUse::store(other, &copy, &good()).err();
    assert_eq!(wrong, Some(NotStored::OtherDevice));
}

#[test]
fn a_proof_is_for_its_own_bytes_alone() {
    let copy = copy_of(2);
    let (numbers, uses) = (Numbers::default(), unused());
    let now = Before {
        numbers: &numbers,
        most: 100,
        free: 4096,
        size: None,
        uses: &uses,
    };
    let store = MacroUse::store(of_v3(), &copy, &now).unwrap();
    let passes = |by: &MacroUse, bytes| Frame::razer_macro(bytes, by).is_ok();
    let mine = [
        frame(CREATE, proof::create(&copy).unwrap()),
        frame(WRITE, part(&copy, 0, true).unwrap()),
        frame(WRITE, part(&copy, 128, true).unwrap()),
    ];
    for bytes in &mine {
        assert!(passes(&store, bytes.clone()));
        // Any other byte is another command.
        for at in (0..CHECKSUM).chain([REPORT - 1]) {
            let mut other = bytes.clone();
            other[at] ^= 1;
            other[CHECKSUM] = checksum(&other);
            assert!(!passes(&store, other), "byte {at}");
        }
    }
    let other = copy_of(3);
    assert!(!passes(
        &store,
        frame(CREATE, proof::create(&other).unwrap())
    ));
    let delete = |number: u16| frame(DELETE, number.to_be_bytes().to_vec());
    assert!(!passes(&store, delete(2)));
    let whole = InMouse::seen(copy.clone());
    let size = (160, 160);
    let remove = MacroUse::remove(of_v3(), whole.copy(), size, &uses).unwrap();
    assert!(passes(&remove, delete(2)));
    assert!(!passes(&remove, delete(3)) && !passes(&remove, mine[0].clone()));
    assert!(!passes(&remove, frame(0x060A, vec![0, 0, 0, 2, 0, 0])));
}

#[test]
fn deleting_needs_every_proof() {
    let uses = unused();
    let whole = InMouse::seen(copy_of(2)).copy().clone();
    let check =
        |copy: &MacroCopy, size, uses: &Uses| MacroUse::remove(of_v3(), copy, size, uses).err();
    assert_eq!(check(&whole, (160, 160), &uses), None);
    for size in [(160, 128), (160, 0), (161, 160), (128, 128)] {
        assert_eq!(check(&whole, size, &uses), Some(NotStored::NotOurs));
    }
    // One that was cut off: what was seen of it, and its length.
    let mut begun = copy_of(2);
    assert_eq!(check(&begun, (160, 160), &uses), Some(NotStored::NotOurs));
    begun.came_to(Progress::Begun(64));
    assert_eq!(check(&begun, (160, 64), &uses), None);
    assert_eq!(check(&begun, (160, 0), &uses), Some(NotStored::NotOurs));
    assert_eq!(check(&begun, (64, 64), &uses), Some(NotStored::NotOurs));
    assert!(matches!(
        check(&whole, (160, 160), &Uses::default()),
        Some(NotStored::Mouse(_))
    ));
    let by = Use {
        profile: 2,
        position: KeyPosition(5),
    };
    let played = Uses {
        all: vec![(2, by)],
        whole: true,
    };
    let in_use = Some(NotStored::InUse(by));
    assert_eq!(check(&whole, (160, 160), &played), in_use);
    let other = (super::mouse(model(NAGA)).unwrap(), model(NAGA));
    let wrong = MacroUse::remove(other, &whole, (160, 160), &uses).err();
    assert_eq!(wrong, Some(NotStored::OtherDevice));
}

#[test]
fn a_macro_goes_only_on_a_button_that_is_changed_here() {
    let ours = [copy_of(2)];
    let raw = |layer, position, block| RawKey {
        layer,
        position,
        block,
    };
    let good: Block = [3, 3, 0, 2, 2, 0, 0];
    let allowed = |profile, key| MacroUse::button(of_v3(), profile, key, &ours).is_some();
    assert!(allowed(1, raw(0, 4, good)));
    for (profile, key) in [
        (0, raw(0, 4, good)),
        (6, raw(0, 4, good)),
        // The left and the right button in both layers, and one it does not have.
        (1, raw(0, 1, good)),
        (1, raw(0, 2, good)),
        (1, raw(1, 1, good)),
        (1, raw(1, 2, good)),
        (1, raw(0, 0x40, good)),
        // Another macro, other times, another way of playing it.
        (1, raw(0, 4, [3, 3, 0, 5, 2, 0, 0])),
        (1, raw(0, 4, [3, 3, 0, 2, 9, 0, 0])),
        (1, raw(0, 4, [5, 2, 0, 2, 0, 0, 0])),
        (1, raw(0, 4, [0; 7])),
    ] {
        assert!(!allowed(profile, key), "{profile} {key:?}");
    }
    // The second layer of a Basilisk V3 is changed here, that of a Viper 8KHz is not.
    assert!(allowed(1, raw(1, 4, good)));
    let viper = (super::mouse(model(0x0091)).unwrap(), model(0x0091));
    let new = new_macro(3);
    let place = Place::Number(2);
    let copy = MacroCopy::begun(viper.0.layout.unwrap(), place, encode(&new).unwrap(), new);
    let block = steps::block(&copy).unwrap();
    let on = |layer| MacroUse::button(viper, 1, raw(layer, 4, block), std::slice::from_ref(&copy));
    assert!(on(0).is_some() && on(1).is_none());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn no_other_macro_and_no_button_is_ever_changed(
        theirs in proptest::collection::btree_map(1_u16..60, proptest::collection::vec(any::<u8>(), 1..90), 0..6),
        steps in 1_usize..30,
        fault in prop_oneof![
            Just(Fault::None), Just(Fault::Blank), Just(Fault::KeepsAll),
            (0_usize..200).prop_map(Fault::LosesFrom),
        ],
        works in 0_u32..5,
        flags in any::<[bool; 2]>(),
        away in proptest::option::of(0_u32..320),
    ) {
        let mut mouse = Mouse::new(V3);
        mouse.macros = theirs.clone();
        let copy = api::place(&mouse.read(&[]), &new_macro(steps)).unwrap();
        let Place::Number(number) = copy.place() else {
            panic!("no number");
        };
        let buttons = mouse.buttons.clone();
        (mouse.fault, mouse.works) = (fault, works);
        [mouse.drops, mouse.says_busy] = flags;
        (mouse.asked, mouse.away_after) = (0, away);
        let mut kept = copy.clone();
        match mouse.store(&copy) {
            MacroOutcome::Stored(there) => {
                prop_assert_eq!(&mouse.macros[&number], copy.bytes());
                kept = there.copy().clone();
            }
            MacroOutcome::NotKept(progress) | MacroOutcome::NotConfirmed(_, progress) => {
                kept.came_to(progress);
            }
            MacroOutcome::NotRead(_) => {}
            other @ (MacroOutcome::Read(_)
            | MacroOutcome::Refused(_)
            | MacroOutcome::Removed
            | MacroOutcome::StillThere) => prop_assert!(false, "{other:?}"),
        }
        let _ = mouse.remove(&kept);
        let writes = mouse.writes.iter().all(|(_, a)| a[..2] == number.to_be_bytes());
        prop_assert!(writes, "a write to another number");
        mouse.macros.remove(&number);
        prop_assert_eq!(&mouse.macros, &theirs);
        prop_assert_eq!(&mouse.buttons, &buttons);
    }

    #[test]
    fn any_answer_is_survived(answers in proptest::collection::vec(
        proptest::collection::vec(any::<u8>(), 0..100), 0..60,
    )) {
        let mut talk = Macros::store(model(V3), &copy_of(2), Vec::new()).unwrap();
        for answer in answers {
            if talk.next().is_none() { break; }
            talk.answer(&answer);
        }
        prop_assert!(matches!(talk.outcome(), MacroOutcome::NotRead(_)));
    }
}

// ---- What the review of 2026-12-25 found: another program at the same time, and answers that say less than they seem to.

#[test]
fn a_macro_that_another_program_makes_meanwhile_is_never_written_to() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    // Of the same length as ours, so that the length alone does not tell.
    let theirs = [1, 9, 2, 9].repeat(40);
    assert_eq!(theirs.len(), copy.bytes().len());
    for (rival, wrote) in [
        (Rival::AfterButtons(theirs.clone()), &[][..]),
        (Rival::AtCreate(theirs.clone()), &[CREATE][..]),
    ] {
        let mut mouse = mouse.clone();
        (mouse.rival, mouse.asked_buttons) = (rival.clone(), false);
        let end = mouse.store(&copy);
        assert_eq!(mouse.wrote(), wrote, "{rival:?}");
        assert_eq!(mouse.macros[&2], theirs, "{rival:?}");
        let nothing_is_ours = matches!(
            end,
            MacroOutcome::Refused(NotStored::PlaceTaken)
                | MacroOutcome::NotKept(Progress::Begun(0))
        );
        assert!(nothing_is_ours, "{rival:?}: {end:?}");
        // So it is not deleted either.
        let mut left = copy.clone();
        left.came_to(Progress::Begun(0));
        mouse.writes.clear();
        assert!(matches!(mouse.remove(&left), MacroOutcome::Refused(_)));
        assert_eq!(mouse.wrote(), NOTHING);
    }
}

#[test]
fn only_parts_that_the_mouse_said_it_took_count_as_ours() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    // Every part is answered with "busy", and the last is lost: what is read back could be from anybody.
    (mouse.busy_parts, mouse.fault) = (true, Fault::LosesFrom(128));
    let end = MacroOutcome::NotKept(Progress::Begun(0));
    assert_eq!(mouse.store(&copy), end);
}

#[test]
fn a_profile_that_tells_nothing_stops_a_delete_and_a_new_macro() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    let there = mouse.clone().stored(&new_macro(3));
    mouse.silent_profiles = vec![4];
    let refused = |outcome| matches!(outcome, MacroOutcome::Refused(NotStored::Mouse(_)));
    assert!(refused(mouse.store(&copy)));
    mouse.macros.insert(2, there.copy().bytes().to_vec());
    mouse.buttons.insert((4, 0, 4), [3, 3, 0, 2, 2, 0, 0]);
    assert!(refused(mouse.remove(there.copy())));
    assert_eq!(mouse.wrote(), NOTHING);
    // One button that only this profile does not tell.
    mouse.silent_profiles.clear();
    mouse.buttons.remove(&(4, 0, 0x34));
    mouse.buttons.insert((4, 0, 4), [1, 1, 4, 0, 0, 0, 0]);
    assert!(refused(mouse.remove(there.copy())));
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn what_the_mouse_does_now_is_looked_at_too() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    mouse.writes.clear();
    mouse.buttons.insert((0, 0, 4), [3, 3, 0, 2, 2, 0, 0]);
    let now = Use {
        profile: 0,
        position: KeyPosition(4),
    };
    assert_eq!(
        mouse.remove(there.copy()),
        MacroOutcome::Refused(NotStored::InUse(now))
    );
    let reading = mouse.read(std::slice::from_ref(there.copy()));
    assert_eq!(reading.ours[0].on, [now]);
    // Its number is not free either.
    mouse.macros.remove(&2);
    assert_eq!(mouse.read(&[]).next, Some(Place::Number(3)));
    assert_eq!(mouse.wrote(), NOTHING);
    // A mouse that tells only what it stored is read as before.
    let mut mouse = Mouse::new(V3);
    mouse.silent_profiles = vec![0];
    assert_eq!(mouse.read(&[]).free, 98);
}

#[test]
fn a_macro_is_gone_only_when_everything_says_so() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    mouse.writes.clear();
    // It refuses for a moment to tell of a macro that is there.
    let mut moment = mouse.clone();
    moment.refuses_size = 2;
    assert!(matches!(
        moment.remove(there.copy()),
        MacroOutcome::Refused(_)
    ));
    // Another mouse of the model, which never had it: nothing is sent, and nothing is called removed.
    let mut other = Mouse::new(V3);
    assert_eq!(
        other.remove(there.copy()),
        MacroOutcome::Refused(NotStored::NotThere)
    );
    assert_eq!((moment.wrote(), other.wrote()), (vec![], vec![]));
    // It says yes, keeps it, and refuses for a moment to tell of it.
    let mut stubborn = mouse.clone();
    (stubborn.fault, stubborn.refuses_after_delete) = (Fault::KeepsAll, 2);
    assert_ne!(stubborn.remove(there.copy()), MacroOutcome::Removed);
}

#[test]
fn a_refusal_about_another_macro_is_not_an_answer() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    mouse.writes.clear();
    (mouse.refuses_size, mouse.names) = (6, Some(9));
    assert_eq!(
        mouse.remove(there.copy()),
        MacroOutcome::NotRead(ReadError::NoReply)
    );
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn a_macro_that_changes_while_it_is_read_is_not_deleted() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(20));
    mouse.writes.clear();
    let longer = [there.copy().bytes(), &[1, 9, 2, 9]].concat();
    (mouse.rival, mouse.asked_parts) = (Rival::AfterRead(longer.clone()), false);
    assert_eq!(
        mouse.remove(there.copy()),
        MacroOutcome::Refused(NotStored::NotOurs)
    );
    assert_eq!((mouse.wrote().len(), &mouse.macros[&2]), (0, &longer));
}

#[test]
fn no_part_of_a_macro_is_all_zeros() {
    // The last byte lets the button go, and stands alone in the second part.
    let steps = [vec![click(MouseButton::Left, 0); 10], vec![key(0, 4, 7)]].concat();
    for more in 0..70 {
        let mut steps = steps.clone();
        steps.extend(vec![key(0, 4, 0); more]);
        steps.push(click(MouseButton::Left, 0));
        for extra in [0, 7, 300] {
            let mut steps = steps.clone();
            steps[0].wait_ms = extra;
            let Ok(new) = Macro::new(steps, MacroPlay::Times(1)) else {
                continue;
            };
            let bytes = encode(&new).unwrap();
            let empty = |part: &[u8]| part.iter().all(|b| *b == 0);
            assert!(!bytes.chunks(proof::PART).any(empty), "{more} {extra}");
        }
    }
    let layout = super::mouse(model(V3)).unwrap().layout.unwrap();
    let split = [
        &[0x12, 0, 1][..],
        &[0x11, 1].repeat(28),
        &[8, 1, 0x11, 1],
        &[8, 0],
    ]
    .concat();
    assert_eq!(split.len(), 65);
    assert!(!is_whole(layout, 3, &split), "its last part is one zero");
}

#[test]
fn a_button_gets_a_macro_only_while_that_is_there() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(20));
    let gone = KeyOutcome::Refused(NotChanged::MacroGone);
    for theirs in [None, Some(vec![1, 9, 2, 9]), Some([1, 9, 2, 9].repeat(40))] {
        let mut other = mouse.clone();
        other.writes.clear();
        other.macros.remove(&2);
        other.macros.extend(theirs.map(|t| (2, t)));
        let before = other.buttons.clone();
        assert_eq!(other.give(4, ButtonTo::Macro(&there), &[]), gone);
        assert_eq!((other.wrote().len(), &other.buttons), (0, &before));
    }
    let given = mouse.give(4, ButtonTo::Macro(&there), &[]);
    assert!(matches!(given, KeyOutcome::Confirmed(_)));
}

// Answers of these name no layer, and nothing else tells them apart (docs/research/input/remapping.md).
#[test]
fn a_lancehead_gets_no_macros() {
    for product in [0x0059, 0x005A] {
        assert!(super::mouse(model(product)).unwrap().layout.is_some());
        assert!(Macros::read(model(product), &[]).is_none());
    }
}

#[test]
fn whether_a_button_can_have_it_is_asked_before_it_is_stored() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    let check = |mouse: &mut Mouse| {
        let backup = mouse.backup();
        let dialog =
            api::can_give(model(V3), 0, &backup, KeyPosition(4), &copy, (&[], &[])).unwrap();
        mouse.talk_keys(dialog)
    };
    assert!(matches!(check(&mut mouse), KeyOutcome::Read(_)));
    for profile in [0, 1] {
        mouse.buttons.insert((profile, 0, 4), [3, 3, 0, 5, 1, 0, 0]);
    }
    let backup = mouse.backup();
    assert_eq!(
        api::can_give(model(V3), 0, &backup, KeyPosition(4), &copy, (&[], &[])).err(),
        Some(NotChanged::NoWayBack)
    );
    assert_eq!(mouse.wrote(), NOTHING);
    // The page says why, too.
    let talk = crate::input::keys::read(model(V3), 0, (0, 0)).unwrap();
    let KeyOutcome::Read(reading) = mouse.talk_keys(talk) else {
        panic!("not read");
    };
    let offer = reading.offers.iter().find(|o| o.position == KeyPosition(4));
    assert_eq!(
        offer.unwrap().read_only.as_deref(),
        Some(crate::input::keys::PLAYS_MACRO)
    );
}

#[test]
fn a_reading_with_a_button_that_plays_ours_is_known() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    let ours = [there.copy().clone()];
    let read = |mouse: &mut Mouse| {
        let talk = crate::input::keys::read(model(V3), 0, (0, 0)).unwrap();
        let KeyOutcome::Read(reading) = mouse.talk_keys(talk) else {
            panic!("not read");
        };
        reading
    };
    assert_eq!(api::plays_ours(&read(&mut mouse), &ours), NONE);
    let given = mouse.give(4, ButtonTo::Macro(&there), &[]);
    assert!(matches!(given, KeyOutcome::Confirmed(_)));
    let now = read(&mut mouse);
    assert_eq!(api::plays_ours(&now, &ours).len(), 1);
    assert_eq!(api::plays_ours(&now, &[]), NONE);
}

#[test]
fn the_same_bytes_from_another_program_are_not_called_ours() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    mouse.macros.insert(2, copy.bytes().to_vec());
    let taken = MacroOutcome::Refused(NotStored::PlaceTaken);
    assert_eq!(mouse.store(&copy), taken);
    assert_eq!(mouse.wrote(), NOTHING);
}

// ---- What the second review of 2026-12-25 found.

#[test]
fn a_button_that_the_copy_has_is_never_taken_for_one_that_is_not_there() {
    let plays = [3, 3, 0, 2, 2, 0, 0];
    let mut mouse = Mouse::new(V3);
    mouse.profiles = 1;
    let copy = api::place(&mouse.read(&[]), &new_macro(3)).unwrap();
    let there = mouse.clone().stored(&new_macro(3));
    let refused = |outcome| matches!(outcome, MacroOutcome::Refused(NotStored::Mouse(_)));
    // It refuses to tell of a button of its own table, every time. The copy of the buttons has that button.
    mouse.refuses = vec![4];
    assert!(refused(mouse.store(&copy)));
    mouse.macros.insert(2, there.copy().bytes().to_vec());
    for profile in [0, 1] {
        mouse.buttons.insert((profile, 0, 4), plays);
    }
    assert!(refused(mouse.remove(there.copy())));
    // The copy does not have it either, but the mouse tells of it when it is asked again later.
    mouse.copied.retain(|(_, position)| *position != 4);
    mouse.refuses.clear();
    // Twice in each layer.
    mouse.refuses_first = Some((4, 4));
    assert!(matches!(
        mouse.remove(there.copy()),
        MacroOutcome::Refused(NotStored::Mouse(_) | NotStored::InUse(_))
    ));
    assert_eq!(mouse.wrote(), NOTHING);
    // One that neither has is not on this mouse.
    mouse.refuses_first = None;
    mouse.buttons.retain(|(_, _, position), _| *position != 4);
    assert_eq!(mouse.remove(there.copy()), MacroOutcome::Removed);
}

#[test]
fn a_refused_length_alone_does_not_say_that_a_macro_is_gone() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    let ours = std::slice::from_ref(there.copy());
    mouse.refuses_size = 2;
    assert_eq!(mouse.read(ours).ours[0].there, There::Unsure);
    assert_eq!(mouse.read(ours).ours[0].there, There::Whole);
    mouse.macros.remove(&2);
    assert_eq!(mouse.read(ours).ours[0].there, There::Nothing);
}

#[test]
fn a_mouse_that_is_busy_while_it_makes_the_macro_is_waited_for() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    mouse.busy_first = 9;
    assert!(matches!(mouse.store(&copy), MacroOutcome::Stored(_)));
    assert_eq!(mouse.wrote(), [CREATE, WRITE, WRITE, WRITE]);
    // One that never says "done": the macro may be there, and nothing more is sent.
    let mut mouse = Mouse::new(V3);
    mouse.busy_first = u32::MAX;
    let not_kept = MacroOutcome::NotKept(Progress::Begun(0));
    assert_eq!(mouse.store(&copy), not_kept);
    assert_eq!(mouse.wrote(), [CREATE]);
}

#[test]
fn the_same_bytes_are_not_stored_by_us_when_the_mouse_did_not_make_ours() {
    let mut mouse = Mouse::new(V3);
    let copy = api::place(&mouse.read(&[]), &new_macro(20)).unwrap();
    mouse.rival = Rival::AtCreate(copy.bytes().to_vec());
    let not_kept = MacroOutcome::NotKept(Progress::Begun(0));
    assert_eq!(mouse.store(&copy), not_kept);
    assert_eq!(mouse.wrote(), [CREATE]);
}

#[test]
fn a_list_that_lags_is_waited_for_and_no_room_is_said_only_when_there_is_none() {
    let mut mouse = Mouse::new(V3);
    mouse.lags = 3;
    let reading = mouse.read(&[]);
    assert_eq!((reading.free, reading.unread), (98, false));
    let copy = api::place(&reading, &new_macro(3)).unwrap();
    mouse.lags = 3;
    assert!(matches!(mouse.store(&copy), MacroOutcome::Stored(_)));
    let mut mouse = Mouse::new(V3_PRO);
    mouse.refuses = vec![0x34];
    let reading = mouse.read(&[]);
    let why = api::place(&reading, &new_macro(3)).unwrap_err();
    assert!(matches!(why, NotStored::Mouse(_)), "{why}");
    mouse.refuses.clear();
    mouse.memory = Some((2, 90 * 1024, 80 * 1024));
    let full = api::place(&mouse.read(&[]), &new_macro(3));
    assert_eq!(full, Err(NotStored::NoRoom));
}

#[test]
fn a_part_that_is_refused_is_not_called_of_another_program() {
    let mut mouse = Mouse::new(V3);
    let mut backup = mouse.backup();
    let there = mouse.stored(&new_macro(3));
    mouse.refuses_part = 2;
    let ours = std::slice::from_ref(there.copy());
    assert_eq!(mouse.read(ours).ours[0].there, There::Unsure);
    mouse.refuses_part = 2;
    let confirm = api::confirm(mouse.model(), 0, there.copy()).unwrap();
    let end = mouse.talk(confirm);
    assert!(
        matches!(end, MacroOutcome::Refused(NotStored::Mouse(_))),
        "{end:?}"
    );
    // And before the button is written.
    let to = ButtonTo::Macro(&there);
    let talk = api::set_button(
        model(V3),
        0,
        &mut backup,
        KeyPosition(4),
        to,
        (&[], &[]),
        at(0),
    );
    mouse.refuses_part = u32::MAX;
    let end = mouse.talk_keys(talk.unwrap());
    assert_eq!(end, KeyOutcome::Refused(NotChanged::MacroUnread));
}

// ---- What the third review of 2026-12-25 found.

#[test]
fn a_macro_whose_length_is_refused_later_is_not_said_to_be_there() {
    let mut mouse = Mouse::new(V3);
    let there = mouse.stored(&new_macro(3));
    (mouse.fault, mouse.refuses_length_later) = (Fault::KeepsAll, true);
    let not_sure = MacroOutcome::NotConfirmed(ReadError::NoReply, Progress::Whole);
    assert_eq!(mouse.remove(there.copy()), not_sure);
}

#[test]
fn a_button_that_plays_it_already_is_given_it_only_while_it_is_there() {
    let mut mouse = Mouse::new(V3);
    let mut backup = mouse.backup();
    let there = mouse.stored(&new_macro(20));
    let ours = std::slice::from_ref(&there);
    let place = KeyPosition(4);
    let give = |mouse: &mut Mouse, backup: &mut _, now| {
        let to = ButtonTo::Macro(&there);
        let talk = api::set_button(model(V3), 0, backup, place, to, (ours, &[]), at(now));
        mouse.talk_keys(talk.unwrap())
    };
    let end = give(&mut mouse, &mut backup, 9000);
    assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
    (mouse.asked_buttons, mouse.writes) = (false, Vec::new());
    // Nothing is to be written now, and "done" still says that the button plays this macro.
    let end = give(&mut mouse, &mut backup, 18000);
    assert!(matches!(end, KeyOutcome::Read(_)), "{end:?}");
    mouse.asked_buttons = false;
    mouse.rival = Rival::AfterButtons(vec![1, 9, 2, 9]);
    let end = give(&mut mouse, &mut backup, 27000);
    assert_eq!(end, KeyOutcome::Refused(NotChanged::MacroGone));
    assert_eq!(mouse.wrote(), NOTHING);
}

#[test]
fn a_button_loses_ours_only_while_that_is_there() {
    let mut mouse = Mouse::new(V3);
    let mut backup = mouse.backup();
    let first = mouse.stored(&new_macro(20));
    let second = {
        let reading = mouse.read(std::slice::from_ref(first.copy()));
        let copy = api::place(&reading, &new_macro(3)).unwrap();
        let MacroOutcome::Stored(there) = mouse.store(&copy) else {
            panic!("not stored");
        };
        there
    };
    let place = KeyPosition(4);
    let give = ButtonTo::Macro(&first);
    let talk = api::set_button(model(V3), 0, &mut backup, place, give, (&[], &[]), at(0));
    mouse.talk_keys(talk.unwrap());
    for to in [ButtonTo::Key(KeyChange::Off), ButtonTo::Macro(&second)] {
        let mut mouse = mouse.clone();
        // Another program makes its own of it once the buttons were read.
        mouse.rival = Rival::AfterButtons(vec![1, 9, 2, 9]);
        (mouse.asked_buttons, mouse.writes) = (false, Vec::new());
        let ours = std::slice::from_ref(&first);
        let mut backup = backup.clone();
        let talk = api::set_button(model(V3), 0, &mut backup, place, to, (ours, &[]), at(9000));
        let end = mouse.talk_keys(talk.unwrap());
        assert_eq!(end, KeyOutcome::Refused(NotChanged::MacroGone), "{to:?}");
        assert_eq!(mouse.wrote(), NOTHING);
    }
}
