//! What a Logitech keyboard keeps for its own keys, and its way to another computer ([`crate::input::extras`]).
//!
//! | Feature, function | What |
//! |---|---|
//! | `1C00`, 0 and 1 | what its keys can be given; how many of them |
//! | `1C00`, 2 | the number of one of them |
//! | `1C00`, 3 and 4 | what it does; sets it: number, computer, kind of action, usage, modifiers |
//! | `1C00`, 5 | gives one key back what the maker gave it |
//! | `1815`, 0 and 1 | how many computers it knows and with which it is; whether a place is taken |
//! | `1814`, 1 | goes to another one. No answer comes: the device is gone |
//!
//! From Logitech's own papers, with Solaar e7304c4c beside them. The owner took `1C00` and `1814` off the list of what is never sent on
//! 2026-12-26 ("Build all three"), only this far. Never sent: `1C00` function 6 (all keys back to the factory's), `1814` function 3 (the
//! marks of other programs), and what moves, names or deletes a computer in `1815`.

use dc_core::ReadError;
use dc_core::input_keys::{
    ComputerKey, KeyAction, KeyChange, KeyStroke, MediaKey, MouseFunction, OtherAction,
};

use super::line::{Line, Question, Walk, first, word};
use super::wire::{
    FIND_KEYS, FIND_SWITCH, HOST_INFO, HOSTS_INFO, KEY_GET, KEY_NUMBER, KEY_RESET, KEY_SET,
    KEYS_CAN, KEYS_COUNT, ROOT_FEATURE, THIS_HOST,
};
use crate::input::extras::{End, Extra, Item, Takes, Talk};
use crate::input::guard::{Proof, Purpose, Sent};
use crate::input::{Exchange, Kind, Model};

const KEYS: u16 = 0x1C00;
const CHANGE_HOST: u16 = 0x1814;

/// The most keys and computers that are asked about.
const MOST_KEYS: u8 = 64;
const MOST_HOSTS: u8 = 3;
/// The kinds of action that are given: a key of the keyboard page, and one of the consumer page.
const KEY: u8 = 1;
const MEDIA: u8 = 7;
/// The bits that say a keyboard can do them.
const CAN_KEY: u16 = 1;
const CAN_MEDIA: u16 = 1 << 6;
/// The bit of the status of a key that does something else than the maker gave it.
const REMAPPED: u8 = 1;
/// Keys that are left alone: left and right click (also with Fn), Fn and what turns it round, and the three that lead to another computer,
/// which are the way back.
const LEFT_ALONE: [u16; 11] = [
    0x0034, 0x0050, 0x0051, 0x00B7, 0x00B9, 0x00CD, 0x00D1, 0x00D2, 0x00D3, 0x0101, 0x0102,
];

/// The rounds in which a key is asked for: before a change, and after it.
const BEFORE: u8 = 0;
const AFTER: u8 = 1;

const NO_WAY_BACK: &str =
    "another program gave it something that Device Center could not put back later";
const CHANGED: &str =
    "it is not what it was when it was read, so nothing was changed. Read it again";
const NOT_THERE: &str = "this device does not have it any more";
const NOT_PAIRED: &str =
    "the device says that no other computer was connected there, so it was not sent away";
const IS_HERE: &str = "the device is with this computer there already";
const WOULD_NOT: &str = "the device did not take it";

const SWITCH: u16 = 0xF109;

/// What no answer confirms: the way to another computer.
pub(in crate::input) static LEAVES: &[Sent] = &[Sent {
    command: SWITCH,
    name: "go to another computer",
    purpose: Purpose::Unread,
    proofs: [
        Proof {
            url: "https://github.com/mevdschee/logirgb/blob/210216ec4097dd56aa88ed3858d6c562789af846/research/drive-download.zip#x1814_change_host_v0.pdf",
            real: false,
        },
        Proof {
            url: "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/settings_templates.py#L1295-L1323",
            real: false,
        },
    ],
}];

