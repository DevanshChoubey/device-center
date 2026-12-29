//! The actions of a person, and the rules each one keeps.

use std::collections::{BTreeMap, BTreeSet};

use dc_core::pointer::PointerWork;
use dc_core::sequence::{Private, Sequence};
use dc_desktop::shortcuts::ActionKey;
use dc_desktop::typing::Use;

/// The most actions.
pub const MAX_ACTIONS: usize = 50;
/// The most letters of a name.
pub const MAX_NAME: usize = 40;
/// The most letters of a text.
pub const MAX_LETTERS: usize = 2_000;
/// The most keys of a sequence.
pub const MAX_KEYS: usize = 100;
/// The longest wait after a key.
pub const MAX_WAIT_MS: u32 = 5_000;
/// How often a sequence can be played at most.
pub const MAX_TIMES: u8 = 20;
/// How long an action can last.
pub const TOTAL_MS: u32 = 30_000;
/// The most that is kept, with room for the keys that buttons are given later.
const MOST_BYTES: usize = super::MAX_BYTES - 16 * 1024;
/// The most things a program is started with, and the most letters of each, and of a program, a path and an address.
const MAX_ARGS: usize = 32;
const MAX_ARG: usize = 1_000;

/// What to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// One of the installed programs. It is started as its own entry on the computer says.
    Installed {
        /// Which entry.
        id: Private,
        /// Its name, as the list showed it.
        name: Private,
    },
    /// A program, with what it is started with. They stay apart: no shell ever reads them.
    Program {
        /// Its name or full path.
        program: Private,
        /// Each is handed over as it is.
        args: Vec<Private>,
    },
    /// A file, by its full path, in the program the system uses for it.
    File(Private),
    /// A web or mail address.
    Web(Private),
}

/// What an action does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Does {
    /// It opens something.
    Open(Open),
    /// It types a text. A new line presses Enter.
    Text(Private),
    /// It presses keys.
    Keys(Sequence),
    /// It puts the scene of this name on.
    Scene(String),
    /// It clicks, turns the wheel or moves the pointer, on this computer only.
    Mouse(PointerWork),
}

impl Does {
    /// Whether it types or presses keys.
    #[must_use]
    pub fn types(&self) -> bool {
        match self {
            Self::Text(_) | Self::Keys(_) => true,
            Self::Open(_) | Self::Scene(_) | Self::Mouse(_) => false,
        }
    }

    /// What it uses for which most systems ask the person first; `None` when it is nothing of that.
    #[must_use]
    pub fn uses(&self) -> Option<Use> {
        match self {
            Self::Text(_) | Self::Keys(_) => Some(Use::Keys),
            Self::Mouse(_) => Some(Use::Pointer),
            Self::Open(_) | Self::Scene(_) => None,
        }
    }
}

/// An action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// Its name; no two have the same.
    pub name: String,
    /// What it does.
    pub does: Does,
    /// Whether its key does it. One from a file is off until the person turns it on.
    pub on: bool,
    /// The key that stands for it, once a button has been given it. No two have the same. Never in an export.
    pub key: Option<ActionKey>,
    /// It came from a file and was never turned on. That is done where all of it is shown.
    pub unread: bool,
}

impl Action {
    /// Turns it on or off.
    pub fn switch(&mut self, on: bool) {
        self.on = on;
        self.unread &= !on;
    }
}

