//! Which action each button of a mouse does while the app runs, and for which program in front.
//!
//! Nothing of this is written to a device: switching program only changes which buttons the app asks the mouse for.

use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::Path;

use dc_core::DeviceId;
use dc_core::buttons::ButtonMove;
use serde::{Deserialize, Serialize};

use crate::{disk, ui_guard};

/// Its file in the data folder.
pub const FILE: &str = "mouse-buttons.json";
const VERSION: u32 = 1;
const MAX_BYTES: usize = 512 * 1024;
/// The most mice, buttons with their ways and programs of one mouse.
const MAX_MICE: usize = 20;
const MAX_BINDINGS: usize = 400;
/// The most programs with buttons of their own for one mouse.
pub const MAX_PROGRAMS: usize = 20;

/// A button and a way of using it.
pub type Slot = (u16, ButtonMove);

/// The actions of the buttons of one set: the usual one, or that of one program. Each button and way has its actions in
/// the order they are done.
pub type Set = BTreeMap<Slot, Vec<String>>;
/// The most actions one way of one button does.
pub const MAX_STEPS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Mouse {
    name: String,
    always: Set,
    /// By the name of the program, as the system gives it.
    programs: BTreeMap<String, Set>,
}

/// The actions of the buttons of every mouse.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ButtonActions {
    mice: BTreeMap<DeviceId, Mouse>,
}

/// Why something cannot be kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BindError {
    /// The left or right button.
    #[error("The left and right button are never given to an action.")]
    Click,
    /// Too many mice, buttons or programs.
    #[error("Too many buttons or programs are kept already. Take one away first.")]
    Full,
    /// A name of a program that cannot be kept.
    #[error("The name of a program cannot be a path and cannot be empty.")]
    Program,
}

impl ButtonActions {
    /// What each button of the mouse does, with `program` in front: its own actions over the usual ones.
    #[must_use]
    pub fn effective(&self, mouse: DeviceId, program: Option<&str>) -> Set {
        let Some(m) = self.mice.get(&mouse) else {
            return Set::new();
        };
        let mut all = m.always.clone();
        if let Some((_, set)) = program.and_then(|p| m.program(p)) {
            all.extend(set.clone());
        }
        all
    }

    /// What is chosen in exactly this set, without what another one says.
    #[must_use]
    pub fn chosen(&self, mouse: DeviceId, program: Option<&str>, slot: Slot) -> &[String] {
        let set = self.mice.get(&mouse).and_then(|m| match program {
            None => Some(&m.always),
            Some(p) => m.program(p).map(|p| p.1),
        });
        set.and_then(|s| s.get(&slot)).map_or(&[], Vec::as_slice)
    }

    /// The programs with buttons of their own.
    #[must_use]
    pub fn programs(&self, mouse: DeviceId) -> Vec<&str> {
        let all = self.mice.get(&mouse);
        all.into_iter()
            .flat_map(|m| m.programs.keys().map(String::as_str))
            .collect()
    }

    /// Whether any mouse has buttons for a program, so that the system has to say which one is in front.
    #[must_use]
    pub fn follows_programs(&self) -> bool {
        self.mice.values().any(|m| !m.programs.is_empty())
    }

    /// The mice that have anything, with their names.
    pub fn mice(&self) -> impl Iterator<Item = (DeviceId, &str)> {
        self.mice.iter().map(|(id, m)| (*id, m.name.as_str()))
    }

    fn mouse(&mut self, id: DeviceId, name: &str) -> Result<&mut Mouse, BindError> {
        if !self.mice.contains_key(&id) && self.mice.len() >= MAX_MICE {
            return Err(BindError::Full);
        }
        let mouse = self.mice.entry(id).or_default();
        name.clone_into(&mut mouse.name);
        Ok(mouse)
    }