fn may_be_changed(key: u16) -> bool {
    key != 0 && !LEFT_ALONE.contains(&key)
}

/// The number in [`super::SENT`] of a report to `feature` with this function and these parameters.
pub(super) fn command(feature: u16, function: u8, params: &[u8]) -> Option<u16> {
    let known =
        |high, low, host| may_be_changed(u16::from_be_bytes([high, low])) && host == THIS_HOST;
    if let &[high, low, host, action, vh, vl, modifiers, ref rest @ ..] = params {
        let value = raw(action, modifiers, u16::from_be_bytes([vh, vl]));
        let whole = known(high, low, host) && is_action(value) && rest.iter().all(|b| *b == 0);
        return ((feature, function) == (KEYS, 4) && whole).then_some(KEY_SET);
    }
    let &[a, b, c] = params else { return None };
    match (feature, function) {
        (ROOT_FEATURE, 0) if c == 0 && u16::from_be_bytes([a, b]) == KEYS => Some(FIND_KEYS),
        (ROOT_FEATURE, 0) if c == 0 && u16::from_be_bytes([a, b]) == CHANGE_HOST => {
            Some(FIND_SWITCH)
        }
        (KEYS, 0) if (a, b, c) == (0, 0, 0) => Some(KEYS_CAN),
        (KEYS, 1) if (a, b, c) == (0, 0, 0) => Some(KEYS_COUNT),
        (KEYS, 2) if a < MOST_KEYS && (b, c) == (THIS_HOST, 0) => Some(KEY_NUMBER),
        (KEYS, 3) if known(a, b, c) => Some(KEY_GET),
        (KEYS, 5) if known(a, b, c) => Some(KEY_RESET),
        (HOSTS_INFO, 1) if a < MOST_HOSTS && (b, c) == (0, 0) => Some(HOST_INFO),
        _ => None,
    }
}

/// The number in [`LEAVES`] of such a report.
pub(super) fn leaving(feature: u16, function: u8, params: &[u8]) -> Option<u16> {
    let &[to, b, c] = params else { return None };
    let goes = (feature, function) == (CHANGE_HOST, 1) && to < MOST_HOSTS && (b, c) == (0, 0);
    goes.then_some(SWITCH)
}

/// What a key does as one number: the kind of action, the modifiers, the usage. 0 is what the maker gave it.
fn raw(action: u8, modifiers: u8, usage: u16) -> u32 {
    let [high, low] = usage.to_be_bytes();
    u32::from_be_bytes([action, modifiers, high, low])
}

/// Whether a key can be given this: a key with modifiers, a media key, or nothing at all.
pub(in crate::input) fn is_action(value: u32) -> bool {
    let is_other = matches!(action_of(value), KeyAction::Other(_) | KeyAction::Mouse(_));
    value != 0 && !is_other
}

/// What such a number does.
pub(in crate::input) fn action_of(value: u32) -> KeyAction {
    let [action, modifiers, high, low] = value.to_be_bytes();
    let other = KeyAction::Other(OtherAction::Unknown);
    match (action, high) {
        (KEY, 0) if (modifiers, low) == (0, 0) => KeyAction::Off,
        (KEY, 0) => KeyStroke::new(modifiers, low).map_or(other, KeyAction::Key),
        (MEDIA, _) if modifiers == 0 => {
            let media = MediaKey::from_usage(u16::from_be_bytes([high, low]));
            let computer = || {
                let key = ComputerKey::from_usage(u16::from_be_bytes([high, low]))?;
                Some(KeyAction::Function(MouseFunction::Computer(key)))
            };
            media
                .map(KeyAction::Media)
                .or_else(computer)
                .unwrap_or(other)
        }
        _ => other,
    }
}

