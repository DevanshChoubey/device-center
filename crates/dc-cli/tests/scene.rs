//! `dcx scene`, end to end, on replayed headphones (`--replay`), in real time.
//!
//! derived-upstream: the fixture's header has its provenance; the lines of the writes have theirs beside them.
#![cfg(all(feature = "replay", unix))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "integration-test helpers outside #[test] functions; stderr shows a failing run's output"
)]

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");
// derived-upstream: the write of Ambient (voice off, level 12), the read-back and its answer, as in tests/cli.rs
// (`SET_AMBIENT_12` and `RET_AMBIENT_12`, which name the upstream file and commit).
const SET_AMBIENT_12: &str = "1000 out 3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0c 9f 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_AMBIENT_12: &str = "1030 in 3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0c 8e 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

/// A file as another person sends it: one scene for these headphones, and one for a mouse.
const FROM_ANOTHER: &str = r#"{
  "format": "device-center-scenes",
  "version": 1,
  "scenes": [
    { "name": "Office", "devices": [
      { "by": "bluetooth", "model": "WH-1000XM4", "settings": [
        { "bluetooth": { "Listening": { "mode": "Ambient", "focus_on_voice": false, "ambient_level": 12 } } } ] } ] },
    { "name": "Game", "devices": [
      { "by": "input", "model": "Razer Basilisk V3 Pro", "settings": [ { "input": { "Dpi": { "x": 1000, "y": 1000 } } } ] } ] }
  ]
}"#;

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_dcx"))
            .env("XDG_DATA_HOME", self.dir.path().join("data"))
            .env("XDG_RUNTIME_DIR", self.dir.path())
            .env("HOME", self.dir.path())
            .stdin(Stdio::null())
            .args(args)
            .output()
            .unwrap();
        eprintln!(
            "dcx {args:?} -> {:?}\n{}{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    /// The scenes of the file above are taken.
    fn filled() -> Self {
        let env = Self::new();
        let file = env.file("in.json", FROM_ANOTHER);
        let out = env.run(&["scene", "import", file.to_str().unwrap(), "--yes"]);
        assert_eq!(out.status.code(), Some(0));
        assert!(text(&out).contains("Imported 2. Nothing was sent to a device."));
        env
    }
}

fn text(o: &Output) -> String {
    let mut all = String::from_utf8(o.stdout.clone()).unwrap();
    all.push_str(&String::from_utf8(o.stderr.clone()).unwrap());
    all
}

#[test]
fn a_file_is_shown_first_and_taken_only_when_asked() {
    let env = Env::new();
    let file = env.file("in.json", FROM_ANOTHER);
    let file = file.to_str().unwrap();
    let shown = env.run(&["scene", "import", file]);
    assert_eq!(shown.status.code(), Some(0));
    let shown = text(&shown);
    assert!(shown.contains("Office (scene): new"));
    assert!(shown.contains("WH-1000XM4: Noise control: Ambient sound, level 12"));
    assert!(shown.contains("Nothing was changed."));
    assert!(text(&env.run(&["scene", "list"])).contains("There are no scenes yet."));
    let taken = env.run(&["scene", "import", file, "--yes"]);
    assert_eq!(taken.status.code(), Some(0));
    let list = text(&env.run(&["scene", "list"]));
    assert!(list.contains("Office") && list.contains("Razer Basilisk V3 Pro: DPI now: 1000"));
}

/// A game in a file is listed with what it does, is off, and is not put on from here.
#[test]
fn a_game_is_listed_and_left_to_the_app() {
    let env = Env::new();
    let text_of = FROM_ANOTHER.replace("\"scenes\"", "\"games\"").replace(
        "{ \"name\": \"Office\",",
        "{ \"name\": \"Hades\", \"game\": { \"steam\": { \"number\": 1145360, \"folder\": \"Hades\" } },",
    );
    let text_of = text_of.replace(
        "{ \"name\": \"Game\",",
        "{ \"name\": \"Kart\", \"game\": { \"program\": \"supertuxkart\" },",
    );
    let file = env.file("in.json", &text_of);
    let taken = env.run(&["scene", "import", file.to_str().unwrap(), "--yes"]);
    assert_eq!(taken.status.code(), Some(0));
    let list = text(&env.run(&["scene", "list"]));
    assert!(list.contains("Games") && list.contains("While it runs: Steam, number 1145360"));
    assert!(list.contains("While it runs: supertuxkart"));
    assert!(list.contains("Change with this game: off"));
    let used = env.run(&["scene", "use", "Hades"]);
    assert_eq!(used.status.code(), Some(2));
    assert!(text(&used).contains("This is a game."));
}

