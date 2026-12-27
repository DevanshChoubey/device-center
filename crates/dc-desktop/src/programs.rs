//! The programs that are installed, by name, for an action that opens one; and how the entry of each says that it is started.
//!
//! - Linux: the desktop entries of the person and the system (`applications/*.desktop`). One the desktop's own menu does not
//!   show is not listed, nor one that wants a terminal: this app has none to give.
//! - Windows: the shortcuts of the Start menu. An app of the Store has none, so it is not listed.
//! - macOS: the apps in the folders Applications, of the system, of all and of the person.
//!
//! An action keeps the id of the entry, not what the entry says: an update of the program can change that. A Linux entry is
//! split into the program and its arguments here, as its specification says; no shell reads it.
// derived-doc: <https://specifications.freedesktop.org/desktop-entry-spec/1.5/> (1.5, 2020): "Recognized desktop entry keys",
// "The Exec key", "Localized values for keys", "Desktop File ID"; read 2026-12-25.

use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
mod entry;

use crate::open::{Call, OpenError};

/// The most files of a folder that are looked at, and how deep.
const MAX_FILES: usize = 5_000;
const MAX_DEPTH: u8 = 4;

/// An installed program.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Installed {
    /// Its name, as the system's menu shows it.
    pub name: String,
    /// Which entry it is.
    pub id: String,
}

/// Why there is no list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoList {
    /// The app runs in a sandbox, where the programs of the computer are out of reach.
    #[error("the app runs in a sandbox")]
    Sandbox,
    /// The system has none, or it cannot be read.
    #[error("the system has no list of programs")]
    Nothing,
}

/// The files under `folder` that end in `end`, each with its path from there. A folder that ends so is one too, and is not
/// looked into (an app of a Mac).
fn files(folder: &Path, end: &str) -> Vec<(PathBuf, PathBuf)> {
    let mut found = Vec::new();
    let mut open = vec![(folder.to_owned(), 0_u8)];
    let mut looked = 0_usize;
    while let Some((next, depth)) = open.pop() {
        for file in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            looked = looked.saturating_add(1);
            if looked > MAX_FILES {
                return found;
            }
            let path = file.path();
            let ends = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(end));
            if ends {
                if let Ok(short) = path.strip_prefix(folder) {
                    found.push((short.to_owned(), path.clone()));
                }
            } else if depth < MAX_DEPTH && path.is_dir() {
                open.push((path, depth.saturating_add(1)));
            }
        }
    }
    found
}

/// Every program that is installed, by name. It reads many files: not for the UI thread.
///
/// # Errors
/// [`NoList`].
pub fn installed() -> Result<Vec<Installed>, NoList> {
    let mut all = system::installed()?;
    all.sort_by_cached_key(|p| (p.name.to_lowercase(), p.id.clone()));
    all.dedup();
    if all.is_empty() {
        return Err(NoList::Nothing);
    }
    Ok(all)
}

/// The entries with the category `Game` that the menu shows: the name of each, and its command.
#[cfg(target_os = "linux")]
pub(crate) fn games() -> Vec<(String, Vec<String>)> {
    system::games()
}

/// Every app of this Mac: its name and where it is.
#[cfg(target_os = "macos")]
pub(crate) fn apps() -> Vec<(String, PathBuf)> {
    system::apps()
}

/// How the program with this id is started.
pub(crate) fn call(id: &str) -> Result<Call, OpenError> {
    // An id from a file never leads out of the folders of the programs.
    let plain = |c| matches!(c, std::path::Component::Normal(_));
    if id.is_empty() || !Path::new(id).components().all(plain) {
        return Err(OpenError::NotFound);
    }
    system::call(id)
}

/// The names of `files` without their ends, for systems where the file has the name of the program.
#[cfg(not(target_os = "linux"))]
fn by_file(folders: &[PathBuf], end: &str) -> Result<Vec<Installed>, NoList> {
    let all = folders.iter().flat_map(|folder| files(folder, end));
    // On a system that keeps them elsewhere there is not one of these folders.
    if !folders.iter().any(|folder| folder.is_dir()) {
        return Err(NoList::Nothing);
    }
    let named = all.filter_map(|(short, _)| {
        Some(Installed {
            name: short.file_stem()?.to_str()?.to_owned(),
            id: short.to_str()?.to_owned(),
        })
    });
    Ok(named.collect())
}

#[cfg(not(target_os = "linux"))]
fn find(folders: &[PathBuf], id: &str, end: &str) -> Result<PathBuf, OpenError> {
    let ends = Path::new(id)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(end));
    let mut places = folders.iter().map(|folder| folder.join(id));
    let there = places.find(|path| ends && path.exists());
    there.ok_or(OpenError::NotFound)
}

