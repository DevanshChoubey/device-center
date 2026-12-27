//! One desktop entry of Linux: its name in the person's language, whether the menu shows it, and the command it says.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::open::is_there;

/// The largest entry that is read.
const MAX_BYTES: u64 = 256 * 1024;

/// What an entry is read for: the desktop, and the language.
pub(super) struct Here {
    desktops: Vec<String>,
    /// The ends of a key in this language, the best one first.
    languages: Vec<String>,
}

impl Here {
    pub(super) fn now() -> Self {
        let var = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
        let mut names = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter();
        let language = names.find_map(var).unwrap_or_default();
        Self::of(&var("XDG_CURRENT_DESKTOP").unwrap_or_default(), &language)
    }

    /// `desktop` is a list with colons, `language` is `lang_COUNTRY.ENCODING@MODIFIER`.
    pub(super) fn of(desktop: &str, language: &str) -> Self {
        let (rest, modifier) = match language.split_once('@') {
            Some((rest, modifier)) => (rest, format!("@{modifier}")),
            None => (language, String::new()),
        };
        let place = rest.split('.').next().unwrap_or_default();
        let lang = place.split('_').next().unwrap_or_default();
        let mut languages = Vec::new();
        for one in [
            format!("{place}{modifier}"),
            place.to_owned(),
            format!("{lang}{modifier}"),
            lang.to_owned(),
        ] {
            if !one.is_empty() && !languages.contains(&one) {
                languages.push(one);
            }
        }
        let desktops = desktop.split(':').filter(|d| !d.is_empty());
        Self {
            desktops: desktops.map(str::to_owned).collect(),
            languages,
        }
    }

    fn is_in(&self, list: &str) -> bool {
        list.split(';')
            .any(|d| self.desktops.iter().any(|h| h == d))
    }
}

/// The keys of the group `Desktop Entry`, as they are written.
pub(super) struct Entry(BTreeMap<String, String>);

/// Reads an entry.
pub(super) fn read(path: &Path) -> Option<Entry> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    Some(Entry::parse(&String::from_utf8(bytes).ok()?))
}

/// `\s`, `\n`, `\t`, `\r` and `\\` in a value.
fn plain(value: &str) -> String {
    let mut out = String::new();
    let mut letters = value.chars();
    while let Some(c) = letters.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match letters.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') | None => out.push('\\'),
            Some(other) => out.extend(['\\', other]),
        }
    }
    out
}

/// The words of a command. A part in double quotes is one word, in which a backslash stands before `"`, `` ` ``, `$` and `\`.
fn words(command: &str) -> Option<Vec<String>> {
    let mut all = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut letters = command.chars();
    while let Some(c) = letters.next() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' if quoted => word.get_or_insert_default().push(letters.next()?),
            ' ' | '\t' if !quoted => all.extend(word.take()),
            other => word.get_or_insert_default().push(other),
        }
    }
    all.extend(word);
    (!quoted).then_some(all)
}

impl Entry {
    fn parse(text: &str) -> Self {
        let mut keys = BTreeMap::new();
        let mut ours = false;
        for line in text.lines() {
            if line.starts_with('[') {
                ours = line.trim_end() == "[Desktop Entry]";
            } else if let Some((key, value)) = line.split_once('=')
                && ours
                && !line.starts_with('#')
            {
                keys.insert(key.trim_end().to_owned(), value.trim().to_owned());
            }
        }
        Self(keys)
    }

    fn get(&self, key: &str) -> Option<String> {
        let value = self.0.get(key)?;
        (!value.is_empty()).then(|| plain(value))
    }

    fn is(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(|v| v == "true")
    }

    fn name(&self, here: &Here) -> Option<String> {
        let mut own = here.languages.iter();
        own.find_map(|l| self.get(&format!("Name[{l}]")))
            .or_else(|| self.get("Name"))
    }

    /// Its name, when the menu of this desktop shows it and it can be started from here.
    pub(super) fn listed(&self, here: &Here) -> Option<String> {
        let kind = self.0.get("Type").is_some_and(|t| t == "Application");
        let hidden = self.is("Hidden") || self.is("NoDisplay") || self.is("Terminal");
        let only = self.0.get("OnlyShowIn").is_none_or(|list| here.is_in(list));
        let not = self.0.get("NotShowIn").is_some_and(|list| here.is_in(list));
        let there = self.get("TryExec").is_none_or(|program| is_there(&program));
        let command = self.0.contains_key("Exec");
        let shown = kind && !hidden && only && !not && there && command;
        self.name(here).filter(|_| shown)
    }

    /// Whether the menu has it among the games.
    pub(super) fn is_game(&self) -> bool {
        let list = self.0.get("Categories").map_or("", String::as_str);
        list.split(';').any(|c| c == "Game")
    }

