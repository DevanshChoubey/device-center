//! Linux: the person's own processes in `/proc`.

use std::fs::{self, File};
use std::io::Read as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use super::Seen;

/// What Steam's process of a running game is called.
const REAPER: &str = "reaper";
/// How much of its command line is read: the number is among the first words.
const HEAD: u64 = 256;

/// Shows every process of the person to `each`. Whether the system lets itself be asked.
pub(super) fn look(_: bool, each: &mut dyn FnMut(&Seen<'_>)) -> bool {
    look_in(Path::new("/proc"), each)
}

fn look_in(proc: &Path, each: &mut dyn FnMut(&Seen<'_>)) -> bool {
    let (Ok(all), Ok(me)) = (fs::read_dir(proc), fs::metadata(proc.join("self"))) else {
        return false;
    };
    let mut name = Vec::with_capacity(32);
    for process in all.flatten() {
        let number = process.file_name();
        if !number.as_encoded_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        let folder = process.path();
        // It can end at any moment: then it is not there.
        if fs::metadata(&folder)
            .ok()
            .is_none_or(|m| m.uid() != me.uid())
        {
            continue;
        }
        name.clear();
        let Ok(file) = File::open(folder.join("comm")) else {
            continue;
        };
        if file.take(64).read_to_end(&mut name).is_err() {
            continue;
        }
        let name = String::from_utf8_lossy(name.trim_ascii_end());
        let steam = (name == REAPER).then(|| game_of(&folder)).flatten();
        each(&Seen {
            name: &name,
            steam,
            path: None,
        });
    }
    true
}

/// The number of the game that this process of Steam runs. Nothing else of its command line is kept.
fn game_of(folder: &Path) -> Option<u32> {
    let mut line = Vec::new();
    let file = File::open(folder.join("cmdline")).ok()?;
    file.take(HEAD).read_to_end(&mut line).ok()?;
    number(&line)
}

/// The number in `reaper SteamLaunch AppId=<number> -- ...`, whose words end with a 0 each.
fn number(line: &[u8]) -> Option<u32> {
    let words = line.split(|b| *b == 0).skip(1);
    let mut words = words.take_while(|w| *w != b"--");
    words.find(|w| *w == b"SteamLaunch")?;
    let digits = words.find_map(|w| w.strip_prefix(b"AppId="))?;
    let number = std::str::from_utf8(digits).ok()?.parse().ok()?;
    (number != 0).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: ValveSoftware/gamescope 7b1e43e0, `tests/test_process.cpp` L183-L213.
    #[test]
    fn the_number_is_read_as_valve_reads_it() {
        let line = |words: &[&str]| format!("reaper\0{}\0", words.join("\0")).into_bytes();
        assert_eq!(
            number(&line(&["SteamLaunch", "AppId=42", "--", "game"])),
            Some(42)
        );
        for bad in [
            &["AppId=42", "SteamLaunch", "--", "game"][..],
            &["AppId=42", "--", "game"],
            &["SteamLaunch", "--", "AppId=42", "game"],
            &["SteamLaunch", "AppId=0", "--", "game"],
            &["SteamLaunch", "AppId=foobar", "--", "game"],
            &["SteamLaunch", "AppId=99999999999", "--"],
            &[],
        ] {
            assert_eq!(number(&line(bad)), None, "{bad:?}");
        }
        assert_eq!(number(b""), None);
    }

    fn process(proc: &Path, number: &str, name: &str, line: &str) {
        let folder = proc.join(number);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("comm"), format!("{name}\n")).unwrap();
        fs::write(folder.join("cmdline"), line).unwrap();
    }

    #[test]
    fn processes_are_read_by_name_and_only_steams_own_by_its_line() {
        let tmp = tempfile::tempdir().unwrap();
        let proc = tmp.path();
        fs::create_dir_all(proc.join("self")).unwrap();
        process(proc, "10", "quake", "quake\0AppId=1\0");
        process(
            proc,
            "11",
            "reaper",
            "reaper\0SteamLaunch\0AppId=620\0--\0x\0",
        );
        // Another program that looks like it.
        process(
            proc,
            "12",
            "steamwebhelper",
            "reaper\0SteamLaunch\0AppId=5\0--\0",
        );
        process(proc, "sys", "no", "");
        // One that has just ended.
        fs::create_dir_all(proc.join("13")).unwrap();
        let mut all = Vec::new();
        assert!(look_in(proc, &mut |s| all.push((s.name.to_owned(), s.steam))));
        all.sort();
        let wanted = [
            ("quake", None),
            ("reaper", Some(620)),
            ("steamwebhelper", None),
        ];
        let wanted = wanted.map(|(name, steam)| (name.to_owned(), steam));
        assert_eq!(all, wanted);
        assert!(!look_in(&proc.join("none"), &mut |_| {}));
    }

    #[test]
    fn this_test_itself_is_found() {
        let mut found = 0;
        assert!(look(false, &mut |_| found += 1));
        assert!(found > 0);
    }
}
