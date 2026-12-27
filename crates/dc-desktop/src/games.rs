//! The games that are installed, for the list of "Add a game": local files only, read when the person opens the list.
//!
//! - Every system: Steam's own files, `libraryfolders.vdf` for where its games are and an `appmanifest_*.acf` for each.
//! - Linux: the desktop entries with the category `Game`.
//! - macOS: the apps in the folders Applications that say in their `Info.plist` that they are games.
//! - Windows has no such list: a shortcut of the Start menu does not say what it opens.
//!
//! Programs that only start games (Lutris, Heroic) are left out: what runs then is not they.
// derived-doc: Steam's text format, <https://developer.valvesoftware.com/wiki/KeyValues>; the categories,
// <https://specifications.freedesktop.org/menu-spec/latest/category-registry.html>; `LSApplicationCategoryType`,
// <https://developer.apple.com/documentation/bundleresources/information-property-list/lsapplicationcategorytype>; read 2026-12-27.
// derived-upstream: lutris/lutris 45899dc9, `lutris/util/steam/` for the places and names of Steam's files.

use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::programs::NoList;
use crate::running::Sign;

/// The largest file of Steam that is read. A manifest has some kilobytes.
const MAX_BYTES: u64 = 1024 * 1024;
/// The most games that are listed, and the most libraries.
const MOST: usize = 5_000;
const MOST_LIBRARIES: usize = 32;
/// The longest name that is taken, in characters.
const LONGEST: usize = 120;

/// An installed game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledGame {
    /// Its name.
    pub name: String,
    /// How it is known when it runs.
    pub sign: Sign,
}

/// The strings of a line of Steam's format: a key, or a key and its value.
fn strings(line: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut open: Option<String> = None;
    let mut letters = line.chars();
    while let Some(c) = letters.next() {
        match (&mut open, c) {
            (Some(_), '"') => all.extend(open.take()),
            (Some(text), '\\') => text.extend(letters.next().map(|c| match c {
                'n' => '\n',
                't' => '\t',
                other => other,
            })),
            (Some(text), other) => text.push(other),
            (None, '"') => open = Some(String::new()),
            (None, _) => {}
        }
    }
    all
}

/// The values of `key`, wherever it stands: each of the keys that are asked for has one meaning in its file.
fn values(text: &str, key: &str) -> Vec<String> {
    let pairs = text.lines().map(strings);
    let ours = pairs.filter_map(|mut pair| {
        let value = pair.pop()?;
        (pair.len() == 1 && pair.first()?.eq_ignore_ascii_case(key)).then_some(value)
    });
    ours.collect()
}

