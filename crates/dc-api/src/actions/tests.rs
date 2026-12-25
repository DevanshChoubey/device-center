use dc_core::input_keys::KeyStroke;

use super::*;

fn private(text: &str) -> Private {
    Private::new(text.to_owned())
}

fn text(t: &str) -> Does {
    Does::Text(private(t))
}

fn program(name: &str, args: &[&str]) -> Does {
    Does::Open(Open::Program {
        program: private(name),
        args: args.iter().map(|a| private(a)).collect(),
    })
}

fn keys(n: usize, wait_ms: u32, times: u8) -> Does {
    let key = KeyStroke::new(1, 0x06).unwrap();
    Does::Keys(Sequence {
        steps: vec![Step { key, wait_ms }; n],
        times,
    })
}

fn web(address: &str) -> Does {
    Does::Open(Open::Web(private(address)))
}

fn file(path: &str) -> Does {
    Does::Open(Open::File(private(path)))
}

fn some() -> Library {
    let mut library = Library::default();
    for (name, does) in [
        (
            "Open Files",
            program("nautilus", &["--new-window", "a b; $(x)"]),
        ),
        ("Sign-off", text("Kind regards,\n\tPriya \"é\"")),
        ("Copy", keys(3, 50, 2)),
        ("Office", Does::Scene("Office".to_owned())),
        ("Weather", web("https://example.org/a?b=c&d")),
        ("List", file("/srv/list.ods")),
    ] {
        library.keep(None, name, does).unwrap();
    }
    library.get_mut("Copy").unwrap().on = false;
    library.get_mut("Sign-off").unwrap().key = ActionKey::from_text("shift+f16");
    library
}

#[test]
fn what_is_kept_here_is_read_back_as_it_was() {
    let library = some();
    let back = parse(library.to_text(Kind::Local).as_bytes(), Kind::Local);
    assert_eq!(back, Ok(library));
}

#[test]
fn an_installed_program_is_kept_by_its_entry_and_told_with_it() {
    let installed = |id: &str, name: &str| {
        let (id, name) = (private(id), private(name));
        Does::Open(Open::Installed { id, name })
    };
    let files = installed("org.gnome.Nautilus.desktop", "Files");
    let mut library = Library::default();
    library.keep(None, "Open Files", files.clone()).unwrap();
    for kind in [Kind::Local, Kind::ForOthers] {
        let back = parse(library.to_text(kind).as_bytes(), kind).unwrap();
        assert_eq!(back.actions[0].does, files);
    }
    // A file can give any name to any program, so what it is told with has the entry.
    let lines = files.in_full();
    assert_eq!(lines[1], "Its entry: org.gnome.Nautilus.desktop");
    for (does, limit) in [
        (installed("", "Files"), Limit::Empty),
        (installed("a.desktop", " "), Limit::Empty),
        (installed("a.desktop", "Fi\u{202E}les"), Limit::Unseen),
        (installed(&"a".repeat(1_001), "Files"), Limit::Program),
    ] {
        assert_eq!(does.check(), Err(limit), "{limit:?}");
    }
}

#[test]
fn a_file_for_others_has_no_key_and_what_is_taken_is_off() {
    let library = some();
    let sent = library.to_text(Kind::ForOthers);
    assert!(!sent.contains("f16") && !sent.contains("\"on\""));
    let incoming = parse(sent.as_bytes(), Kind::ForOthers).unwrap();
    assert!(incoming.actions.iter().all(|a| !a.on && a.key.is_none()));

    // Beside the person's own: nothing is replaced, and only what was chosen comes.
    let mut mine = some();
    assert_eq!(mine.take_in(&incoming, &|at| at < 2), Ok(2));
    assert_eq!(mine.actions[..6], some().actions[..]);
    let new = &mine.actions[6..];
    assert_eq!(
        [&*new[0].name, &*new[1].name],
        ["Open Files 2", "Sign-off 2"]
    );
    assert!(new.iter().all(|a| !a.on && a.key.is_none()));
    assert_eq!(new[1].does, library.get("Sign-off").unwrap().does);
    assert_eq!(mine.check(), Ok(()));
}