    /// Gives `slot` of the mouse these actions, done in this order, or none, in the set of `program` or the usual one.
    ///
    /// # Errors
    /// [`BindError`].
    pub fn set(
        &mut self,
        id: DeviceId,
        name: &str,
        program: Option<&str>,
        slot: Slot,
        actions: &[String],
    ) -> Result<(), BindError> {
        if matches!(slot.0, 0x50 | 0x51) {
            return Err(BindError::Click);
        }
        if program.is_some_and(|p| !crate::scenes::valid_program(p)) {
            return Err(BindError::Program);
        }
        if actions.len() > MAX_STEPS {
            return Err(BindError::Full);
        }
        let mouse = self.mouse(id, name)?;
        let sets = mouse.programs.values().chain([&mouse.always]);
        let count: usize = sets.map(BTreeMap::len).sum();
        let set = match program {
            None => &mut mouse.always,
            Some(p) => mouse.program_mut(p)?,
        };
        if actions.is_empty() {
            set.remove(&slot);
        } else {
            if !set.contains_key(&slot) && count >= MAX_BINDINGS {
                return Err(BindError::Full);
            }
            set.insert(slot, actions.to_vec());
        }
        self.tidy(id);
        Ok(())
    }

    /// Adds a set for `program`, which is as the usual one until something is chosen.
    ///
    /// # Errors
    /// [`BindError`].
    pub fn add_program(
        &mut self,
        id: DeviceId,
        name: &str,
        program: &str,
    ) -> Result<(), BindError> {
        self.mouse(id, name)?.program_mut(program).map(|_| ())
    }

    /// Takes everything of a mouse away.
    pub fn remove_mouse(&mut self, id: DeviceId) {
        self.mice.remove(&id);
    }

    /// Takes the set of `program` away.
    pub fn remove_program(&mut self, id: DeviceId, program: &str) {
        if let Some(m) = self.mice.get_mut(&id) {
            let same = program.to_lowercase();
            m.programs.retain(|p, _| p.to_lowercase() != same);
        }
        self.tidy(id);
    }

    /// An action was renamed.
    pub fn renamed(&mut self, old: &str, new: &str) {
        self.each_set(|set| {
            for action in set.values_mut().flatten().filter(|a| *a == old) {
                new.clone_into(action);
            }
        });
    }

    /// An action was deleted.
    pub fn forget(&mut self, name: &str) {
        self.each_set(|set| {
            for all in set.values_mut() {
                all.retain(|a| a != name);
            }
            set.retain(|_, all| !all.is_empty());
        });
        let ids: Vec<DeviceId> = self.mice.keys().copied().collect();
        for id in ids {
            self.tidy(id);
        }
    }

    fn each_set(&mut self, mut change: impl FnMut(&mut Set)) {
        for m in self.mice.values_mut() {
            change(&mut m.always);
            m.programs.values_mut().for_each(&mut change);
        }
    }

    /// A mouse at another USB port has another id: when exactly one kept mouse has this name, what is kept is its.
    pub fn adopt(&mut self, id: DeviceId, name: &str, here: &[DeviceId]) -> bool {
        if self.mice.contains_key(&id) {
            return false;
        }
        let mut same = self
            .mice
            .iter()
            .filter(|(other, m)| m.name == name && !here.contains(other))
            .map(|(other, _)| *other);
        let (Some(old), None) = (same.next(), same.next()) else {
            return false;
        };
        drop(same);
        if let Some(kept) = self.mice.remove(&old) {
            self.mice.insert(id, kept);
        }
        true
    }

    /// A mouse with nothing is not kept; an empty set of a program is, as the person added it.
    fn tidy(&mut self, id: DeviceId) {
        let empty = self
            .mice
            .get(&id)
            .is_some_and(|m| m.always.is_empty() && m.programs.is_empty());
        if empty {
            self.mice.remove(&id);
        }
    }