#[test]
fn a_file_with_something_unknown_in_it_is_refused_whole() {
    let env = Env::new();
    for (bad, says) in [
        (
            FROM_ANOTHER.replace("\"version\": 1", "\"version\": 2"),
            "newer version",
        ),
        (
            FROM_ANOTHER.replace("\"name\": \"Game\"", "\"name\": \"Game\", \"run\": \"x\""),
            "does not know",
        ),
        ("{}".to_owned(), "not a file of"),
    ] {
        let file = env.file("bad.json", &bad);
        let out = env.run(&["scene", "import", file.to_str().unwrap(), "--yes"]);
        assert_eq!(out.status.code(), Some(2));
        assert!(text(&out).contains(says), "{says}");
    }
    assert!(text(&env.run(&["scene", "list"])).contains("There are no scenes yet."));
}

#[test]
fn an_export_can_be_taken_again_and_never_replaces_a_file() {
    let env = Env::filled();
    let out = env.dir.path().join("out.json");
    let out = out.to_str().unwrap();
    assert_eq!(env.run(&["scene", "export", out]).status.code(), Some(0));
    let first = std::fs::read_to_string(out).unwrap();
    let again = env.run(&["scene", "export", out]);
    assert_eq!(again.status.code(), Some(2));
    assert!(text(&again).contains("It was left as it is."));
    assert_eq!(std::fs::read_to_string(out).unwrap(), first);
    let same = text(&env.run(&["scene", "import", out]));
    assert!(same.contains("Office (scene): the same as yours"));
}

#[test]
fn the_json_is_the_file_for_others() {
    let env = Env::filled();
    let out = env.run(&["--json", "scene", "list"]);
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["library"]["format"], "device-center-scenes");
    assert_eq!(value["library"]["scenes"][0]["name"], "Office");
}

#[test]
fn using_one_waits_for_the_device_to_confirm_it() {
    let env = Env::filled();
    let fixture = env.file(
        "replay.txt",
        &format!("{INIT}{SET_AMBIENT_12}{RET_AMBIENT_12}"),
    );
    let replay = ["--replay", fixture.to_str().unwrap()];
    let out = env.run(&[replay[0], replay[1], "scene", "use", "Office"]);
    let said = text(&out);
    assert!(said.contains("Office: 1 of 1 set"));
    assert!(said.contains("Noise control: Ambient sound, level 12: set"));
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn a_change_the_device_does_not_confirm_is_named_and_is_no_success() {
    let env = Env::filled();
    let fixture = env.file("replay.txt", &format!("{INIT}{SET_AMBIENT_12}"));
    let replay = ["--replay", fixture.to_str().unwrap()];
    let out = env.run(&[replay[0], replay[1], "scene", "use", "Office"]);
    let said = text(&out);
    assert!(said.contains("Office: 0 of 1 set"));
    assert!(said.contains("did not confirm: Noise control."));
    assert_eq!(out.status.code(), Some(3));
}

#[test]
fn a_device_that_is_not_here_is_named() {
    let env = Env::filled();
    let fixture = env.file("replay.txt", INIT);
    let replay = ["--replay", fixture.to_str().unwrap()];
    let out = env.run(&[replay[0], replay[1], "scene", "use", "Game"]);
    assert!(text(&out).contains("Razer Basilisk V3 Pro is not on this computer"));
    assert_ne!(out.status.code(), Some(0));
}

#[test]
fn a_name_that_does_not_exist_is_a_mistake_of_the_command() {
    let env = Env::filled();
    let out = env.run(&["scene", "use", "Nothing"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out).contains("There is no scene of this name."));
}