#[test]
fn a_file_cannot_turn_an_action_on_or_give_it_a_key() {
    for more in [r#","on":true"#, r#","key":"f16""#, r#","shell":true"#] {
        let file = format!(
            r#"{{"format":"device-center-actions","version":1,"actions":[{{"name":"A","does":{{"text":"x"}}{more}}}]}}"#
        );
        assert_eq!(
            parse(file.as_bytes(), Kind::ForOthers),
            Err(FileError::NotOurs),
            "{more}"
        );
    }
}

#[test]
fn a_file_that_is_not_right_is_refused_whole() {
    let library = some();
    let local = library.to_text(Kind::Local);
    let others = library.to_text(Kind::ForOthers);
    let read = |text: &str, kind| parse(text.as_bytes(), kind).unwrap_err();
    assert_eq!(read(&local, Kind::ForOthers), FileError::Local);
    assert_eq!(read(&others, Kind::Local), FileError::NotOurs);
    assert_eq!(read("{}", Kind::ForOthers), FileError::NotOurs);
    let newer = others.replace("\"version\": 1", "\"version\": 2");
    assert_eq!(read(&newer, Kind::ForOthers), FileError::Newer);
    let large = " ".repeat(MAX_BYTES + 1);
    assert_eq!(read(&large, Kind::ForOthers), FileError::TooLarge);
    let long = others.replace("\"times\": 2", "\"times\": 21");
    let why = Limit::Times;
    assert_eq!(
        read(&long, Kind::ForOthers),
        FileError::Action { number: 3, why }
    );
    // A mouse button is no key of a sequence.
    let click = others.replace("ctrl+c", "mouse-left");
    assert_eq!(read(&click, Kind::ForOthers), FileError::NotOurs);
}

#[test]
fn what_a_person_wrote_is_never_in_debug_or_an_error() {
    let mut library = Library::default();
    let secret = "hunter2";
    for (at, does) in [
        text(secret),
        program(secret, &[secret]),
        file(&format!("/{secret}")),
        web(&format!("https://{secret}")),
    ]
    .into_iter()
    .enumerate()
    {
        library.keep(None, &format!("A{at}"), does).unwrap();
    }
    library.keep(None, "K", keys(1, 50, 1)).unwrap();
    let said = format!("{library:?}");
    assert!(!said.contains(secret) && !said.contains("usage"), "{said}");
    // A damaged file with a secret in it.
    let file = library
        .to_text(Kind::Local)
        .replace("\"on\"", "\"hunter2\"");
    let error = parse(file.as_bytes(), Kind::Local).unwrap_err();
    assert!(!format!("{error} {error:?}").contains(secret));
}