/// The number for what a key is to do.
pub(in crate::input) fn code_of(change: KeyChange) -> Option<u32> {
    match change {
        KeyChange::Key(key) => Some(raw(KEY, key.modifiers(), key.usage().into())),
        KeyChange::Media(key) => Some(raw(MEDIA, 0, key.usage())),
        KeyChange::Off => Some(raw(KEY, 0, 0)),
        KeyChange::Function(MouseFunction::Computer(key)) => Some(raw(MEDIA, 0, key.usage()?)),
        KeyChange::Mouse(_) | KeyChange::Function(_) | KeyChange::Original => None,
    }
}

/// Whether what a keyboard can (`keys`, `media`) is enough for this.
pub(in crate::input) fn fits(value: u32, keys: bool, media: bool) -> bool {
    let [action, ..] = value.to_be_bytes();
    is_action(value) && ((action == KEY && keys) || (action == MEDIA && media))
}

/// What is printed on such a key, or what it is for; Solaar's `special_keys.py`, `CONTROL`.
fn name_of(key: u16) -> String {
    let name = match key {
        0x0001 | 0x00E9 => "Volume up",
        0x0002 | 0x00E8 => "Volume down",
        0x0003 | 0x00E7 => "Mute",
        0x0004 | 0x00E5 => "Play or pause",
        0x0005 | 0x00E6 => "Next track",
        0x0006 | 0x00E4 => "Previous track",
        0x000A => "Calculator",
        0x006E => "Show desktop",
        0x00BA => "Switch app",
        0x00BD => "Back",
        0x00BE => "Insert",
        0x00BF | 0x010A => "Screen capture",
        0x00C2 => "Lock",
        0x00C7 => "Screen darker",
        0x00C8 => "Screen brighter",
        0x00D4 => "Search",
        0x00D5 => "Home",
        0x00D6 | 0x00EA => "Menu",
        0x00DD => "Switch language",
        0x00E0 => "Task view",
        0x00E1 => "Action center",
        0x00E2 => "Key light darker",
        0x00E3 => "Key light brighter",
        _ => return format!("Key number {key}"),
    };
    name.to_owned()
}

/// What is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    Read,
    Set { key: u16, old: u32, new: u32 },
    Leave { to: u8 },
}

/// The conversation.
#[derive(Debug)]
pub(in crate::input) struct Extras {
    line: Line,
    job: Job,
}

/// Its computers: how many, and with which it is.
struct Hosts {
    all: u8,
    now: u8,
}

impl Extras {
    fn new(model: &'static Model, slot: u8, job: Job) -> Option<Self> {
        let line = Line::new(model, slot)?;
        Some(Self { line, job })
    }

    pub(in crate::input) fn read(model: &'static Model, slot: u8) -> Option<Self> {
        Self::new(model, slot, Job::Read)
    }

    pub(in crate::input) fn set(
        model: &'static Model,
        slot: u8,
        which: Extra,
        old: u32,
        new: u32,
    ) -> Option<Self> {
        let Extra::Key(key) = which else {
            return None;
        };
        let can = may_be_changed(key) && (new == 0 || is_action(new));
        can.then(|| Self::new(model, slot, Job::Set { key, old, new }))?
    }

    pub(in crate::input) fn leave(model: &'static Model, slot: u8, to: u8) -> Option<Self> {
        (to < MOST_HOSTS).then(|| Self::new(model, slot, Job::Leave { to }))?
    }

    fn has_keys(&self) -> Walk<bool> {
        // A mouse has them, too, and its left click among them.
        Ok(self.line.name_of(Kind::Keyboard)?.is_some() && self.line.has(KEYS)?)
    }

