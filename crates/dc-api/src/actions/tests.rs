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
    let newer = format!("\"version\": {}", VERSION + 1);
    let newer = others.replace("\"version\": 1", &newer);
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

/// What a page cannot show is refused, wherever it stands. A blank that looks like a usual one is too, except in a text.
#[test]
fn nothing_that_cannot_be_seen_or_told_apart_is_taken() {
    for hidden in [
        '\u{3164}',
        '\u{FFA0}',
        '\u{115F}',
        '\u{1160}',
        '\u{2800}',
        '\u{034F}',
        '\u{17B4}',
        '\u{180B}',
        '\u{FE0F}',
        '\u{E0100}',
        '\u{1D173}',
        '\u{E000}',
        '\u{F0000}',
        '\u{FFFF}',
    ] {
        let with = format!("a{hidden}b");
        let code = u32::from(hidden);
        assert_eq!(text(&with).check(), Err(Limit::Unseen), "{code:x}");
        assert!(!valid_name(&with), "{code:x}");
        assert_eq!(program("a", &[&with]).check(), Err(Limit::Unseen));
        assert_eq!(file(&format!("/{with}")).check(), Err(Limit::Unseen));
    }
    for blank in ['\u{A0}', '\u{2003}', '\u{202F}', '\u{3000}'] {
        let with = format!("a{blank}b");
        assert!(!valid_name(&with));
        assert_eq!(program(&with, &[]).check(), Err(Limit::Unseen));
        assert_eq!(file(&format!("/{with}")).check(), Err(Limit::Unseen));
        assert_eq!(text(&with).check(), Ok(()));
        assert!(text(&with).in_full()[1].contains("a[special space]b"));
    }
    // Emoji are made with some of those signs.
    for emoji in [
        "\u{2764}\u{FE0F}",
        "\u{1F468}\u{200D}\u{1F4BB}",
        "1\u{FE0F}\u{20E3}",
    ] {
        assert_eq!(text(emoji).check(), Ok(()), "{emoji}");
        assert!(valid_name(emoji), "{emoji}");
    }
    assert_eq!(text("\u{2764}\u{FE0F}\u{FE0F}").check(), Err(Limit::Unseen));
}

#[test]
fn a_new_line_and_a_tab_are_seen_where_a_text_is_read() {
    let lines = text("ls\t-l\nb").in_full();
    assert_eq!(
        lines,
        [
            "Types 7 letters, presses Enter 1 time:",
            "ls[Tab]-l\u{21B5}",
            "b"
        ]
    );
    assert_eq!(text("ls").in_full(), ["Types 2 letters:", "ls"]);
    let two = text("a\n\n").in_full();
    assert_eq!(two[0], "Types 3 letters, presses Enter 2 times:");
}

#[test]
fn the_line_of_a_program_counts_what_it_is_started_with() {
    let line = |args: &[&str]| program("curl", args).summary();
    assert_eq!(line(&[]), "Opens the program curl");
    assert_eq!(line(&["-o"]), "Opens the program curl with 1 argument");
    assert_eq!(
        line(&["-o", "x"]),
        "Opens the program curl with 2 arguments"
    );
}

/// What is saved must be read again at the next start.
#[test]
fn more_than_can_be_read_again_is_not_kept() {
    let mut library = Library::default();
    let long = "\u{1F600}".repeat(1_000);
    let much = program("a", &[long.as_str(); 32]);
    let mut refused = 0;
    for n in 0..MAX_ACTIONS {
        match library.keep(None, &format!("A{n}"), much.clone()) {
            Ok(()) => {}
            Err(why) => {
                assert_eq!(why, Limit::TooMuch);
                refused += 1;
            }
        }
        assert!(library.to_text(Kind::Local).len() <= MAX_BYTES);
    }
    assert!(refused > 0);
    let before = library.clone();
    let mut incoming = Library::default();
    for n in 0..5 {
        incoming.keep(None, &format!("B{n}"), much.clone()).unwrap();
    }
    assert_eq!(library.take_in(&incoming, &|_| true), Err(Limit::TooMuch));
    assert_eq!(library, before);
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &library).unwrap();
    assert_eq!(load(dir.path()), Ok(library.clone()));
    // Whatever made it so large, it is not written.
    for n in 0..20 {
        let mut one = library.actions[0].clone();
        one.name = format!("C{n}");
        library.actions.push(one);
    }
    assert_eq!(save(dir.path(), &library), Err(FileError::TooLarge.into()));
    assert_eq!(load(dir.path()), Ok(before));
}

#[test]
fn an_imported_action_is_marked_until_it_was_turned_on() {
    let incoming = parse(some().to_text(Kind::ForOthers).as_bytes(), Kind::ForOthers).unwrap();
    let mut mine = Library::default();
    mine.take_in(&incoming, &|_| true).unwrap();
    assert!(mine.actions.iter().all(|a| a.unread));
    // Also after a restart, and never in a file for others.
    let back = parse(mine.to_text(Kind::Local).as_bytes(), Kind::Local);
    assert_eq!(back, Ok(mine.clone()));
    assert!(!mine.to_text(Kind::ForOthers).contains("unread"));
    mine.actions[0].switch(true);
    mine.actions[0].switch(false);
    assert!(!mine.actions[0].unread && !mine.actions[0].on);
}

