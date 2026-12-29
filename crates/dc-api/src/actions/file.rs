//! The file actions travel in, and the same text as this computer keeps them.
//!
//! JSON that a person can read, with a version. The one for others has no keys and no switches. What comes in is untrusted
//! (rule D5): its size is bounded before it is read, everything is checked, and it is taken whole or not at all. An error
//! never quotes the file: it can hold a password.

use std::collections::BTreeMap;

use dc_desktop::shortcuts::ActionKey;
use serde::{Deserialize, Serialize};

use super::library::{Action, Does, Library, Limit, Open};
use crate::input_devices::{KeyAction, KeyChange, key_action_word, key_change};
use dc_core::pointer::{ClickButton, PointerWork, WheelWay};
use dc_core::sequence::{Private, Sequence, Step};

/// What the file says it is.
const FORMAT: &str = "device-center-actions";
/// What the text this computer keeps says it is, so that one is never taken for the other.
const LOCAL: &str = "device-center-actions-of-this-computer";
/// The newest version this program reads. It is written only where an action uses the mouse, which older ones do not know.
pub const VERSION: u32 = 2;
/// The version of a file without such an action.
const WITHOUT_MOUSE: u32 = 1;
/// The largest file that is read.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

/// Whose text it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The one this computer keeps, with keys and switches.
    Local,
    /// The one for another computer or person.
    ForOthers,
}