    /// The folder it wants to be started in.
    pub(super) fn folder(&self) -> Option<PathBuf> {
        let folder = PathBuf::from(self.get("Path")?);
        folder.is_dir().then_some(folder)
    }

    /// The program and its arguments, without a file to open. `path` is where the entry is.
    pub(super) fn command(&self, path: &Path, here: &Here) -> Option<Vec<String>> {
        let mut all = Vec::new();
        for word in words(&self.get("Exec")?)? {
            if word == "%i" {
                all.extend(
                    self.get("Icon")
                        .into_iter()
                        .flat_map(|i| ["--icon".to_owned(), i]),
                );
                continue;
            }
            let mut out = String::new();
            let mut letters = word.chars();
            while let Some(c) = letters.next() {
                if c != '%' {
                    out.push(c);
                    continue;
                }
                match letters.next()? {
                    '%' => out.push('%'),
                    'c' => out.push_str(&self.name(here)?),
                    'k' => out.push_str(path.to_str()?),
                    // A file or address to open, of which there is none, and codes that are no longer used.
                    'f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm' => {}
                    // The specification: a command with another code is not valid and must not be used.
                    _ => return None,
                }
            }
            // A word that was only such a code is no argument.
            if !out.is_empty() || !word.starts_with('%') {
                all.push(out);
            }
        }
        (!all.first()?.is_empty()).then_some(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> Entry {
        Entry::parse(&format!(
            "[Desktop Entry]\nType=Application\nName=Files\n{text}"
        ))
    }

    fn command(exec: &str) -> Option<Vec<String>> {
        let here = Here::of("GNOME", "C");
        entry(&format!("Icon=folder\nExec={exec}")).command(Path::new("/x/a.desktop"), &here)
    }

    // derived-doc: the head of `programs.rs`, "The Exec key".
    #[test]
    fn a_command_is_split_as_the_specification_says() {
        for (exec, wanted) in [
            (
                "nautilus --new-window %U",
                &["nautilus", "--new-window"][..],
            ),
            ("a \"b c\" d", &["a", "b c", "d"]),
            // A backslash is written twice: once for the value, once for the quotes.
            (r#"a "x\\"y \\$z \\\\ \\`""#, &["a", "x\"y $z \\ `"]),
            ("a %% 50%% \"\"", &["a", "%", "50%", ""]),
            (
                "a %i %c %k",
                &["a", "--icon", "folder", "Files", "/x/a.desktop"],
            ),
            // No shell reads it, so these are only letters.
            (
                "a ; rm $HOME `x` | b",
                &["a", ";", "rm", "$HOME", "`x`", "|", "b"],
            ),
            ("a --file=%f", &["a", "--file="]),
        ] {
            assert_eq!(command(exec).unwrap(), wanted, "{exec}");
        }
        for bad in ["", "%U", "a \"b", "a %z", "a %"] {
            assert_eq!(command(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_what_the_menu_of_this_desktop_shows_is_listed() {
        let here = Here::of("ubuntu:GNOME", "C");
        let listed = |more: &str| entry(&format!("Exec=sh\n{more}")).listed(&here).is_some();
        for yes in [
            "",
            "OnlyShowIn=GNOME;Unity;",
            "NotShowIn=KDE;",
            "TryExec=sh",
            "NoDisplay=false",
        ] {
            assert!(listed(yes), "{yes}");
        }
        for no in [
            "NoDisplay=true",
            "Hidden=true",
            "Terminal=true",
            "OnlyShowIn=KDE;XFCE;",
            "NotShowIn=GNOME;",
            "TryExec=no-such-program-of-device-center",
        ] {
            assert!(!listed(no), "{no}");
        }
        assert!(entry("").listed(&here).is_none(), "it has no command");
        assert!(
            Entry::parse("[Desktop Entry]\nType=Link\nName=a\nExec=sh")
                .listed(&here)
                .is_none()
        );
    }

    #[test]
    fn the_name_is_in_the_language_of_the_person() {
        let e = entry(
            "Name[de]=Dateien\nName[pt_BR]=Arquivos\nName[sr@latin]=Datoteke\nExec=sh\n[Other]\nName[de]=Nein",
        );
        for (language, name) in [
            ("de_DE.UTF-8", "Dateien"),
            ("pt_BR.UTF-8", "Arquivos"),
            ("pt_PT.UTF-8", "Files"),
            ("sr_RS.UTF-8@latin", "Datoteke"),
            ("C.UTF-8", "Files"),
            ("", "Files"),
        ] {
            assert_eq!(
                e.listed(&Here::of("GNOME", language)).unwrap(),
                name,
                "{language}"
            );
        }
    }
}