#[test]
fn a_file_that_is_a_program_is_said_to_run() {
    let runs = "This file is a program: opening it runs it.";
    for path in [
        "C:\\a\\setup.exe",
        "/a/b.Desktop",
        "/a/x.jar",
        "C:\\a.vbs",
        "C:\\a.LNK",
        "/a/run.command",
        "C:\\a.ps1",
        "C:\\a.exe. ",
        "/a/tool.AppImage",
    ] {
        assert!(file(path).in_full().contains(&runs.to_owned()), "{path}");
    }
    for path in ["/a/list.ods", "/a/exe", "C:\\a.exe.txt"] {
        assert!(!file(path).in_full().contains(&runs.to_owned()), "{path}");
    }
}

/// Persian needs them in the middle of words. In names, programs and paths they would hide.
#[test]
fn signs_that_join_letters_can_be_typed_and_are_marked_where_a_text_is_read() {
    let word = "\u{0645}\u{06CC}\u{200C}\u{062E}";
    assert_eq!(text(word).check(), Ok(()));
    let read = text(word).in_full().pop().unwrap();
    assert_eq!(read, "\u{0645}\u{06CC}[keeps apart]\u{062E}");
    assert_eq!(text("a\u{200D}b").in_full()[1], "a[joins]b");
    // In an emoji it is seen.
    assert_eq!(
        text("\u{1F468}\u{200D}\u{1F4BB}\n").in_full()[1],
        "\u{1F468}\u{200D}\u{1F4BB}\u{21B5}"
    );
    for hidden in ["a\u{200C}b", "a\u{200D}b"] {
        assert!(!valid_name(hidden));
        assert_eq!(program("a", &[hidden]).check(), Err(Limit::Unseen));
        assert_eq!(file(&format!("/{hidden}")).check(), Err(Limit::Unseen));
    }
}

#[test]
fn a_key_that_was_replaced_is_remembered_with_its_action() {
    let key = |k: &str| ActionKey::from_text(k).unwrap();
    let mut library = some();
    library.give_key("Copy", key("f18"));
    library.give_key("Copy", key("f19"));
    assert_eq!(library.replaced.get(&key("f18")).unwrap(), "Copy");
    library.keep(Some("Copy"), "Copy it", text("x")).unwrap();
    let back = parse(library.to_text(Kind::Local).as_bytes(), Kind::Local).unwrap();
    assert_eq!(back.replaced.get(&key("f18")).unwrap(), "Copy it");
    assert!(!library.to_text(Kind::ForOthers).contains("f18"));
    // Another action gets it, or the action is deleted.
    let mut other = library.clone();
    other.give_key("Office", key("f18"));
    assert!(other.replaced.is_empty());
    library.remove("Copy it");
    assert!(library.replaced.is_empty() && library.deleted.contains(&key("f18")));
}

fn mouse(work: PointerWork) -> Does {
    Does::Mouse(work)
}

// What uses the mouse travels like the others: off, and only when it has an end.
#[test]
fn a_file_with_the_mouse_is_for_versions_that_know_it() {
    let all = [
        PointerWork::Click(ClickButton::Middle, 2),
        PointerWork::Wheel(WheelWay::Left, 20),
        PointerWork::Move {
            right: -120,
            down: 2_000,
        },
    ];
    let mut library = Library::default();
    library.keep(None, "Text", text("a")).unwrap();
    assert!(library.to_text(Kind::ForOthers).contains("\"version\": 1"));
    for (work, name) in all.into_iter().zip(["Click", "Wheel", "Move"]) {
        library.keep(None, name, mouse(work)).unwrap();
        library.get_mut(name).unwrap().on = true;
    }
    let file = library.to_text(Kind::ForOthers);
    assert!(file.contains("\"version\": 2"));
    let read = parse(file.as_bytes(), Kind::ForOthers).unwrap();
    for (work, name) in all.into_iter().zip(["Click", "Wheel", "Move"]) {
        let action = read.get(name).unwrap();
        assert_eq!(action.does, mouse(work));
        assert!(!action.on, "one from a file is off");
    }
    // One without an end in it, or that does nothing, is not taken; and neither is the rest of the file.
    for (good, bad, why) in [
        ("\"times\": 20", "\"times\": 21", Limit::Times),
        ("\"times\": 2\n", "\"times\": 0\n", Limit::Times),
        ("2000", "2001", Limit::Far),
    ] {
        assert!(file.contains(good), "{good}");
        let file = file.replace(good, bad);
        let taken = parse(file.as_bytes(), Kind::ForOthers);
        assert!(
            matches!(taken, Err(FileError::Action { why: w, .. }) if w == why),
            "{bad}: {taken:?}"
        );
    }
    let still = PointerWork::Move { right: 0, down: 0 };
    assert_eq!(mouse(still).check(), Err(Limit::Empty));
}
