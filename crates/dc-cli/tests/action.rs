//! `dcx action`, end to end, in a folder of its own. Nothing is typed, and the one program that is started is `touch`.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::path::Path;
use std::process::{Command, Output, Stdio};

struct Env(tempfile::TempDir);

impl Env {
    /// With this file as the app keeps it.
    fn with(actions: &str) -> Self {
        let env = Self(tempfile::tempdir().unwrap());
        let dir = env.0.path().join("data/device-center");
        // macOS has its folder elsewhere under the home folder.
        let mac = env
            .0
            .path()
            .join("Library/Application Support/device-center");
        for dir in [dir, mac] {
            std::fs::create_dir_all(&dir).unwrap();
            let text = format!(
                r#"{{"format":"device-center-actions-of-this-computer","version":1,"actions":[{actions}]}}"#
            );
            std::fs::write(dir.join("actions.json"), text).unwrap();
        }
        env
    }

    fn path(&self, name: &str) -> String {
        self.0.path().join(name).to_str().unwrap().to_owned()
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dcx"))
            .env("XDG_DATA_HOME", self.0.path().join("data"))
            .env("XDG_RUNTIME_DIR", self.0.path())
            .env("HOME", self.0.path())
            // No desktop: nothing can be asked of one.
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .stdin(Stdio::null())
            .args(args)
            .output()
            .unwrap()
    }
}

fn text(o: &Output) -> String {
    let mut all = String::from_utf8(o.stdout.clone()).unwrap();
    all.push_str(&String::from_utf8(o.stderr.clone()).unwrap());
    all
}

const SECRET: &str =
    r#"{"name":"Sign-off","on":true,"key":"f16","does":{"text":"hunter2\nPriya"}}"#;

#[test]
fn a_list_and_the_debug_log_never_have_a_text() {
    let env = Env::with(SECRET);
    for args in [
        &["action", "list"][..],
        &["--json", "action", "list"],
        &["--log", "trace", "action", "run", "Sign-off"],
    ] {
        let out = text(&env.run(args));
        assert!(!out.contains("hunter2"), "{out}");
    }
    let out = env.run(&["--json", "action", "list"]);
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let expected = serde_json::json!({ "format": 1, "actions": [
        { "name": "Sign-off", "on": true, "key": "f16", "does": "text", "letters": 13 } ] });
    assert_eq!(value, expected);
    // Asked for by name, it is there.
    assert!(text(&env.run(&["action", "show", "Sign-off"])).contains("hunter2"));
}

#[test]
fn a_program_is_started_with_its_arguments_as_they_are() {
    let env = Env::with("");
    let made = env.path("a; touch b $(touch c)");
    let action = format!(
        r#"{{"name":"Make","on":true,"does":{{"program":{{"program":"touch","args":["{made}"]}}}}}}"#
    );
    let env2 = Env::with(&action);
    let out = env2.run(&["--json", "action", "run", "Make"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["result"], "started");
    // Two minutes at most: it is a program of its own, and only a hang takes so long.
    for _ in 0..6_000 {
        if Path::new(&made).exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(Path::new(&made).exists());
    assert!(!Path::new(&env.path("b")).exists() && !Path::new(&env.path("c")).exists());
}

#[test]
fn one_that_is_off_is_not_done() {
    let env = Env::with("");
    let made = env.path("made");
    let env2 = Env::with(&format!(
        r#"{{"name":"Make","on":false,"does":{{"program":{{"program":"touch","args":["{made}"]}}}}}}"#
    ));
    let out = env2.run(&["action", "run", "Make"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("This action is off."));
    assert!(!Path::new(&made).exists());
    assert_eq!(env2.run(&["action", "run", "Nope"]).status.code(), Some(2));
}

#[test]
fn what_is_imported_is_shown_in_full_and_is_off() {
    let env = Env::with(SECRET);
    let file = env.path("out.json");
    let out = env.run(&["action", "export", &file]);
    assert!(text(&out).contains("holds your texts"), "{}", text(&out));
    assert_eq!(env.run(&["action", "export", &file]).status.code(), Some(2));

    let shown = env.run(&["action", "import", &file]);
    assert!(text(&shown).contains("hunter2") && text(&shown).contains("Nothing was changed."));
    assert!(!text(&env.run(&["action", "list"])).contains("Sign-off 2"));

    let taken = env.run(&["action", "import", &file, "--yes"]);
    assert_eq!(taken.status.code(), Some(0), "{}", text(&taken));
    let list = text(&env.run(&["action", "list"]));
    assert!(list.contains("Sign-off 2 (off)"), "{list}");
    let ran = env.run(&["action", "run", "Sign-off 2"]);
    assert_eq!(ran.status.code(), Some(1));
}
