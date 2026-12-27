//! The one file scenes, keys and equalizers travel in, and the same text as this computer keeps them.
//!
//! It is JSON that a person can read, with a version. The one for others names models and never a device: no
//! address, id, serial number, name of a device, a person or a computer (rule D7). What comes in is untrusted (rule
//! D5): its size is bounded before it is read, everything is checked, and it is taken whole or not at all.

use dc_core::DeviceId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::game::Sign;
use super::item::{Item, Reach};
use super::library::{Group, Library, MAX_SETS, Part, Scene, check};
use super::words;

/// What the file says it is.
const FORMAT: &str = "device-center-scenes";
/// What the text this computer keeps says it is, so that one is never taken for the other.
const LOCAL: &str = "device-center-scenes-of-this-computer";
/// The version this program writes, and the newest it reads.
pub const VERSION: u32 = 1;
/// The largest file that is read.
pub const MAX_BYTES: usize = 512 * 1024;

/// Whose text it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The one this computer keeps, with ids of its devices.
    Local,
    /// The one for another computer or person.
    ForOthers,
}

/// Why a file, or a scene, is not taken.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// It is larger than [`MAX_BYTES`].
    #[error("The file is too large to be one of Device Center's.")]
    TooLarge,
    /// It is something else.
    #[error("This is not a file of Device Center's scenes, or it is damaged.")]
    NotOurs,
    /// It is the text a computer keeps for itself.
    #[error("This is the file a computer keeps for itself. Use Export there and take that file.")]
    Local,
    /// A newer version wrote it.
    #[error("A newer version of Device Center wrote this file. Update this one first.")]
    Newer,
    /// It has a field, or a part of a value, that this version does not know.
    #[error("The file has something in it that this version of Device Center does not know.")]
    UnknownField,
    /// A name is empty, too long, or has characters that cannot be shown.
    #[error("A name is empty, longer than 40 characters, or has characters that cannot be shown.")]
    BadName,
    /// The same for a program.
    #[error("The name of a program is empty, too long, or a path.")]
    BadProgram,
    /// Two sets of a group have one name.
    #[error("Two of them are called {name}.")]
    SameName {
        /// The name.
        name: String,
    },
    /// A device or a setting is there twice.
    #[error("{name} has a device or a setting twice.")]
    Twice {
        /// The scene or the model.
        name: String,
    },
    /// It sets nothing.
    #[error("{name} sets nothing.")]
    Nothing {
        /// The scene.
        name: String,
    },
    /// Keys and equalizers have no programs.
    #[error("{name} is only put on by hand, but the file lists programs for it.")]
    ByHandOnly {
        /// The set.
        name: String,
    },
    /// More than fits.
    #[error("There are too many {what}.")]
    TooMany {
        /// Of what.
        what: &'static str,
    },
    /// This version does not know the model.
    #[error("It names the model {model}, which this version of Device Center does not know.")]
    UnknownModel {
        /// The model.
        model: String,
    },
    /// A setting that scenes never hold, or that belongs to another kind of device.
    #[error("It has a setting for {model} that a scene cannot hold.")]
    NotAllowed {
        /// The model.
        model: String,
    },
    /// A value no device takes.
    #[error("It asks {model} for {title}: {value}, which no such device takes.")]
    OutOfRange {
        /// The setting.
        title: String,
        /// Its value.
        value: String,
        /// The model.
        model: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    format: String,
    version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scenes: Vec<RawScene>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    keys: Vec<RawScene>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    equalizers: Vec<RawScene>,
    /// Since 0.1.31. A file without games stays one that older versions read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    games: Vec<RawScene>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    otherwise: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawScene {
    name: String,
    devices: Vec<RawPart>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    programs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    game: Option<Sign>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    by_program: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shortcut: Option<u8>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPart {
    by: Reach,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<DeviceId>,
    settings: Vec<Value>,
}

/// Reads a text of [`Library::to_text`], checking all of it.
///
/// # Errors
/// [`FileError`], and then nothing of it is taken.
pub fn parse(bytes: &[u8], kind: Kind) -> Result<Library, FileError> {
    if bytes.len() > MAX_BYTES {
        return Err(FileError::TooLarge);
    }
    let text: Value = serde_json::from_slice(bytes).map_err(|_| FileError::NotOurs)?;
    let format = text.get("format").and_then(Value::as_str);
    match (kind, format) {
        (Kind::ForOthers, Some(FORMAT)) | (Kind::Local, Some(LOCAL)) => {}
        (Kind::ForOthers, Some(LOCAL)) => return Err(FileError::Local),
        (Kind::ForOthers | Kind::Local, _) => return Err(FileError::NotOurs),
    }
    match text.get("version").and_then(Value::as_u64) {
        Some(v) if v == u64::from(VERSION) => {}
        Some(v) if v > u64::from(VERSION) => return Err(FileError::Newer),
        Some(_) | None => return Err(FileError::NotOurs),
    }
    let raw: RawFile = serde_json::from_value(text).map_err(|_| FileError::UnknownField)?;
    let mut library = Library {
        otherwise: raw.otherwise,
        ..Library::default()
    };
    for (group, sets) in [
        (Group::Scenes, raw.scenes),
        (Group::Keys, raw.keys),
        (Group::Equalizers, raw.equalizers),
        (Group::Games, raw.games),
    ] {
        if sets.len() > MAX_SETS {
            return Err(FileError::TooMany { what: "scenes" });
        }
        for set in sets {
            let scene = scene_of(set)?;
            check(group, &scene)?;
            if library.get(group, &scene.name).is_some() {
                return Err(FileError::SameName { name: scene.name });
            }
            library.group_mut(group).push(scene);
        }
    }
    checked(library, kind)
}

/// What belongs to one computer is not in a file for others, and points to something in its own.
fn checked(library: Library, kind: Kind) -> Result<Library, FileError> {
    match kind {
        Kind::ForOthers => {
            let sets = Group::ALL.into_iter().flat_map(|g| library.group(g));
            let own = |s: &Scene| {
                s.shortcut.is_some() || s.by_program || s.parts.iter().any(|p| p.id.is_some())
            };
            if library.otherwise.is_some() || sets.into_iter().any(own) {
                return Err(FileError::UnknownField);
            }
        }
        Kind::Local => {
            let otherwise = library.otherwise.as_deref();
            if otherwise.is_some_and(|name| library.get(Group::Scenes, name).is_none()) {
                return Err(FileError::NotOurs);
            }
            for slot in 1..=super::library::SHORTCUTS {
                let has = |s: &&Scene| s.shortcut == Some(slot);
                if library.scenes.iter().filter(has).count() > 1 {
                    return Err(FileError::NotOurs);
                }
            }
        }
    }
    Ok(library)
}

fn scene_of(raw: RawScene) -> Result<Scene, FileError> {
    let part = |raw: RawPart| {
        let items: Result<Vec<Item>, FileError> = raw.settings.iter().map(item_of).collect();
        Ok(Part {
            reach: raw.by,
            model: raw.model,
            id: raw.id,
            items: items?,
        })
    };
    Ok(Scene {
        name: raw.name,
        parts: raw
            .devices
            .into_iter()
            .map(part)
            .collect::<Result<_, _>>()?,
        programs: raw.programs,
        game: raw.game,
        by_program: raw.by_program,
        shortcut: raw.shortcut,
    })
}

/// A setting that is written again exactly as it came: a field that was passed over would be missing.
fn item_of(value: &Value) -> Result<Item, FileError> {
    let item: Item = serde_json::from_value(value.clone()).map_err(|_| FileError::UnknownField)?;
    let again = serde_json::to_value(&item).map_err(|_| FileError::UnknownField)?;
    if again == *value {
        Ok(item)
    } else {
        Err(FileError::UnknownField)
    }
}

fn raw_of(scene: &Scene, kind: Kind) -> Option<RawScene> {
    let part = |p: &Part| {
        // Without a model nobody else could tell which device is meant.
        if kind == Kind::ForOthers && p.model.is_none() {
            return None;
        }
        Some(RawPart {
            by: p.reach,
            model: p.model.clone(),
            id: p.id.filter(|_| kind == Kind::Local),
            settings: p
                .items
                .iter()
                .filter_map(|i| serde_json::to_value(i).ok())
                .collect(),
        })
    };
    let mut devices: Vec<RawPart> = Vec::new();
    for raw in scene.parts.iter().filter_map(part) {
        // Two devices of one model are one in a file that names no device: the first is taken.
        let same = |d: &RawPart| d.by == raw.by && d.model == raw.model;
        if kind == Kind::Local || !devices.iter().any(same) {
            devices.push(raw);
        }
    }
    (!devices.is_empty()).then(|| RawScene {
        name: scene.name.clone(),
        devices,
        programs: scene.programs.clone(),
        game: scene.game.clone(),
        by_program: scene.by_program && kind == Kind::Local,
        shortcut: scene.shortcut.filter(|_| kind == Kind::Local),
    })
}

impl Library {
    /// The text to keep here, or for others ([`Kind`]).
    #[must_use]
    pub fn to_text(&self, kind: Kind) -> String {
        let sets = |group: Group| {
            let all = self.group(group).iter();
            all.filter_map(|s| raw_of(s, kind)).collect()
        };
        let raw = RawFile {
            format: match kind {
                Kind::Local => LOCAL,
                Kind::ForOthers => FORMAT,
            }
            .to_owned(),
            version: VERSION,
            scenes: sets(Group::Scenes),
            keys: sets(Group::Keys),
            equalizers: sets(Group::Equalizers),
            games: sets(Group::Games),
            otherwise: self.otherwise.clone().filter(|_| kind == Kind::Local),
        };
        // Plain data with text keys: it always has a text.
        let mut text = serde_json::to_string_pretty(&raw).unwrap_or_default();
        text.push('\n');
        text
    }

    /// The models left out of a file for others, because this app does not know which they are: how many devices.
    #[must_use]
    pub fn not_exported(&self) -> usize {
        let parts = Group::ALL
            .into_iter()
            .flat_map(|g| self.group(g))
            .flat_map(|s| &s.parts);
        parts.filter(|p| p.model.is_none()).count()
    }

    /// What a file would bring, each set with what it would replace, for a person to choose from.
    #[must_use]
    pub fn compare(&self, incoming: &Library) -> Vec<Incoming> {
        let mut all = Vec::new();
        for group in Group::ALL {
            for set in incoming.group(group) {
                let mine = self.get(group, &set.name);
                all.push(Incoming {
                    group,
                    name: set.name.clone(),
                    effect: match mine {
                        None => Effect::New,
                        Some(mine) if same(mine, set) => Effect::Same,
                        Some(_) => Effect::Replaces,
                    },
                    lines: lines(set),
                });
            }
        }
        all
    }

    /// Takes the sets `chosen` names out of `incoming`. The devices of a set that is replaced stay the ones they are,
    /// and so does its shortcut. Nothing is sent to any device.
    ///
    /// # Errors
    /// [`FileError`]; nothing is taken then.
    pub fn take_in(
        &mut self,
        incoming: &Library,
        chosen: &dyn Fn(Group, &str) -> bool,
    ) -> Result<usize, FileError> {
        let mut new = self.clone();
        let mut taken = 0_usize;
        for group in Group::ALL {
            for set in incoming
                .group(group)
                .iter()
                .filter(|s| chosen(group, &s.name))
            {
                let mut set = set.clone();
                if let Some(mine) = self.get(group, &set.name) {
                    for part in &mut set.parts {
                        let same = |p: &&Part| p.reach == part.reach && p.model == part.model;
                        part.id = mine.parts.iter().find(same).and_then(|p| p.id);
                    }
                }
                let name = set.name.clone();
                new.keep(group, set)?;
                // What came from somebody else is not put on by itself before the person has seen to it.
                if let Some(taken) = new.get_mut(group, &name) {
                    taken.by_program = false;
                }
                taken = taken.saturating_add(1);
            }
        }
        *self = new;
        Ok(taken)
    }
}

/// Whether two sets do the same, wherever their devices are.
fn same(a: &Scene, b: &Scene) -> bool {
    let what = |s: &Scene| -> Vec<(Reach, Option<String>, Vec<Item>)> {
        let parts = s.parts.iter();
        parts
            .map(|p| (p.reach, p.model.clone(), p.items.clone()))
            .collect()
    };
    a.programs == b.programs && a.game == b.game && what(a) == what(b)
}

/// What taking a set would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// There is none of this name.
    New,
    /// It takes the place of one with this name.
    Replaces,
    /// There is the very same one already.
    Same,
}

/// A set in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    /// Its group.
    pub group: Group,
    /// Its name.
    pub name: String,
    /// What taking it would do.
    pub effect: Effect,
    /// All that is in it, one line each.
    pub lines: Vec<String>,
}

/// Everything in a set in words: "WH-1000XM4: Noise control: Off".
#[must_use]
pub fn lines(set: &Scene) -> Vec<String> {
    let of = |p: &Part| {
        let model = p.model.clone().unwrap_or_else(|| "A device".to_owned());
        let line = move |i: &Item| format!("{model}: {}: {}", words::title(i), words::value(i));
        p.items.iter().map(line).collect::<Vec<_>>()
    };
    let mut all: Vec<String> = set.parts.iter().flat_map(of).collect();
    if !set.programs.is_empty() {
        all.push(format!("Programs: {}", set.programs.join(", ")));
    }
    all.extend(
        set.game
            .iter()
            .map(|g| format!("While it runs: {}", g.words())),
    );
    all
}