/// Why an action cannot be kept. It never says what is written in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Limit {
    /// The name.
    #[error("The name is empty, longer than 40 letters, or has letters that cannot be shown.")]
    Name,
    /// Another action has the name.
    #[error("There is an action of this name already.")]
    Taken,
    /// More than [`MAX_ACTIONS`].
    #[error("There are 50 actions already. Delete one first.")]
    TooMany,
    /// All together are more than is read again.
    #[error(
        "All your actions together are too much to keep. Make this one shorter, or delete another one."
    )]
    TooMuch,
    /// Nothing is written.
    #[error("Say first what it does.")]
    Empty,
    /// More than [`MAX_LETTERS`].
    #[error("The text is longer than 2,000 letters.")]
    TooLong,
    /// Something in it cannot be typed or shown.
    #[error("It has letters that cannot be shown.")]
    Unseen,
    /// A program or what it is started with.
    #[error("The program, or what it is started with, is too long.")]
    Program,
    /// A file.
    #[error("Write the full path of the file.")]
    Path,
    /// An address.
    #[error("The address must start with https:, http: or mailto: and have no spaces.")]
    Address,
    /// More than [`MAX_KEYS`].
    #[error("There are more than 100 keys.")]
    Keys,
    /// A wait is longer than [`MAX_WAIT_MS`].
    #[error("A wait is longer than 5 seconds.")]
    Wait,
    /// Not 1 to [`MAX_TIMES`].
    #[error("It can be played 1 to 20 times.")]
    Times,
    /// The pointer goes further than [`super::FARTHEST`].
    #[error("The pointer can go 2,000 at most, each way.")]
    Far,
    /// It lasts longer than [`TOTAL_MS`].
    #[error("It lasts longer than 30 seconds.")]
    Lasts,
}

/// Whether `text` has nothing that a page cannot show, and no blank but the usual one.
fn shown(text: &str) -> bool {
    super::seen::all_seen(text) && !text.chars().any(super::seen::is_special_space)
}

/// Whether `name` can be the name of an action.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && name.chars().count() <= MAX_NAME && shown(name)
}

fn short(text: &Private) -> bool {
    text.letters() <= MAX_ARG
}

/// Whether `path` is a whole one, on any system: a file with actions can come from another.
fn is_whole_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = matches!(bytes, [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic());
    path.starts_with('/') || path.starts_with("\\\\") || drive
}

fn is_address(address: &str) -> bool {
    let lower = address.to_ascii_lowercase();
    let rest = ["https://", "http://", "mailto:"]
        .into_iter()
        .find_map(|scheme| lower.strip_prefix(scheme));
    rest.is_some_and(|r| !r.is_empty()) && !address.contains(char::is_whitespace)
}

fn check_open(open: &Open) -> Result<(), Limit> {
    match open {
        Open::Installed { id, name } => {
            if id.reveal().is_empty() || name.reveal().trim().is_empty() {
                Err(Limit::Empty)
            } else if !short(id) || !short(name) {
                Err(Limit::Program)
            } else if !shown(id.reveal()) || !shown(name.reveal()) {
                Err(Limit::Unseen)
            } else {
                Ok(())
            }
        }
        Open::Program { program, args } => {
            let all = || std::iter::once(program).chain(args);
            if program.reveal().trim().is_empty() {
                Err(Limit::Empty)
            } else if args.len() > MAX_ARGS || !all().all(short) {
                Err(Limit::Program)
            } else if !all().all(|t| shown(t.reveal())) {
                Err(Limit::Unseen)
            } else {
                Ok(())
            }
        }
        Open::File(path) if path.reveal().is_empty() => Err(Limit::Empty),
        Open::File(path) if !is_whole_path(path.reveal()) || !short(path) => Err(Limit::Path),
        Open::Web(address) if address.reveal().is_empty() => Err(Limit::Empty),
        Open::Web(address) if !is_address(address.reveal()) || !short(address) => {
            Err(Limit::Address)
        }
        Open::File(text) | Open::Web(text) if !shown(text.reveal()) => Err(Limit::Unseen),
        Open::File(_) | Open::Web(_) => Ok(()),
    }
}

fn check_keys(keys: &Sequence) -> Result<(), Limit> {
    if keys.steps.is_empty() {
        Err(Limit::Empty)
    } else if keys.steps.len() > MAX_KEYS {
        Err(Limit::Keys)
    } else if keys.steps.iter().any(|s| s.wait_ms > MAX_WAIT_MS) {
        Err(Limit::Wait)
    } else if !(1..=MAX_TIMES).contains(&keys.times) {
        Err(Limit::Times)
    } else if keys.lasts_ms() > TOTAL_MS {
        Err(Limit::Lasts)
    } else {
        Ok(())
    }
}