fn read(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Whether `name` can be shown and kept: one line, a name and not a way to a file.
fn is_plain(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= LONGEST && !name.chars().any(char::is_control)
}

/// What Steam installs beside the games: its own tools have manifests as well.
fn is_tool(name: &str) -> bool {
    let starts = ["Proton ", "Steam Linux Runtime", "Steamworks Common"];
    starts.iter().any(|s| name.starts_with(s))
}

/// The game of one manifest.
fn manifest(text: &str) -> Option<InstalledGame> {
    let first = |key| values(text, key).into_iter().next();
    let number = first("appid")?.parse().ok().filter(|n| *n != 0)?;
    let (name, folder) = (first("name")?, first("installdir")?);
    let plain = is_plain(&name) && is_plain(&folder) && !folder.contains(['/', '\\']);
    (plain && !is_tool(&name)).then_some(InstalledGame {
        name,
        sign: Sign::Steam { number, folder },
    })
}

/// The games in the libraries of the Steam that is in `root`.
fn of_steam(root: &Path) -> Vec<InstalledGame> {
    let list = read(&root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let others = values(&list, "path").into_iter().map(PathBuf::from);
    let others = others.filter(|p| p.is_absolute()).take(MOST_LIBRARIES);
    let mut libraries: Vec<PathBuf> = std::iter::once(root.to_owned()).chain(others).collect();
    libraries.sort();
    libraries.dedup();
    let files = libraries.iter().flat_map(|library| {
        let folder = std::fs::read_dir(library.join("steamapps"));
        folder.into_iter().flatten().flatten()
    });
    let manifests = files.filter(|file| {
        let name = file.file_name();
        let name = name.to_str().unwrap_or_default();
        name.starts_with("appmanifest_") && Path::new(name).extension().is_some_and(|e| e == "acf")
    });
    manifests
        .take(MOST)
        .filter_map(|file| manifest(&read(&file.path())?))
        .collect()
}

/// The games that are installed, those of Steam first, each part by name. It reads many files: not for the UI thread.
///
/// # Errors
/// [`NoList`].
pub fn installed() -> Result<Vec<InstalledGame>, NoList> {
    if crate::running::in_sandbox() {
        return Err(NoList::Sandbox);
    }
    let steam = system::steam().iter().flat_map(|r| of_steam(r)).collect();
    let all = in_order(steam, system::others());
    if all.is_empty() {
        return Err(NoList::Nothing);
    }
    Ok(all)
}

/// Both lists in one, each game once. Steam is reached by several ways on one computer, and makes desktop entries of its own.
fn in_order(mut steam: Vec<InstalledGame>, mut others: Vec<InstalledGame>) -> Vec<InstalledGame> {
    for list in [&mut steam, &mut others] {
        list.sort_by_cached_key(|g| (g.name.to_lowercase(), g.sign.clone()));
    }
    let mut seen = BTreeSet::new();
    let numbers: BTreeSet<u32> = steam.iter().filter_map(|g| number(&g.sign)).collect();
    others.retain(|g| number(&g.sign).is_none_or(|n| !numbers.contains(&n)));
    steam.append(&mut others);
    steam.retain(|g| {
        seen.insert(match &g.sign {
            Sign::Steam { number, .. } => number.to_string(),
            Sign::Program(name) => format!("{name}/"),
        })
    });
    steam
}

fn number(sign: &Sign) -> Option<u32> {
    match sign {
        Sign::Steam { number, .. } => Some(*number),
        Sign::Program(_) => None,
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::path::PathBuf;

    use super::{InstalledGame, is_plain};
    use crate::running::Sign;

    /// Where Steam is: as a package, as a Flatpak, as a Snap.
    pub(super) fn steam() -> Vec<PathBuf> {
        let Some(home) = std::env::home_dir() else {
            return Vec::new();
        };
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        let data = data.filter(|p| p.is_absolute()).map(|p| p.join("Steam"));
        let usual = [
            ".steam/steam",
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            "snap/steam/common/.local/share/Steam",
        ];
        let usual = usual.iter().map(|p| home.join(p));
        let mut all: Vec<PathBuf> = usual
            .chain(data)
            .filter_map(|p| p.canonicalize().ok())
            .collect();
        all.sort();
        all.dedup();
        all
    }

    /// Programs that are in the menu as games and only start others.
    const STARTERS: [&str; 12] = [
        "steam",
        "steam-runtime",
        "steam-native",
        "lutris",
        "heroic",
        "bottles",
        "bottles-cli",
        "itch",
        "minigalaxy",
        "gamehub",
        "cartridges",
        "retroarch",
    ];

    pub(super) fn others() -> Vec<InstalledGame> {
        let all = crate::programs::games().into_iter();
        all.filter_map(|(name, command)| {
            let sign = sign(&command)?;
            is_plain(&name).then_some(InstalledGame { name, sign })
        })
        .collect()
    }

    /// What will run when the command of an entry is started.
    pub(super) fn sign(command: &[String]) -> Option<Sign> {
        // `env NAME=value program` starts the program.
        let mut words = command.iter().map(String::as_str);
        let mut program = words.next()?;
        if last_part(program) == "env" {
            program = words.find(|w| !w.contains('=') && !w.starts_with('-'))?;
        }
        let name = last_part(program);
        if let Some(number) = words
            .clone()
            .find_map(|w| w.strip_prefix("steam://rungameid/"))
        {
            // Without its folder it is known on Linux alone, and only there entries like this are read.
            let number = number.parse().ok().filter(|n| *n != 0)?;
            return Some(Sign::Steam {
                number,
                folder: number.to_string(),
            });
        }
        let name = if name == "flatpak" {
            last_part(words.find_map(|w| w.strip_prefix("--command="))?)
        } else {
            name
        };
        let starts = STARTERS.contains(&name) || name.starts_with("heroic");
        (is_plain(name) && !starts).then(|| Sign::Program(name.to_owned()))
    }

    fn last_part(path: &str) -> &str {
        path.rsplit('/').next().unwrap_or(path)
    }
}

#[cfg(windows)]
mod system {
    use std::path::PathBuf;

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use super::InstalledGame;

    pub(super) fn steam() -> Vec<PathBuf> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam");
        let path = key.and_then(|k| k.get_value::<String, _>("SteamPath"));
        let path = path.ok().map(PathBuf::from);
        path.filter(|p| p.is_absolute()).into_iter().collect()
    }

    pub(super) fn others() -> Vec<InstalledGame> {
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::path::PathBuf;

    use super::{InstalledGame, says_game};
    use crate::running::Sign;

    pub(super) fn steam() -> Vec<PathBuf> {
        let home = std::env::home_dir();
        let steam = home.map(|h| h.join("Library/Application Support/Steam"));
        steam.into_iter().collect()
    }

    pub(super) fn others() -> Vec<InstalledGame> {
        let apps = crate::programs::apps().into_iter();
        apps.filter(|(_, path)| says_game(&path.join("Contents/Info.plist")))
            .map(|(name, _)| InstalledGame {
                sign: Sign::Program(name.clone()),
                name,
            })
            .collect()
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod system {
    pub(super) fn steam() -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    pub(super) fn others() -> Vec<super::InstalledGame> {
        Vec::new()
    }
}

/// Whether an app's `Info.plist` has a category of games. Text and binary property lists both hold it as plain letters:
/// `public.app-category.games`, or a kind of it, as in `public.app-category.puzzle-games`.
#[cfg(any(target_os = "macos", test))]
fn says_game(plist: &Path) -> bool {
    const START: &[u8] = b"public.app-category.";
    let mut bytes = Vec::new();
    let Ok(file) = std::fs::File::open(plist) else {
        return false;
    };
    if file.take(MAX_BYTES).read_to_end(&mut bytes).is_err() {
        return false;
    }
    let mut starts = bytes.windows(START.len()).enumerate();
    starts.any(|(at, window)| {
        let rest = bytes
            .get(at.saturating_add(START.len())..)
            .unwrap_or_default();
        let kind = rest.split(|b| !b.is_ascii_lowercase() && *b != b'-').next();
        // A binary list has the next object's mark behind it, which can be a letter: so only the start of "games" is asked.
        let kind = kind.unwrap_or_default();
        window == START && kind.windows(5).any(|w| w == b"games")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Written by hand after the format; the names and numbers of the games are public.
    const PORTAL: &str = "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"universe\"\t\t\"1\"\n\t\"name\"\t\t\"Portal 2\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Portal 2\"\n\t\"UserConfig\"\n\t{\n\t\t\"language\"\t\t\"english\"\n\t}\n}\n";

    fn steam(number: u32, name: &str) -> InstalledGame {
        InstalledGame {
            name: name.to_owned(),
            sign: Sign::Steam {
                number,
                folder: name.to_owned(),
            },
        }
    }

    #[test]
    fn a_manifest_says_the_game_and_its_number() {
        assert_eq!(manifest(PORTAL), Some(steam(620, "Portal 2")));
        let tool = PORTAL.replace("\"name\"\t\t\"Portal 2\"", "\"name\"\t\t\"Proton 9.0\"");
        assert_eq!(manifest(&tool), None);
        let away = PORTAL.replace(
            "\"installdir\"\t\t\"Portal 2\"",
            "\"installdir\"\t\t\"../x\"",
        );
        assert_eq!(manifest(&away), None);
        for bad in ["", "\"appid\" \"x\"", "\"appid", "{}{}{", "\"appid\" \"0\""] {
            assert_eq!(manifest(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_name_with_marks_is_read_as_it_is() {
        assert_eq!(strings(r#"  "a"  "x \"y\" \\ z" "#), ["a", r#"x "y" \ z"#]);
        assert_eq!(strings(r#""open "#), [""; 0]);
    }

    #[test]
    fn every_library_is_looked_through() {
        let tmp = tempfile::tempdir().unwrap();
        let (root, other) = (tmp.path().join("root"), tmp.path().join("other"));
        for library in [&root, &other] {
            std::fs::create_dir_all(library.join("steamapps")).unwrap();
        }
        let write = |path: PathBuf, text: &str| std::fs::write(path, text).unwrap();
        let list = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t{root:?}\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t{other:?}\n\t}}\n}}\n"
        );
        write(root.join("steamapps/libraryfolders.vdf"), &list);
        write(root.join("steamapps/appmanifest_620.acf"), PORTAL);
        let hades = PORTAL
            .replace("620", "1145360")
            .replace("Portal 2", "Hades");
        write(other.join("steamapps/appmanifest_1145360.acf"), &hades);
        write(other.join("steamapps/appmanifest_1.acf.tmp"), PORTAL);
        let found = in_order(of_steam(&root), Vec::new());
        assert_eq!(found, [steam(1_145_360, "Hades"), steam(620, "Portal 2")]);
        assert_eq!(of_steam(&tmp.path().join("none")), []);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_desktop_entry_says_what_will_run() {
        let sign = |command: &str| {
            let words: Vec<String> = command.split(' ').map(str::to_owned).collect();
            system::sign(&words)
        };
        let program = |name: &str| Some(Sign::Program(name.to_owned()));
        assert_eq!(
            sign("/usr/games/supertuxkart --fullscreen"),
            program("supertuxkart")
        );
        assert_eq!(sign("env SDL_VIDEODRIVER=x11 0ad"), program("0ad"));
        assert_eq!(
            sign("/usr/bin/flatpak run --branch=stable --command=openttd org.openttd.OpenTTD"),
            program("openttd")
        );
        assert_eq!(sign("/usr/bin/flatpak run org.openttd.OpenTTD"), None);
        assert_eq!(sign("lutris lutris:rungame/quake"), None);
        assert_eq!(sign("/usr/bin/steam"), None);
        let number = sign("steam steam://rungameid/620").and_then(|s| number(&s));
        assert_eq!(number, Some(620));
    }

    #[test]
    fn a_game_is_listed_once() {
        let entry = InstalledGame {
            name: "Portal".to_owned(),
            sign: Sign::Steam {
                number: 620,
                folder: "620".to_owned(),
            },
        };
        let kart = InstalledGame {
            name: "Kart".to_owned(),
            sign: Sign::Program("kart".to_owned()),
        };
        let all = in_order(
            vec![steam(620, "Portal 2"), steam(620, "Portal 2")],
            vec![kart.clone(), entry, kart.clone()],
        );
        assert_eq!(all, [steam(620, "Portal 2"), kart]);
    }

    #[test]
    fn an_app_of_a_mac_says_that_it_is_a_game() {
        let tmp = tempfile::tempdir().unwrap();
        let plist = tmp.path().join("Info.plist");
        let says = |bytes: &[u8]| {
            std::fs::write(&plist, bytes).unwrap();
            says_game(&plist)
        };
        assert!(says(b"<string>public.app-category.games</string>"));
        assert!(says(
            b"bplist00\x5f\x10\x1fpublic.app-category.puzzle-games\x54x"
        ));
        assert!(!says(
            b"<string>public.app-category.utilities</string><string>games</string>"
        ));
        assert!(!says(b""));
        assert!(!says_game(&tmp.path().join("none")));
    }
}
