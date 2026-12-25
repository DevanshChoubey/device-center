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
    // Absolute on every system the tests run on (`/c` is not absolute on Windows).
    let root = std::env::temp_dir();
    let (c, h) = (root.join("c"), root.join("h"));
    let (c, h) = (c.to_str().unwrap(), h.to_str().unwrap());
    assert_eq!(dir(Some(c), Some(h)), Some(Path::new(c).join("autostart")));
    assert_eq!(
        dir(None, Some(h)),
        Some(Path::new(h).join(".config").join("autostart"))
    );
    assert_eq!(
        dir(Some("rel"), Some(h)),
        Some(Path::new(h).join(".config").join("autostart"))
    );
    assert_eq!(dir(Some(""), None), None);
    assert_eq!(dir(None, Some("rel")), None);
}

// ---- macOS: LaunchAgent ----

fn agent(dir: &Path) -> LaunchAgent {
    LaunchAgent::new(
        dir.join("LaunchAgents"),
        PathBuf::from("/Applications/Device Center.app/Contents/MacOS/device-center"),
    )
}

#[test]
fn a_launch_agent_turns_on_and_off_and_reads_back() {
    let tmp = tempfile::tempdir().unwrap();
    let login = agent(tmp.path());
    assert_eq!(login.read(), Ok(LoginState::Off));
    login.set(true).unwrap();
    assert_eq!(login.read(), Ok(LoginState::On));
    let file = tmp
        .path()
        .join("LaunchAgents")
        .join(format!("{LAUNCH_AGENT_LABEL}.plist"));
    let text = std::fs::read_to_string(&file).unwrap();
    // derived-doc: launchd.plist(5) (Label, ProgramArguments, RunAtLoad), macOS man page,
    // 2026-12-05: the program and the tray argument, one string each, so the space needs no
    // quoting.
    assert!(text.contains(
        "<string>/Applications/Device Center.app/Contents/MacOS/device-center</string>\n\t\t<string>--tray</string>"
    ));
    assert!(text.contains("<key>RunAtLoad</key>\n\t<true/>"));
    assert!(text.contains(&format!("<string>{LAUNCH_AGENT_LABEL}</string>")));
    login.set(false).unwrap();
    assert_eq!(login.read(), Ok(LoginState::Off));
    assert!(!file.exists());
    // Off twice is no error.
    login.set(false).unwrap();
}

#[test]
fn a_disabled_launch_agent_is_blocked_and_left_alone() {
    // derived-doc: launchd.plist(5), "Disabled <boolean>": launchd does not load a job whose
    // Disabled key is true.
    let tmp = tempfile::tempdir().unwrap();
    let login = agent(tmp.path());
    let dir = tmp.path().join("LaunchAgents");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{LAUNCH_AGENT_LABEL}.plist"));
    let text = "<plist><dict><key>Disabled</key>\n  <true/></dict></plist>";
    std::fs::write(&file, text).unwrap();
    assert_eq!(login.read(), Ok(LoginState::Blocked));
    assert_eq!(login.set(false), Err(DesktopError::Blocked));
    assert_eq!(login.set(true), Err(DesktopError::Blocked));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    std::fs::write(&file, "<key>Disabled</key><false/>").unwrap();
    assert_eq!(login.read(), Ok(LoginState::On));
}

#[test]
fn a_launch_agent_escapes_the_path_as_xml() {
    let login = LaunchAgent::new(PathBuf::from("x"), PathBuf::from("/A&B/<c>"));
    assert!(
        login
            .plist()
            .unwrap()
            .contains("<string>/A&amp;B/&lt;c&gt;</string>")
    );
}

#[test]
fn the_launch_agents_folder_is_under_an_absolute_home() {
    let home = std::env::temp_dir();
    assert_eq!(
        launch_agents_dir(Some(home.as_os_str())),
        Some(home.join("Library").join("LaunchAgents"))
    );
    assert_eq!(launch_agents_dir(Some(OsStr::new("rel"))), None);
    assert_eq!(launch_agents_dir(None), None);
}

// ---- Windows: the Run key ----

#[derive(Default, Clone)]
struct FakeRunKey(std::sync::Arc<std::sync::Mutex<Option<String>>>);

impl RunKey for FakeRunKey {
    fn get(&self) -> Result<Option<String>, DesktopError> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn put(&self, command: &str) -> Result<(), DesktopError> {
        *self.0.lock().unwrap() = Some(command.to_owned());
        Ok(())
    }

    fn delete(&self) -> Result<(), DesktopError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[test]
fn the_run_key_value_turns_on_and_off_and_reads_back() {
    let key = FakeRunKey::default();
    let program = PathBuf::from(r"C:\Program Files\Device Center\device-center.exe");
    let login = RunKeyLogin::new(key.clone(), program);
    assert_eq!(login.read(), Ok(LoginState::Off));
    login.set(true).unwrap();
    assert_eq!(login.read(), Ok(LoginState::On));
    // derived-doc: "Run and RunOnce Registry Keys" (Microsoft Learn, 2026-12-05): the value is a
    // command line; a path with spaces is quoted.
    assert_eq!(
        key.get().unwrap().as_deref(),
        Some(r#""C:\Program Files\Device Center\device-center.exe" --tray"#)
    );
    login.set(false).unwrap();
    assert_eq!(login.read(), Ok(LoginState::Off));
}

#[test]
fn a_program_path_that_cannot_be_quoted_is_refused_and_nothing_is_written() {
    let key = FakeRunKey::default();
    let login = RunKeyLogin::new(key.clone(), PathBuf::from("C:\\a\"b.exe"));
    assert!(matches!(login.set(true), Err(DesktopError::Io(_))));
    assert_eq!(key.get(), Ok(None));
    assert!(run_command(Path::new("C:\\x\nb")).is_err());
}

#[test]
fn each_system_picks_its_own_way_and_needs_the_program() {
    let tmp = tempfile::tempdir().unwrap();
    let env = LoginEnv {
        program: None,
        xdg_config_home: Some(tmp.path().as_os_str().to_owned()),
        home: Some(tmp.path().as_os_str().to_owned()),
        sandboxed: false,
    };
    assert!(for_this_system(&env).is_none());
    // Building one reads and writes nothing.
    let env = LoginEnv {
        program: Some(PathBuf::from("dc")),
        ..env
    };
    assert!(for_this_system(&env).is_some());
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
}

#[test]
fn a_sandbox_has_no_way_to_open_at_login() {
    // Even with an entry left in the sandbox's own folder, which would read back On.
    let tmp = tempfile::tempdir().unwrap();
    item(tmp.path()).set(true).unwrap();
    let env = LoginEnv {
        program: Some(PathBuf::from("/app/bin/device-center")),
        xdg_config_home: Some(tmp.path().as_os_str().to_owned()),
        home: Some(tmp.path().as_os_str().to_owned()),
        sandboxed: true,
    };
    assert!(for_this_system(&env).is_none());
}

#[test]
fn an_app_package_has_no_way_to_open_at_login() {
    // Its `Run` key is a private copy, which would read back On and which Windows never runs.
    let tmp = tempfile::tempdir().unwrap();
    let env = LoginEnv {
        program: Some(tmp.path().join("device-center.exe")),
        xdg_config_home: Some(tmp.path().as_os_str().to_owned()),
        home: Some(tmp.path().as_os_str().to_owned()),
        sandboxed: false,
    };
    assert!(for_this_system(&env).is_some());
    std::fs::write(tmp.path().join("AppxManifest.xml"), "<Package/>").unwrap();
    assert!(for_this_system(&env).is_none());
}