#[test]
fn the_limits_hold() {
    for (does, limit) in [
        (text(""), Limit::Empty),
        (text(&"a".repeat(MAX_LETTERS + 1)), Limit::TooLong),
        (text("a\u{202E}b"), Limit::Unseen),
        (text("a\u{200B}b"), Limit::Unseen),
        (text("a\rb"), Limit::Unseen),
        (text("a\u{1b}[2Jb"), Limit::Unseen),
        (program(" ", &[]), Limit::Empty),
        (program("a", &["b\u{0}c"]), Limit::Unseen),
        (program("a", &["b"; 33]), Limit::Program),
        (program("a", &[&"b".repeat(1_001)]), Limit::Program),
        (file("list.ods"), Limit::Path),
        (file("~/list.ods"), Limit::Path),
        (web("file:///etc/passwd"), Limit::Address),
        (web("javascript:alert(1)"), Limit::Address),
        (web("https://"), Limit::Address),
        (web("https://a b"), Limit::Address),
        (web("--help"), Limit::Address),
        (keys(0, 50, 1), Limit::Empty),
        (keys(MAX_KEYS + 1, 0, 1), Limit::Keys),
        (keys(1, MAX_WAIT_MS + 1, 1), Limit::Wait),
        (keys(1, 0, 0), Limit::Times),
        (keys(1, 0, MAX_TIMES + 1), Limit::Times),
        (keys(6, 5_000, 1), Limit::Lasts),
        (keys(100, 50, 6), Limit::Lasts),
        (Does::Scene(String::new()), Limit::Empty),
    ] {
        assert_eq!(does.check(), Err(limit), "{limit:?}");
    }
    for does in [
        text(&"é".repeat(MAX_LETTERS)),
        text("a\n\tb"),
        keys(MAX_KEYS, 0, MAX_TIMES),
        keys(5, 5_000, 1),
        file("C:\\Users\\list.ods"),
        file("\\\\server\\list.ods"),
        web("mailto:a@example.org"),
        web("HTTP://example.org"),
    ] {
        assert_eq!(does.check(), Ok(()));
    }
}

#[test]
fn an_action_that_is_edited_keeps_its_key_and_its_switch() {
    let mut library = some();
    let before = library.get("Sign-off").unwrap().clone();
    library.keep(Some("Sign-off"), "Bye", text("Bye")).unwrap();
    let after = library.get("Bye").unwrap();
    assert_eq!((after.key, after.on), (before.key, before.on));
    assert!(library.get("Sign-off").is_none());
    let same = library.clone();
    assert_eq!(
        library.keep(Some("Bye"), "Copy", text("x")),
        Err(Limit::Taken)
    );
    assert_eq!(library.keep(None, "Bye", text("x")), Err(Limit::Taken));
    assert_eq!(library.keep(None, " x", text("x")), Err(Limit::Name));
    assert_eq!(library, same);
    assert!(library.remove("Bye") && !library.remove("Bye"));
}

#[test]
fn there_are_at_most_fifty_and_a_long_name_still_gets_a_number() {
    let mut library = Library::default();
    let name = "n".repeat(40);
    library.keep(None, &name, text("x")).unwrap();
    assert_eq!(library.free_name(&name), format!("{} 2", "n".repeat(38)));
    let incoming = library.clone();
    for _ in 1..MAX_ACTIONS {
        assert_eq!(library.take_in(&incoming, &|_| true), Ok(1));
    }
    assert_eq!(library.check(), Ok(()));
    assert_eq!(library.take_in(&incoming, &|_| true), Err(Limit::TooMany));
    assert_eq!(
        library.keep(None, "one more", text("x")),
        Err(Limit::TooMany)
    );
}

#[test]
fn two_actions_never_share_a_key() {
    let mut library = some();
    let key = library.get("Sign-off").unwrap().key;
    assert_eq!(library.with_key(key.unwrap()).unwrap().name, "Sign-off");
    library.get_mut("Copy").unwrap().key = key;
    assert_eq!(library.check(), Err((3, Limit::Taken)));
}

#[test]
fn the_file_on_disk_is_for_this_user_and_a_damaged_one_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load(dir.path()), Ok(Library::default()));
    save(dir.path(), &some()).unwrap();
    assert_eq!(load(dir.path()), Ok(some()));
    let path = dir.path().join(FILE);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let name = export_into(dir.path(), "2026-12-25", &some()).unwrap();
    assert_eq!(name, "device-center-actions-2026-12-25.json");
    let again = export_into(dir.path(), "2026-12-25", &some()).unwrap();
    assert_eq!(again, "device-center-actions-2026-12-25-2.json");
    assert_eq!(import(&dir.path().join(name)).unwrap().actions.len(), 6);
    std::fs::write(&path, "{").unwrap();
    assert_eq!(load(dir.path()), Err(FileError::NotOurs.into()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{");
}