    /// The text of the file.
    #[must_use]
    pub fn to_text(&self) -> String {
        let bindings = |set: &Set, program: Option<&str>| -> Vec<RawBinding> {
            set.iter()
                .flat_map(|(slot, all)| all.iter().map(move |a| (slot, a)))
                .map(|((button, way), action)| RawBinding {
                    button: *button,
                    way: way.word().to_owned(),
                    action: action.clone(),
                    program: program.map(str::to_owned),
                })
                .collect()
        };
        let mice = self
            .mice
            .iter()
            .map(|(device, m)| {
                let mut buttons = bindings(&m.always, None);
                for (program, set) in &m.programs {
                    buttons.extend(bindings(set, Some(program)));
                }
                RawMouse {
                    device: *device,
                    name: m.name.clone(),
                    programs: m.programs.keys().cloned().collect(),
                    buttons,
                }
            })
            .collect();
        let raw = Raw {
            version: VERSION,
            mice,
        };
        serde_json::to_string_pretty(&raw).unwrap_or_default()
    }

    /// Reads the file; what breaks a rule is left out, and another version is nothing.
    ///
    /// # Errors
    /// [`io::Error`] when it is not such a file.
    pub fn parse(text: &[u8]) -> io::Result<Self> {
        let raw: Raw = serde_json::from_slice(text).map_err(io::Error::other)?;
        if raw.version != VERSION {
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                "written by a newer Device Center",
            ));
        }
        let mut all = Self::default();
        for m in raw.mice {
            for program in &m.programs {
                let _ = all.add_program(m.device, &m.name, program);
            }
            for b in m.buttons {
                let Some(way) = ButtonMove::of_word(&b.way) else {
                    continue;
                };
                let slot = (b.button, way);
                // Lines of one button and way are its actions in their order.
                let mut steps = all.chosen(m.device, b.program.as_deref(), slot).to_vec();
                steps.push(b.action);
                let _ = all.set(m.device, &m.name, b.program.as_deref(), slot, &steps);
            }
        }
        Ok(all)
    }

    /// Reads it from the data folder; nothing when there is no file. Never on the window's thread.
    ///
    /// # Errors
    /// [`io::Error`] when there is a file and it cannot be read: it is then left alone.
    pub fn load(dir: &Path) -> io::Result<Self> {
        ui_guard::may_block("reading the buttons of mice");
        match disk::read(&dir.join(FILE), MAX_BYTES) {
            Ok(Some(bytes)) if bytes.len() <= MAX_BYTES => Self::parse(&bytes),
            Ok(_) => Err(io::Error::other("not a file of this app")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Writes it. Never on the window's thread.
    ///
    /// # Errors
    /// [`io::Error`].
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        ui_guard::may_block("keeping the buttons of mice");
        disk::replace(dir, FILE, &self.to_text())
    }
}

impl Mouse {
    /// The set of the program of this name, however it is written.
    fn program(&self, name: &str) -> Option<(&str, &Set)> {
        let wanted = name.to_lowercase();
        self.programs
            .iter()
            .find(|(p, _)| p.to_lowercase() == wanted)
            .map(|(p, s)| (p.as_str(), s))
    }

    fn program_mut(&mut self, name: &str) -> Result<&mut Set, BindError> {
        if !crate::scenes::valid_program(name) {
            return Err(BindError::Program);
        }
        let known = self.program(name).map(|(p, _)| p.to_owned());
        if known.is_none() && self.programs.len() >= MAX_PROGRAMS {
            return Err(BindError::Full);
        }
        Ok(self
            .programs
            .entry(known.unwrap_or_else(|| name.to_owned()))
            .or_default())
    }
}

#[derive(Serialize, Deserialize)]
struct Raw {
    version: u32,
    mice: Vec<RawMouse>,
}

#[derive(Serialize, Deserialize)]
struct RawMouse {
    device: DeviceId,
    name: String,
    #[serde(default)]
    programs: Vec<String>,
    buttons: Vec<RawBinding>,
}

#[derive(Serialize, Deserialize)]
struct RawBinding {
    button: u16,
    way: String,
    action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    program: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> DeviceId {
        DeviceId::from_bytes([n; 16])
    }

    fn steps(all: &[&str]) -> Vec<String> {
        all.iter().map(|a| (*a).to_owned()).collect()
    }

    const PRESS: Slot = (0x52, ButtonMove::Press);
    const LEFT: Slot = (0xC3, ButtonMove::Left);

    #[test]
    fn a_program_has_its_own_and_else_the_usual_ones() {
        let mut all = ButtonActions::default();
        all.set(id(1), "Mouse", None, PRESS, &steps(&["A"]))
            .unwrap();
        all.set(id(1), "Mouse", None, LEFT, &steps(&["B"])).unwrap();
        all.set(id(1), "Mouse", Some("Firefox"), PRESS, &steps(&["C"]))
            .unwrap();
        assert_eq!(all.effective(id(1), None)[&PRESS], ["A"]);
        let firefox = all.effective(id(1), Some("firefox"));
        assert_eq!(
            (&firefox[&PRESS][..], &firefox[&LEFT][..]),
            (&steps(&["C"])[..], &steps(&["B"])[..])
        );
        assert_eq!(all.effective(id(1), Some("code"))[&PRESS], ["A"]);
        assert!(all.effective(id(2), None).is_empty());
        assert!(all.follows_programs());
        all.remove_program(id(1), "FIREFOX");
        assert!(!all.follows_programs());
    }

    #[test]
    fn the_clicks_and_paths_are_refused() {
        let mut all = ButtonActions::default();
        for cid in [0x50, 0x51] {
            let slot = (cid, ButtonMove::Press);
            assert_eq!(
                all.set(id(1), "M", None, slot, &steps(&["A"])),
                Err(BindError::Click)
            );
        }
        assert_eq!(
            all.set(id(1), "M", Some("/usr/bin/x"), PRESS, &steps(&["A"])),
            Err(BindError::Program)
        );
        assert_eq!(all, ButtonActions::default());
    }

    #[test]
    fn it_goes_to_a_file_and_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut all = ButtonActions::default();
        all.set(id(1), "Mouse", None, LEFT, &steps(&["A", "B"]))
            .unwrap();
        all.add_program(id(1), "Mouse", "code").unwrap();
        all.save(dir.path()).unwrap();
        assert_eq!(ButtonActions::load(dir.path()).unwrap(), all);
        std::fs::write(dir.path().join(FILE), "{\"version\":9,\"mice\":[]}").unwrap();
        assert!(ButtonActions::load(dir.path()).is_err());
        let other = tempfile::tempdir().unwrap();
        assert_eq!(
            ButtonActions::load(other.path()).unwrap(),
            ButtonActions::default()
        );
    }

    #[test]
    fn a_renamed_or_deleted_action_is_followed() {
        let mut all = ButtonActions::default();
        all.set(id(1), "Mouse", None, PRESS, &steps(&["A"]))
            .unwrap();
        all.renamed("A", "B");
        assert_eq!(all.effective(id(1), None)[&PRESS], ["B"]);
        all.forget("B");
        assert_eq!(all, ButtonActions::default());
    }

    #[test]
    fn a_mouse_at_another_port_is_known_by_its_name_only_when_it_is_the_only_one() {
        let mut all = ButtonActions::default();
        all.set(id(1), "Mouse", None, PRESS, &steps(&["A"]))
            .unwrap();
        assert!(!all.adopt(id(3), "Other", &[]));
        assert!(all.adopt(id(2), "Mouse", &[id(2)]));
        assert_eq!(all.effective(id(2), None)[&PRESS], ["A"]);
        all.set(id(1), "Mouse", None, PRESS, &steps(&["A"]))
            .unwrap();
        assert!(!all.adopt(id(3), "Mouse", &[]));
    }
}
