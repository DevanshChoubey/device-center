//! The scenes, sets of keys and equalizers a person keeps.

use dc_core::DeviceId;

use super::file::FileError;
use super::item::{Item, Reach};
use super::models::{fits, in_range, known};
use super::words;

/// The longest name of a scene, in characters.
pub const MAX_NAME: usize = 40;
/// The most sets of each group.
pub(super) const MAX_SETS: usize = 50;
/// The most devices of one set.
pub(super) const MAX_DEVICES: usize = 20;
/// The most things set on one device: a keyboard has more keys than anything has settings.
pub(super) const MAX_ITEMS: usize = 200;
/// The most programs of one scene.
pub const MAX_PROGRAMS: usize = 30;
/// The longest name of a program, in characters.
pub(super) const MAX_PROGRAM: usize = 120;
/// How many scenes can have a shortcut.
pub const SHORTCUTS: u8 = 3;

/// Where a set is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Settings, put on by hand, by a shortcut or by the program in front.
    Scenes,
    /// What keys and buttons do. By hand only.
    Keys,
    /// Equalizers. By hand only.
    Equalizers,
}

impl Group {
    /// Every group, in the order they are shown.
    pub const ALL: [Self; 3] = [Self::Scenes, Self::Keys, Self::Equalizers];

    /// Whether a set of this group may hold `item`.
    #[must_use]
    pub fn takes(self, item: &Item) -> bool {
        let key = matches!(item, Item::Key { .. });
        item.allowed()
            && match self {
                Self::Scenes => !key,
                Self::Keys => key,
                Self::Equalizers => item.is_equalizer(),
            }
    }
}

/// What a set does to one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// How the device is reached.
    pub reach: Reach,
    /// The model. `None` for one that is known only by its id here; it cannot go into a file for others.
    pub model: Option<String>,
    /// The device on this computer; `None` for one that came in a file.
    pub id: Option<DeviceId>,
    /// What is set, in this order.
    pub items: Vec<Item>,
}

/// A named set of settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    /// Its name, unique in its group.
    pub name: String,
    /// The devices, each once.
    pub parts: Vec<Part>,
    /// The programs that put it on, by the names the system gives them.
    pub programs: Vec<String>,
    /// Whether the person lets them. Never in a file for others, and off after one is taken.
    pub by_program: bool,
    /// Its shortcut, from 1 to [`SHORTCUTS`]; no two scenes have the same.
    pub shortcut: Option<u8>,
}

impl Scene {
    /// An empty one.
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            name,
            parts: Vec::new(),
            programs: Vec::new(),
            by_program: false,
            shortcut: None,
        }
    }

    /// How many things it sets.
    #[must_use]
    pub fn len(&self) -> usize {
        self.parts.iter().map(|p| p.items.len()).sum()
    }

    /// Whether it sets nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.parts.iter().all(|p| p.items.is_empty())
    }
}

/// Everything a person keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    /// The scenes, in the person's order.
    pub scenes: Vec<Scene>,
    /// The sets of keys.
    pub keys: Vec<Scene>,
    /// The equalizers.
    pub equalizers: Vec<Scene>,
    /// The scene for when a program is in front that puts none on; `None` changes nothing then. Never in a file for
    /// others.
    pub otherwise: Option<String>,
}

/// Whether `text` can be shown in a line without playing tricks: no control characters, nothing invisible, nothing
/// that turns the direction of the text.
fn plain(text: &str) -> bool {
    !text.chars().any(|c| {
        c.is_control()
            || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFFD}')
    })
}

/// Whether `name` can be a scene's.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && name.chars().count() <= MAX_NAME && plain(name)
}

/// Whether `program` can be in a list: a name, never a path, which could have the person's own name in it.
#[must_use]
pub fn valid_program(program: &str) -> bool {
    !program.is_empty()
        && program.trim() == program
        && program.chars().count() <= MAX_PROGRAM
        && !program.contains(['/', '\\'])
        && plain(program)
}

/// Whether `model` can be a model's name.
pub(super) fn valid_model(model: &str) -> bool {
    !model.is_empty() && model.chars().count() <= 80 && plain(model)
}

impl Library {
    /// The sets of a group.
    #[must_use]
    pub fn group(&self, group: Group) -> &[Scene] {
        match group {
            Group::Scenes => &self.scenes,
            Group::Keys => &self.keys,
            Group::Equalizers => &self.equalizers,
        }
    }

    pub(super) fn group_mut(&mut self, group: Group) -> &mut Vec<Scene> {
        match group {
            Group::Scenes => &mut self.scenes,
            Group::Keys => &mut self.keys,
            Group::Equalizers => &mut self.equalizers,
        }
    }

    /// The set of this name.
    #[must_use]
    pub fn get(&self, group: Group, name: &str) -> Option<&Scene> {
        self.group(group).iter().find(|s| s.name == name)
    }

    /// The set of this name, to change it.
    #[must_use]
    pub fn get_mut(&mut self, group: Group, name: &str) -> Option<&mut Scene> {
        self.group_mut(group).iter_mut().find(|s| s.name == name)
    }