impl Does {
    /// Checks the limits.
    ///
    /// # Errors
    /// The first [`Limit`] it breaks.
    pub fn check(&self) -> Result<(), Limit> {
        match self {
            Self::Open(open) => check_open(open),
            Self::Text(text) if text.reveal().is_empty() => Err(Limit::Empty),
            Self::Text(text) if text.letters() > MAX_LETTERS => Err(Limit::TooLong),
            Self::Text(text) => {
                // Enter and Tab are keys of their own.
                let plain = text.reveal().replace(['\n', '\t'], " ");
                // A special blank is typed as it is, and marked where the text is read.
                let seen = super::seen::can_be_typed(&plain);
                seen.then_some(()).ok_or(Limit::Unseen)
            }
            Self::Keys(keys) => check_keys(keys),
            Self::Scene(name) => valid_name(name).then_some(()).ok_or(Limit::Empty),
            Self::Mouse(PointerWork::Move { right: 0, down: 0 }) => Err(Limit::Empty),
            Self::Mouse(work) if work.is_allowed() => Ok(()),
            Self::Mouse(PointerWork::Move { .. }) => Err(Limit::Far),
            Self::Mouse(PointerWork::Click(..) | PointerWork::Wheel(..)) => Err(Limit::Times),
        }
    }
}

/// All actions of a person, in their order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    /// The actions. [`Self::check`] holds for them.
    pub actions: Vec<Action>,
    /// The keys of actions that were deleted. A button can still send one, and its page can then say what it was. Never in an
    /// export.
    pub deleted: BTreeSet<ActionKey>,
    /// The keys that another program took, each with the action that has another one now. A button can still send one. Never in an
    /// export.
    pub replaced: BTreeMap<ActionKey, String>,
}