    /// What `key` does, and whether another program gave it something that cannot be given here.
    fn key(&self, round: u8, key: u16) -> Walk<Result<u32, ReadError>> {
        let [high, low] = key.to_be_bytes();
        let ask = vec![high, low, THIS_HOST];
        let reply = self.line.call_in(round, KEYS, 3, ask)?;
        Ok(reply.and_then(|p| match *p.as_slice() {
            [h, l, _, _, _, _, _, status, ..]
                if (h, l) == (high, low) && status & REMAPPED == 0 =>
            {
                Ok(0)
            }
            [h, l, _, action, vh, vl, modifiers, ..] if (h, l) == (high, low) => {
                Ok(raw(action, modifiers, u16::from_be_bytes([vh, vl])))
            }
            _ => Err(ReadError::NotReported),
        }))
    }

    fn takes(&self) -> Walk<Takes> {
        let can = self.line.call(KEYS, 0, vec![0; 3])?;
        let can = can.map_or(0, |p| word(&p, 0));
        Ok(Takes::Stored {
            keys: can & CAN_KEY != 0,
            media: can & CAN_MEDIA != 0,
        })
    }

    fn keys(&self, out: &mut Vec<Item>) -> Walk<()> {
        if !self.has_keys()? {
            return Ok(());
        }
        let takes = self.takes()?;
        let count = self.line.call(KEYS, 1, vec![0; 3])?;
        for at in 0..count.map_or(0, |p| first(&p)).min(MOST_KEYS) {
            let number = self.line.call(KEYS, 2, vec![at, THIS_HOST, 0])?;
            let Some(key) = number.ok().map(|p| word(&p, 0)) else {
                continue;
            };
            if may_be_changed(key) {
                let value = self.key(BEFORE, key)?;
                out.push(item(key, takes.clone(), value));
            }
        }
        Ok(())
    }

    fn hosts(&self) -> Walk<Option<Hosts>> {
        if !self.line.has(HOSTS_INFO)? || !self.line.has(CHANGE_HOST)? {
            return Ok(None);
        }
        let info = self.line.call(HOSTS_INFO, 0, vec![0; 3])?;
        let info = info.ok().and_then(|p| match *p.as_slice() {
            [_, _, all, now, ..] => Some(Hosts { all, now }),
            _ => None,
        });
        Ok(info.filter(|h| h.now < h.all && h.all <= MOST_HOSTS))
    }

    /// Whether a computer was connected at place `at`; not known where the device does not say it.
    fn is_taken(&self, at: u8) -> Walk<Result<bool, ReadError>> {
        let reply = self.line.call(HOSTS_INFO, 1, vec![at, 0, 0])?;
        Ok(reply.and_then(|p| match *p.as_slice() {
            [place, status @ (0 | 1), ..] if place == at => Ok(status == 1),
            _ => Err(ReadError::NotReported),
        }))
    }

    fn places(&self, out: &mut Vec<Item>) -> Walk<()> {
        let Some(hosts) = self.hosts()?.filter(|h| h.all > 1) else {
            return Ok(());
        };
        for at in 0..hosts.all {
            let value = if at == hosts.now {
                Ok(PLACE_HERE)
            } else {
                self.is_taken(at)?.map(u32::from)
            };
            out.push(Item {
                which: Extra::Place(at),
                label: String::new(),
                takes: Takes::Place,
                value,
                read_only: None,
            });
        }
        Ok(())
    }

    fn walk(&self) -> Walk<End> {
        if !self.line.modern()? {
            return Ok(match (self.line.gone(), self.job) {
                (Some(why), _) => End::NotRead(why.clone()),
                (None, Job::Read) => End::Read(Vec::new()),
                (None, Job::Set { .. } | Job::Leave { .. }) => End::Refused(NOT_THERE),
            });
        }
        match self.job {
            Job::Read => {
                let mut items = Vec::new();
                self.keys(&mut items)?;
                self.places(&mut items)?;
                Ok(match self.line.gone() {
                    Some(why) => End::NotRead(why.clone()),
                    None => End::Read(items),
                })
            }
            Job::Set { key, old, new } => self.change(key, old, new),
            Job::Leave { to } => self.go(to),
        }
    }