    /// The scene with this shortcut.
    #[must_use]
    pub fn with_shortcut(&self, slot: u8) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.shortcut == Some(slot))
    }

    /// The first shortcut no scene has.
    #[must_use]
    pub fn free_shortcut(&self) -> Option<u8> {
        (1..=SHORTCUTS).find(|slot| self.with_shortcut(*slot).is_none())
    }

    /// Keeps `scene`, in the place of one with its name. That one's programs, shortcut and switch stay when `scene` brings
    /// none.
    ///
    /// # Errors
    /// Why it cannot be kept ([`FileError`]); nothing is changed then.
    pub fn keep(&mut self, group: Group, mut scene: Scene) -> Result<(), FileError> {
        check(group, &scene)?;
        let list = self.group_mut(group);
        if let Some(old) = list.iter_mut().find(|s| s.name == scene.name) {
            if scene.programs.is_empty() {
                scene.programs = std::mem::take(&mut old.programs);
            }
            scene.shortcut = old.shortcut;
            scene.by_program = old.by_program;
            *old = scene;
        } else if list.len() >= MAX_SETS {
            return Err(FileError::TooMany { what: "scenes" });
        } else {
            list.push(scene);
        }
        Ok(())
    }

    /// Forgets a set. Whether there was one.
    pub fn remove(&mut self, group: Group, name: &str) -> bool {
        let list = self.group_mut(group);
        let before = list.len();
        list.retain(|s| s.name != name);
        if group == Group::Scenes && self.otherwise.as_deref() == Some(name) {
            self.otherwise = None;
        }
        self.group(group).len() != before
    }

    /// Whether the program in front puts any scene on.
    #[must_use]
    pub fn follows_programs(&self) -> bool {
        self.scenes.iter().any(|s| s.by_program)
    }

    /// The scene that `program` puts on; the first, should two have it in their lists.
    #[must_use]
    pub fn for_program(&self, program: &str) -> Option<&Scene> {
        // Windows and macOS do not tell names apart by case, and neither would a person.
        let same = |p: &String| p.to_lowercase() == program.to_lowercase();
        self.scenes
            .iter()
            .find(|s| s.by_program && s.programs.iter().any(same))
    }
}

/// Checks a set whole: whoever made it, the app or a file of a stranger.
pub(super) fn check(group: Group, scene: &Scene) -> Result<(), FileError> {
    let many = |what| Err(FileError::TooMany { what });
    if !valid_name(&scene.name) {
        return Err(FileError::BadName);
    }
    if scene.is_empty() {
        return Err(FileError::Nothing {
            name: scene.name.clone(),
        });
    }
    if scene.parts.len() > MAX_DEVICES {
        return many("devices in one scene");
    }
    if scene.programs.len() > MAX_PROGRAMS {
        return many("programs in one scene");
    }
    if group != Group::Scenes && !scene.programs.is_empty() {
        return Err(FileError::ByHandOnly {
            name: scene.name.clone(),
        });
    }
    if scene.programs.iter().any(|p| !valid_program(p)) {
        return Err(FileError::BadProgram);
    }
    if (scene.shortcut).is_some_and(|slot| !(1..=SHORTCUTS).contains(&slot)) {
        return Err(FileError::NotOurs);
    }
    for (index, part) in scene.parts.iter().enumerate() {
        check_part(group, part)?;
        let same = |p: &Part| p.reach == part.reach && p.model == part.model && p.id == part.id;
        if scene.parts.iter().take(index).any(same) {
            return Err(FileError::Twice {
                name: scene.name.clone(),
            });
        }
    }
    Ok(())
}

fn check_part(group: Group, part: &Part) -> Result<(), FileError> {
    let model = part.model.as_deref();
    match model {
        None if part.id.is_none() => return Err(FileError::NotOurs),
        Some(name) if !valid_model(name) => return Err(FileError::NotOurs),
        Some(name) if !known(part.reach, name) => {
            return Err(FileError::UnknownModel {
                model: name.to_owned(),
            });
        }
        Some(_) | None => {}
    }
    if part.items.len() > MAX_ITEMS {
        return Err(FileError::TooMany {
            what: "settings for one device",
        });
    }
    let shown = || model.unwrap_or("a device").to_owned();
    let mut titles: Vec<String> = Vec::new();
    for item in &part.items {
        let title = words::title(item);
        let fits = match item {
            Item::Bluetooth(setting) => model.is_none_or(|m| fits(m, setting)),
            Item::Headset(_) | Item::Input(_) | Item::Key { .. } => true,
        };
        if item.reach() != part.reach || !fits || !group.takes(item) {
            return Err(FileError::NotAllowed { model: shown() });
        }
        if !in_range(item) || super::find::has_unknown(item) {
            return Err(FileError::OutOfRange {
                title,
                value: words::value(item),
                model: shown(),
            });
        }
        if titles.contains(&title) {
            return Err(FileError::Twice { name: shown() });
        }
        titles.push(title);
    }
    Ok(())
}