impl Library {
    /// The action of this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.name == name)
    }

    /// The same, to change it.
    #[must_use]
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Action> {
        self.actions.iter_mut().find(|a| a.name == name)
    }

    /// The action that has `key`.
    #[must_use]
    pub fn with_key(&self, key: ActionKey) -> Option<&Action> {
        self.actions.iter().find(|a| a.key == Some(key))
    }

    /// The action of this name has `key` from now on. Whether there is such an action.
    pub fn give_key(&mut self, name: &str, key: ActionKey) -> bool {
        let Some(action) = self.get_mut(name) else {
            return false;
        };
        let before = action.key.replace(key).filter(|b| *b != key);
        self.deleted.remove(&key);
        self.replaced.remove(&key);
        self.replaced.extend(before.map(|b| (b, name.to_owned())));
        true
    }

    /// The keys that actions have.
    pub fn keys(&self) -> impl Iterator<Item = ActionKey> {
        self.actions.iter().filter_map(|a| a.key)
    }

    /// Checks every action, and that no name and no key is there twice.
    ///
    /// # Errors
    /// The first [`Limit`] that is broken, and the place of the action, from 1.
    pub fn check(&self) -> Result<(), (usize, Limit)> {
        for (at, action) in self.actions.iter().enumerate() {
            let number = at.saturating_add(1);
            let before = || self.actions.iter().take(at);
            if number > MAX_ACTIONS {
                return Err((number, Limit::TooMany));
            }
            if !valid_name(&action.name) {
                return Err((number, Limit::Name));
            }
            let same =
                |a: &Action| a.name == action.name || (a.key.is_some() && a.key == action.key);
            if before().any(same) {
                return Err((number, Limit::Taken));
            }
            action.does.check().map_err(|limit| (number, limit))?;
        }
        Ok(())
    }

    /// Keeps an action: a new one that is on, or in the place of `old`, which keeps its key and its switch.
    ///
    /// # Errors
    /// Why not; nothing is changed then.
    pub fn keep(&mut self, old: Option<&str>, name: &str, does: Does) -> Result<(), Limit> {
        self.change(|l| l.put(old, name, does))
    }

    /// Makes a change, unless all of it is then more than is read again.
    fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Self) -> Result<T, Limit>,
    ) -> Result<T, Limit> {
        let mut new = self.clone();
        let out = change(&mut new)?;
        if new.to_text(super::Kind::Local).len() > MOST_BYTES {
            return Err(Limit::TooMuch);
        }
        *self = new;
        Ok(out)
    }

    fn put(&mut self, old: Option<&str>, name: &str, does: Does) -> Result<(), Limit> {
        if !valid_name(name) {
            return Err(Limit::Name);
        }
        does.check()?;
        if old != Some(name) && self.get(name).is_some() {
            return Err(Limit::Taken);
        }
        if let Some(action) = old.and_then(|old| self.get_mut(old)) {
            name.clone_into(&mut action.name);
            action.does = does;
            for named in self
                .replaced
                .values_mut()
                .filter(|n| Some(n.as_str()) == old)
            {
                name.clone_into(named);
            }
            return Ok(());
        }
        if self.actions.len() >= MAX_ACTIONS {
            return Err(Limit::TooMany);
        }
        self.actions.push(Action {
            name: name.to_owned(),
            does,
            on: true,
            key: None,
            unread: false,
        });
        Ok(())
    }

    /// Forgets an action. Whether there was one.
    pub fn remove(&mut self, name: &str) -> bool {
        let Some(at) = self.actions.iter().position(|a| a.name == name) else {
            return false;
        };
        self.deleted.extend(self.actions.remove(at).key);
        let deleted = &mut self.deleted;
        self.replaced.retain(|key, of| {
            let stays = of != name;
            if !stays {
                deleted.insert(*key);
            }
            stays
        });
        true
    }

    /// The name `wanted` gets here: itself, or with the first number that is free.
    #[must_use]
    pub fn free_name(&self, wanted: &str) -> String {
        if self.get(wanted).is_none() {
            return wanted.to_owned();
        }
        let numbered = (2_usize..).map(|n| {
            let end = format!(" {n}");
            let room = MAX_NAME.saturating_sub(end.len());
            let start: String = wanted.chars().take(room).collect();
            format!("{}{end}", start.trim_end())
        });
        // One of the first is free: there are at most `MAX_ACTIONS`.
        let mut free = numbered.take(MAX_ACTIONS.saturating_add(1));
        free.find(|n| self.get(n).is_none())
            .unwrap_or_else(|| wanted.to_owned())
    }

    /// Takes the actions of a file that `wanted` says, by their place in it. Each is off and has no key. None of the
    /// person's own is replaced. How many were taken.
    ///
    /// # Errors
    /// [`Limit::TooMany`] or [`Limit::TooMuch`]; nothing is taken then.
    pub fn take_in(
        &mut self,
        incoming: &Self,
        wanted: &dyn Fn(usize) -> bool,
    ) -> Result<usize, Limit> {
        self.change(|l| l.put_beside(incoming, wanted))
    }

    fn put_beside(
        &mut self,
        incoming: &Self,
        wanted: &dyn Fn(usize) -> bool,
    ) -> Result<usize, Limit> {
        let all = incoming.actions.iter().enumerate();
        let taken: Vec<&Action> = all.filter(|(at, _)| wanted(*at)).map(|(_, a)| a).collect();
        if self.actions.len().saturating_add(taken.len()) > MAX_ACTIONS {
            return Err(Limit::TooMany);
        }
        for action in &taken {
            let name = self.free_name(&action.name);
            self.actions.push(Action {
                name,
                does: action.does.clone(),
                on: false,
                key: None,
                unread: true,
            });
        }
        Ok(taken.len())
    }
}
