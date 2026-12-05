use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::*;

fn item(dir: &Path) -> XdgAutostart {
    XdgAutostart::new(
        dir.join("autostart"),
        PathBuf::from("/usr/bin/device-center"),
    )
}

#[test]
fn no_file_is_off() {
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(item(tmp.path()).read(), Ok(LoginState::Off));
}

#[test]
fn turning_on_writes_an_entry_that_reads_back_on_and_starts_in_the_tray() {
    let tmp = tempfile::tempdir().unwrap();
    let login = item(tmp.path());
    login.set(true).unwrap();
    assert_eq!(login.read(), Ok(LoginState::On));
    let text = std::fs::read_to_string(tmp.path().join("autostart").join(AUTOSTART_FILE)).unwrap();
    assert!(text.starts_with("[Desktop Entry]\n"), "{text}");
    assert!(
        text.contains("\nExec=/usr/bin/device-center --tray\n"),
        "{text}"
    );
    assert!(text.contains("\nType=Application\n"), "{text}");
    // No half-written file is left beside it.
    let names: Vec<_> = std::fs::read_dir(tmp.path().join("autostart"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, [OsStr::new(AUTOSTART_FILE)]);
}

#[test]
fn turning_off_removes_it_and_turning_off_twice_is_no_error() {
    let tmp = tempfile::tempdir().unwrap();
    let login = item(tmp.path());
    login.set(true).unwrap();
    login.set(false).unwrap();
    assert_eq!(login.read(), Ok(LoginState::Off));
    login.set(false).unwrap();
    assert_eq!(login.read(), Ok(LoginState::Off));
}

#[test]
fn an_entry_the_system_turned_off_is_blocked_and_is_left_alone() {
    // derived-doc: XDG Autostart spec 0.5, "Hidden" (https://specifications.freedesktop.org/
    // autostart-spec/latest/, 2026-12-05), and GNOME's X-GNOME-Autostart-enabled=false.
    for key in ["Hidden=true", "X-GNOME-Autostart-enabled=false"] {
        let tmp = tempfile::tempdir().unwrap();
        let login = item(tmp.path());
        login.set(true).unwrap();
        let path = tmp.path().join("autostart").join(AUTOSTART_FILE);
        let text = format!("{}{key}\n", std::fs::read_to_string(&path).unwrap())
            .replace("X-GNOME-Autostart-enabled=true\n", "");
        std::fs::write(&path, &text).unwrap();
        assert_eq!(login.read(), Ok(LoginState::Blocked), "{key}");
        assert_eq!(login.set(true), Err(DesktopError::Blocked), "{key}");
        assert_eq!(login.set(false), Err(DesktopError::Blocked), "{key}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{key}");
    }
}

#[test]
fn keys_outside_the_desktop_entry_group_do_not_count() {
    let text = "[Desktop Entry]\nExec=x\n[Desktop Action off]\nHidden=true\n";
    assert_eq!(state_of(text), LoginState::On);
    let text = "[Desktop Entry]\nHidden = true\n";
    assert_eq!(state_of(text), LoginState::Blocked);
    let text = "[Desktop Entry]\nHidden=false\nX-GNOME-Autostart-enabled=true\n";
    assert_eq!(state_of(text), LoginState::On);
}

#[test]
fn a_program_path_with_reserved_characters_is_quoted_and_escaped() {
    // derived-doc: Desktop Entry spec 1.5, "The Exec key" (https://specifications.freedesktop.org/
    // desktop-entry-spec/latest/exec-variables.html, 2026-12-05): quote an argument with a
    // reserved character; inside quotes, backslash before `"`, `` ` ``, `$` and `\`; then the
    // string value's own escape doubles every backslash; a literal `%` is `%%`.
    let cases = [
        (
            "/opt/Device Center/device-center",
            "\"/opt/Device Center/device-center\"",
        ),
        ("/home/a/$bin/dc", "\"/home/a/\\\\$bin/dc\""),
        ("/x/a\"b", "\"/x/a\\\\\"b\""),
        ("/x/a\\b", "\"/x/a\\\\\\\\b\""),
        ("/x/100%/dc", "/x/100%%/dc"),
        ("/usr/bin/device-center", "/usr/bin/device-center"),
    ];
    for (path, exec) in cases {
        assert_eq!(exec_arg(Path::new(path)).as_deref(), Ok(exec), "{path}");
    }
}

#[test]
fn a_program_path_with_a_line_break_is_refused_and_nothing_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let login = XdgAutostart::new(tmp.path().join("autostart"), PathBuf::from("/x/a\nb"));
    assert!(matches!(login.set(true), Err(DesktopError::Io(_))));
    assert_eq!(login.read(), Ok(LoginState::Off));
}

#[test]
fn the_folder_follows_xdg_config_home_then_home_and_ignores_relative_values() {
    let dir =
        |c: Option<&str>, h: Option<&str>| autostart_dir(c.map(OsStr::new), h.map(OsStr::new));
    assert_eq!(
        dir(Some("/c"), Some("/h")),
        Some(PathBuf::from("/c/autostart"))
    );
    assert_eq!(
        dir(None, Some("/h")),
        Some(PathBuf::from("/h/.config/autostart"))
    );
    assert_eq!(
        dir(Some("rel"), Some("/h")),
        Some(PathBuf::from("/h/.config/autostart"))
    );
    assert_eq!(dir(Some(""), None), None);
    assert_eq!(dir(None, Some("rel")), None);
}