#[cfg(target_os = "linux")]
mod system {
    use std::path::{Path, PathBuf};

    use super::entry::{self, Here};
    use super::{Installed, NoList, files};
    use crate::open::{Call, OpenError};
    use crate::sandbox::{FLATPAK_INFO, in_flatpak};

    /// The folders with entries. An entry of an earlier one hides those with its id in later ones.
    fn folders() -> Vec<PathBuf> {
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
        let own = var("XDG_DATA_HOME").map(PathBuf::from).or_else(|| {
            let home = std::env::home_dir()?;
            Some(home.join(".local/share"))
        });
        let system = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share/:/usr/share/".into());
        let system: Vec<PathBuf> = std::env::split_paths(&system).collect();
        let all = own.into_iter().chain(system);
        all.filter(|p| p.is_absolute())
            .map(|p| p.join("applications"))
            .collect()
    }

    pub(super) fn installed() -> Result<Vec<Installed>, NoList> {
        if in_flatpak(Path::new(FLATPAK_INFO)) {
            return Err(NoList::Sandbox);
        }
        Ok(list(&folders(), &Here::now()))
    }

    /// The entries of `folders` that the desktop's menu shows.
    pub(super) fn list(folders: &[PathBuf], here: &Here) -> Vec<Installed> {
        let all = entries(folders, here).into_iter();
        all.map(|(id, name, _, _)| Installed { name, id }).collect()
    }

    /// Those of them that are games, with their commands.
    pub(super) fn games() -> Vec<(String, Vec<String>)> {
        games_in(&folders(), &Here::now())
    }

    pub(super) fn games_in(folders: &[PathBuf], here: &Here) -> Vec<(String, Vec<String>)> {
        let all = entries(folders, here).into_iter();
        all.filter(|(_, _, entry, _)| entry.is_game())
            .filter_map(|(_, name, entry, path)| Some((name, entry.command(&path, here)?)))
            .collect()
    }

    /// The id, the name, the entry and its file.
    type Shown = (String, String, entry::Entry, PathBuf);

    fn entries(folders: &[PathBuf], here: &Here) -> Vec<Shown> {
        let mut seen = std::collections::BTreeSet::new();
        let mut all = Vec::new();
        for folder in folders {
            for (short, path) in files(folder, "desktop") {
                let Some(id) = short.to_str().map(|s| s.replace('/', "-")) else {
                    continue;
                };
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(entry) = entry::read(&path)
                    && let Some(name) = entry.listed(here)
                {
                    all.push((id, name, entry, path));
                }
            }
        }
        all
    }

    pub(super) fn call(id: &str) -> Result<Call, OpenError> {
        if in_flatpak(Path::new(FLATPAK_INFO)) {
            return Err(OpenError::Sandbox);
        }
        start(&folders(), id, &Here::now())
    }

    pub(super) fn start(folders: &[PathBuf], id: &str, here: &Here) -> Result<Call, OpenError> {
        // The entry a folder has directly, or in a folder of its own whose name is the start of the id.
        let path = folders.iter().find_map(|folder| {
            let straight = folder.join(id);
            if straight.is_file() {
                return Some(straight);
            }
            let mut all = files(folder, "desktop").into_iter();
            let same = |s: &PathBuf| s.to_str().is_some_and(|s| s.replace('/', "-") == id);
            all.find(|(short, _)| same(short)).map(|(_, path)| path)
        });
        let path = path.ok_or(OpenError::NotFound)?;
        let entry = entry::read(&path).ok_or(OpenError::NotFound)?;
        entry.listed(here).ok_or(OpenError::NotFound)?;
        let mut words = entry
            .command(&path, here)
            .ok_or(OpenError::Failed)?
            .into_iter();
        let program = words.next().ok_or(OpenError::Failed)?;
        Ok(Call {
            program: program.into(),
            args: words.map(Into::into).collect(),
            opener: false,
            folder: entry.folder(),
        })
    }
}

#[cfg(windows)]
mod system {
    use std::path::PathBuf;

    use super::{Installed, NoList, by_file, find};
    use crate::open::{Call, OpenError, opener};

    // derived-doc: the folders FOLDERID_Programs and FOLDERID_CommonPrograms at their usual places,
    // <https://learn.microsoft.com/windows/win32/shell/knownfolderid>, read 2026-12-25.
    fn folders() -> Vec<PathBuf> {
        let menu = |name| {
            let folder = PathBuf::from(std::env::var_os(name)?);
            let folder = folder.join("Microsoft\\Windows\\Start Menu\\Programs");
            folder.is_absolute().then_some(folder)
        };
        ["APPDATA", "ProgramData"]
            .into_iter()
            .filter_map(menu)
            .collect()
    }