    fn change(&self, key: u16, old: u32, new: u32) -> Walk<End> {
        if !self.has_keys()? {
            return Ok(self.not_sent(NOT_THERE));
        }
        let takes = self.takes()?;
        let Takes::Stored { keys, media } = takes else {
            return Ok(End::Refused(NOT_THERE));
        };
        let now = match self.key(BEFORE, key)? {
            Ok(now) => now,
            Err(error) => return Ok(End::NotRead(error)),
        };
        if now == new {
            return Ok(End::Confirmed(item(key, takes, Ok(now))));
        } else if now != old {
            return Ok(End::Refused(CHANGED));
        } else if !can_go_back(now) {
            return Ok(End::Refused(NO_WAY_BACK));
        } else if new != 0 && !fits(new, keys, media) {
            return Ok(End::Refused(WOULD_NOT));
        }
        let [high, low] = key.to_be_bytes();
        // Whatever it says to a change, only what it says when it is asked again counts.
        let _ = if new == 0 {
            self.line.call(KEYS, 5, vec![high, low, THIS_HOST])?
        } else {
            let [action, modifiers, vh, vl] = new.to_be_bytes();
            let params = vec![high, low, THIS_HOST, action, vh, vl, modifiers];
            self.line.call(KEYS, 4, params)?
        };
        Ok(match self.key(AFTER, key)? {
            Ok(now) if now == new => End::Confirmed(item(key, takes, Ok(now))),
            Ok(now) => End::Differs(item(key, takes, Ok(now))),
            Err(error) => End::NotConfirmed(error),
        })
    }

    /// To the computer at place `to`, when the device says itself that one is there.
    fn go(&self, to: u8) -> Walk<End> {
        let Some(hosts) = self.hosts()?.filter(|h| to < h.all) else {
            return Ok(self.not_sent(NOT_THERE));
        };
        if hosts.now == to {
            return Ok(End::Refused(IS_HERE));
        }
        match self.is_taken(to)? {
            Ok(true) => {}
            Ok(false) => return Ok(End::Refused(NOT_PAIRED)),
            Err(error) => return Ok(End::NotRead(error)),
        }
        Ok(match self.line.call(CHANGE_HOST, 1, vec![to, 0, 0])? {
            // It is gone, or on its way.
            Ok(_) | Err(ReadError::NoReply | ReadError::NotConnected) => End::Left,
            Err(_) => End::Refused(WOULD_NOT),
        })
    }

    fn not_sent(&self, why: &'static str) -> End {
        let gone = self.line.gone().cloned();
        gone.map_or(End::Refused(why), End::NotRead)
    }
}

/// The value of a place where the device is now; 1 is taken by another one, 0 is free.
const PLACE_HERE: u32 = 2;

fn can_go_back(value: u32) -> bool {
    value == 0 || is_action(value)
}

fn item(key: u16, takes: Takes, value: Result<u32, ReadError>) -> Item {
    let stuck = value.as_ref().is_ok_and(|v| !can_go_back(*v));
    Item {
        which: Extra::Key(key),
        label: name_of(key),
        takes,
        value,
        read_only: stuck.then_some(NO_WAY_BACK),
    }
}

impl Talk for Extras {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(waiting) = self.line.waiting() {
            return Some(waiting);
        }
        let question: Question = self.walk().err()?;
        match self.job {
            Job::Read | Job::Set { .. } => self.line.send_extra(question),
            Job::Leave { .. } => self.line.send_leaving(question),
        }
    }

    fn answer(&mut self, report: &[u8]) {
        self.line.answer(report);
    }

    fn end(&self) -> End {
        let error = ReadError::NotReadYet;
        self.walk().unwrap_or_else(|_| {
            if self.line.changed() {
                End::NotConfirmed(error)
            } else {
                End::NotRead(error)
            }
        })
    }
}

#[cfg(test)]
mod tests;