/// Why a file is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// It is larger than [`MAX_BYTES`].
    #[error("The file is too large to be one of Device Center's.")]
    TooLarge,
    /// It is something else.
    #[error("This is not a file of Device Center's actions, or it is damaged.")]
    NotOurs,
    /// It is the text a computer keeps for itself.
    #[error("This is the file a computer keeps for itself. Use Export there and take that file.")]
    Local,
    /// A newer version wrote it.
    #[error("A newer version of Device Center wrote this file. Update this one first.")]
    Newer,
    /// One of its actions cannot be kept.
    #[error("Its action {number} cannot be taken. {why}")]
    Action {
        /// Which, from 1.
        number: usize,
        /// Why.
        why: Limit,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    format: String,
    version: u32,
    actions: Vec<RawAction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deleted: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    replaced: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Head {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAction {
    name: String,
    does: RawDoes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unread: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
enum RawDoes {
    Installed {
        id: String,
        name: String,
    },
    Program {
        program: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<String>,
    },
    File(String),
    Web(String),
    Text(String),
    Keys {
        keys: Vec<RawStep>,
        times: u8,
    },
    Scene(String),
    Click {
        button: RawButton,
        times: u8,
    },
    Wheel {
        way: RawWay,
        times: u8,
    },
    Move {
        right: i16,
        down: i16,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum RawButton {
    Left,
    Middle,
    Right,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum RawWay {
    Up,
    Down,
    Left,
    Right,
}

fn raw_mouse(work: PointerWork) -> RawDoes {
    match work {
        PointerWork::Click(button, times) => RawDoes::Click {
            button: match button {
                ClickButton::Left => RawButton::Left,
                ClickButton::Middle => RawButton::Middle,
                ClickButton::Right => RawButton::Right,
            },
            times,
        },
        PointerWork::Wheel(way, times) => RawDoes::Wheel {
            way: match way {
                WheelWay::Up => RawWay::Up,
                WheelWay::Down => RawWay::Down,
                WheelWay::Left => RawWay::Left,
                WheelWay::Right => RawWay::Right,
            },
            times,
        },
        PointerWork::Move { right, down } => RawDoes::Move { right, down },
    }
}

fn button_of(raw: &RawButton) -> ClickButton {
    match raw {
        RawButton::Left => ClickButton::Left,
        RawButton::Middle => ClickButton::Middle,
        RawButton::Right => ClickButton::Right,
    }
}

fn way_of(raw: &RawWay) -> WheelWay {
    match raw {
        RawWay::Up => WheelWay::Up,
        RawWay::Down => WheelWay::Down,
        RawWay::Left => WheelWay::Left,
        RawWay::Right => WheelWay::Right,
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStep {
    key: String,
    wait_ms: u32,
}

fn raw_does(does: &Does) -> RawDoes {
    let text = |t: &Private| t.reveal().to_owned();
    match does {
        Does::Open(Open::Installed { id, name }) => RawDoes::Installed {
            id: text(id),
            name: text(name),
        },
        Does::Open(Open::Program { program, args }) => RawDoes::Program {
            program: text(program),
            args: args.iter().map(text).collect(),
        },
        Does::Open(Open::File(path)) => RawDoes::File(text(path)),
        Does::Open(Open::Web(address)) => RawDoes::Web(text(address)),
        Does::Text(t) => RawDoes::Text(text(t)),
        Does::Keys(keys) => RawDoes::Keys {
            keys: keys.steps.iter().copied().map(raw_step).collect(),
            times: keys.times,
        },
        Does::Scene(name) => RawDoes::Scene(name.clone()),
        Does::Mouse(work) => raw_mouse(*work),
    }
}

fn raw_step(step: Step) -> RawStep {
    RawStep {
        key: key_action_word(KeyAction::Key(step.key)),
        wait_ms: step.wait_ms,
    }
}

fn step_of(raw: &RawStep) -> Option<Step> {
    match key_change(&raw.key)? {
        KeyChange::Key(key) => Some(Step {
            key,
            wait_ms: raw.wait_ms,
        }),
        KeyChange::Mouse(_)
        | KeyChange::Media(_)
        | KeyChange::Function(_)
        | KeyChange::Off
        | KeyChange::Original => None,
    }
}

fn does_of(raw: RawDoes) -> Option<Does> {
    Some(match raw {
        RawDoes::Installed { id, name } => Does::Open(Open::Installed {
            id: Private::new(id),
            name: Private::new(name),
        }),
        RawDoes::Program { program, args } => Does::Open(Open::Program {
            program: Private::new(program),
            args: args.into_iter().map(Private::new).collect(),
        }),
        RawDoes::File(path) => Does::Open(Open::File(Private::new(path))),
        RawDoes::Web(address) => Does::Open(Open::Web(Private::new(address))),
        RawDoes::Text(text) => Does::Text(Private::new(text)),
        RawDoes::Keys { keys, times } => Does::Keys(Sequence {
            steps: keys.iter().map(step_of).collect::<Option<_>>()?,
            times,
        }),
        RawDoes::Scene(name) => Does::Scene(name),
        RawDoes::Click { button, times } => {
            Does::Mouse(PointerWork::Click(button_of(&button), times))
        }
        RawDoes::Wheel { way, times } => Does::Mouse(PointerWork::Wheel(way_of(&way), times)),
        RawDoes::Move { right, down } => Does::Mouse(PointerWork::Move { right, down }),
    })
}

fn action_of(raw: RawAction, kind: Kind) -> Option<Action> {
    let does = does_of(raw.does)?;
    let (on, key) = match kind {
        Kind::Local => {
            let key = raw.key.map(|k| ActionKey::from_text(&k).ok_or(()));
            (raw.on?, key.transpose().ok()?)
        }
        // A file for others has neither; one that says them is not ours.
        Kind::ForOthers if raw.on.is_some() || raw.key.is_some() || raw.unread => return None,
        Kind::ForOthers => (false, None),
    };
    Some(Action {
        name: raw.name,
        does,
        on,
        key,
        unread: raw.unread && !on,
    })
}

/// Reads and checks `bytes`.
///
/// # Errors
/// [`FileError`]; nothing of it is taken then.
pub fn parse(bytes: &[u8], kind: Kind) -> Result<Library, FileError> {
    if bytes.len() > MAX_BYTES {
        return Err(FileError::TooLarge);
    }
    let head: Head = serde_json::from_slice(bytes).map_err(|_| FileError::NotOurs)?;
    match (head.format.as_str(), kind) {
        (FORMAT, Kind::ForOthers) | (LOCAL, Kind::Local) => {}
        (LOCAL, Kind::ForOthers) => return Err(FileError::Local),
        (_, Kind::Local | Kind::ForOthers) => return Err(FileError::NotOurs),
    }
    if head.version > VERSION {
        return Err(FileError::Newer);
    }
    let raw: RawFile = serde_json::from_slice(bytes).map_err(|_| FileError::NotOurs)?;
    if kind == Kind::ForOthers && !(raw.deleted.is_empty() && raw.replaced.is_empty()) {
        return Err(FileError::NotOurs);
    }
    let deleted = raw.deleted.iter().map(|k| ActionKey::from_text(k));
    let replaced = raw.replaced.into_iter();
    let replaced = replaced.map(|(k, name)| Some((ActionKey::from_text(&k)?, name)));
    let actions = raw.actions.into_iter().map(|a| action_of(a, kind));
    let library = Library {
        actions: actions.collect::<Option<_>>().ok_or(FileError::NotOurs)?,
        deleted: deleted.collect::<Option<_>>().ok_or(FileError::NotOurs)?,
        replaced: replaced.collect::<Option<_>>().ok_or(FileError::NotOurs)?,
    };
    library
        .check()
        .map_err(|(number, why)| FileError::Action { number, why })?;
    Ok(library)
}

impl Library {
    /// The text of the file.
    #[must_use]
    pub fn to_text(&self, kind: Kind) -> String {
        let local = kind == Kind::Local;
        let actions = self.actions.iter().map(|action| RawAction {
            name: action.name.clone(),
            does: raw_does(&action.does),
            on: local.then_some(action.on),
            key: action.key.filter(|_| local).map(ActionKey::to_text),
            unread: local && action.unread,
        });
        let file = RawFile {
            format: if local { LOCAL } else { FORMAT }.to_owned(),
            version: if self
                .actions
                .iter()
                .any(|a| matches!(a.does, Does::Mouse(_)))
            {
                VERSION
            } else {
                WITHOUT_MOUSE
            },
            actions: actions.collect(),
            deleted: self
                .deleted
                .iter()
                .filter(|_| local)
                .map(|k| k.to_text())
                .collect(),
            replaced: self
                .replaced
                .iter()
                .filter(|_| local)
                .map(|(k, name)| (k.to_text(), name.clone()))
                .collect(),
        };
        // Strings and numbers only, so this cannot fail.
        let mut text = serde_json::to_string_pretty(&file).unwrap_or_default();
        text.push('\n');
        text
    }
}