    pub(super) fn installed() -> Result<Vec<Installed>, NoList> {
        by_file(&folders(), "lnk")
    }

    pub(super) fn call(id: &str) -> Result<Call, OpenError> {
        let path = find(&folders(), id, "lnk")?;
        Ok(opener(path.to_str().ok_or(OpenError::NotFound)?))
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::path::PathBuf;

    use super::{Installed, NoList, by_file, find};
    use crate::open::{Call, OpenError};

    fn folders() -> Vec<PathBuf> {
        let own = std::env::home_dir().map(|home| home.join("Applications"));
        let all = ["/Applications", "/System/Applications"].map(PathBuf::from);
        all.into_iter().chain(own).collect()
    }

    pub(super) fn installed() -> Result<Vec<Installed>, NoList> {
        by_file(&folders(), "app")
    }

    pub(super) fn apps() -> Vec<(String, PathBuf)> {
        let all = folders().into_iter().flat_map(|f| super::files(&f, "app"));
        all.filter_map(|(short, path)| Some((short.file_stem()?.to_str()?.to_owned(), path)))
            .collect()
    }

    pub(super) fn call(id: &str) -> Result<Call, OpenError> {
        let path = find(&folders(), id, "app")?;
        Ok(Call {
            program: "/usr/bin/open".into(),
            args: vec!["-a".into(), path.into()],
            opener: true,
            folder: None,
        })
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::entry::Here;
    use super::*;

    fn write(folder: &Path, name: &str, text: &str) -> std::io::Result<()> {
        let path = folder.join(name);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, format!("[Desktop Entry]\nType=Application\n{text}"))
    }

    #[test]
    fn the_list_has_what_the_menu_shows_and_the_persons_own_entry_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let (own, system) = (tmp.path().join("own"), tmp.path().join("system"));
        write(&system, "a.desktop", "Name=Files\nExec=sh --old %U\n").unwrap();
        write(
            &own,
            "a.desktop",
            "Name=My files\nExec=sh --new \"a b\" %U\n",
        )
        .unwrap();
        write(&system, "kde/b.desktop", "Name=Beta\nExec=sh\n").unwrap();
        write(&system, "gone.desktop", "Name=Gone\nExec=sh\n").unwrap();
        write(&own, "gone.desktop", "Hidden=true\n").unwrap();
        write(
            &system,
            "c.desktop",
            "Name=Quiet\nExec=sh\nNoDisplay=true\n",
        )
        .unwrap();
        write(&system, "readme.txt", "Name=No\nExec=sh\n").unwrap();
        let folders = [own, system];
        let here = Here::of("GNOME", "C");
        let mut list = system::list(&folders, &here);
        list.sort();
        let list: Vec<_> = list.iter().map(|p| (&*p.name, &*p.id)).collect();
        assert_eq!(list, [("Beta", "kde-b.desktop"), ("My files", "a.desktop")]);

        let call = system::start(&folders, "a.desktop", &here).ok().unwrap();
        assert_eq!(
            (call.program, call.args),
            ("sh".into(), vec!["--new".into(), "a b".into()])
        );
        assert!(system::start(&folders, "kde-b.desktop", &here).is_ok());
        for not in ["c.desktop", "gone.desktop", "none.desktop"] {
            let why = system::start(&folders, not, &here).err();
            assert_eq!(why, Some(OpenError::NotFound), "{not}");
        }
    }

    #[test]
    fn only_entries_of_the_category_game_are_games() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().to_owned();
        let kart = "Name=Kart\nExec=sh -x %U\nCategories=Game;ArcadeGame;\n";
        write(&folder, "kart.desktop", kart).unwrap();
        let files = "Name=Files\nExec=sh\nCategories=Utility;GameTool;\n";
        write(&folder, "files.desktop", files).unwrap();
        let hidden = "Name=Quiet\nExec=sh\nNoDisplay=true\nCategories=Game;\n";
        write(&folder, "quiet.desktop", hidden).unwrap();
        let games = system::games_in(&[folder], &Here::of("GNOME", "C"));
        assert_eq!(
            games,
            [("Kart".to_owned(), vec!["sh".to_owned(), "-x".to_owned()])]
        );
    }

    #[test]
    fn an_id_from_a_file_never_leads_out_of_the_folders() {
        for id in ["", "../a.desktop", "/tmp/a.desktop", "a/../../b.desktop"] {
            assert_eq!(call(id).err(), Some(OpenError::NotFound), "{id}");
        }
    }
}
