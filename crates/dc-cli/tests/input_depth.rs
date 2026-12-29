//! `dcx input depth`, `rapid-trigger` and `rapid-distances` for several keys, and `dcx input job`, on recordings, run as a process: the real conversation
//! with a `MonsGeek` FUN60 Ultra on its cable. Its answers are synthetic, in the layout `docs/research/input/remapping.md` describes.
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const NAME: &str = "MonsGeek FUN60 Ultra";
const W: usize = 14;
const A: usize = 9;
const S: usize = 15;
const D: usize = 21;
const WASD: [usize; 4] = [W, A, S, D];
/// The place and the usage of the letters and digits, as printed on it.
#[rustfmt::skip]
const PRINTED: [(usize, u8); 36] = [
    (7, 0x1E), (13, 0x1F), (19, 0x20), (25, 0x21), (31, 0x22), (37, 0x23), (43, 0x24), (49, 0x25), (55, 0x26),
    (61, 0x27), (8, 0x14), (14, 0x1A), (20, 0x08), (26, 0x15), (32, 0x17), (38, 0x1C), (44, 0x18), (50, 0x0C),
    (56, 0x12), (62, 0x13), (9, 0x04), (15, 0x16), (21, 0x07), (27, 0x09), (33, 0x0A), (39, 0x0B), (45, 0x0D),
    (51, 0x0E), (57, 0x0F), (16, 0x1D), (22, 0x1B), (28, 0x06), (34, 0x19), (40, 0x05), (46, 0x11), (52, 0x10),
];

/// Every place of this model.
#[rustfmt::skip]
const FUN60: [usize; 61] = [
    1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80,
    3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 81, 4, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70, 76,
    5, 17, 23, 41, 59, 65, 71, 77,
];

/// What the keyboard holds.
#[derive(Clone)]
struct Keyboard {
    depths: [u16; 128],
    /// The dead zones at the bottom.
    zones: [u16; 128],
    modes: [u8; 128],
    /// The other key of a pair, the time of a tap, and what a tap types.
    partners: [u8; 128],
    holds: [u8; 128],
    taps: [[u8; 4]; 128],
}

impl Keyboard {
    fn new() -> Self {
        Self {
            depths: [200; 128],
            zones: [30; 128],
            modes: [0; 128],
            partners: [255; 128],
            holds: [0; 128],
            taps: [[0; 4]; 128],
        }
    }

    fn with_depths(mut self, keys: &[usize], depth: u16) -> Self {
        for key in keys {
            self.depths[*key] = depth;
        }
        self
    }

    /// One whole reading of it.
    fn read(&self) -> String {
        model() + &self.again()
    }

    /// The same after a change: which model it is was asked before.
    fn again(&self) -> String {
        let mut text = String::new();
        let mut keys = [[10, 1, 0, 0]; 128];
        for (place, usage) in PRINTED {
            keys[place] = [0, 0, usage, 0];
        }
        let words = |all: &[u16]| -> Vec<u8> { all.iter().flat_map(|w| w.to_le_bytes()).collect() };
        let steps = words(&[50; 128]);
        let profile = asks(&[0x84, 0xEE], &[0x84, 0]);
        for (page, bytes) in (0..).zip(keys.as_flattened().chunks(64)) {
            text += &profile;
            text += &asks(&[0x8A, 0, 0xFF, page, 0], bytes);
        }
        for (table, bytes) in [
            (7, self.modes.to_vec()),
            (0, words(&self.depths)),
            (2, steps.clone()),
            (3, steps),
            (1, words(&[280; 128])),
            (6, words(&self.zones)),
            (9, self.partners.to_vec()),
            (5, self.holds.to_vec()),
        ] {
            for (page, bytes) in (0..).zip(bytes.chunks(64)) {
                text += &profile;
                text += &asks(&[0xE5, table, 1, page], bytes);
            }
        }
        for (page, bytes) in (0..).zip(self.taps.as_flattened().chunks(64)) {
            text += &profile;
            text += &asks(&[0x8A, 0, 0xFF, page, 1], bytes);
        }
        text + &profile
    }
}

/// Which model and firmware it is.
fn model() -> String {
    let mut info = vec![0x8F];
    info.extend(2307_u32.to_le_bytes());
    info.extend([0, 0]);
    info.extend(0x0306_u16.to_le_bytes());
    asks(&[0x8F, 0], &info)
}

/// A report with its checksum over the first seven bytes, and values behind it.
fn report(head: &[u8], values: &[u8]) -> Vec<u8> {
    let mut report = head.to_vec();
    report.resize(7, 0);
    report.push(!report.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b)));
    report.extend(values);
    report.resize(64, 0);
    report
}

fn line(word: &str, bytes: &[u8]) -> String {
    let mut bytes = bytes.to_vec();
    bytes.resize(64, 0);
    bytes.iter().fold(word.to_owned(), |mut line, b| {
        write!(line, " {b:02x}").unwrap();
        line
    }) + "\n"
}

fn asks(question: &[u8], answer: &[u8]) -> String {
    line("out", &report(question, &[])) + &line("in", answer)
}

/// The keys at `places` get `value` in `table`; only the last report says to store.
fn sets(table: u8, places: &[usize], value: &[u8]) -> String {
    let last = places.len();
    let one = |(at, place): (usize, &usize)| {
        let place = u8::try_from(*place).unwrap();
        line(
            "out",
            &report(&[0x65, table, 0, place, u8::from(at == last)], value),
        )
    };
    (1..).zip(places).map(one).collect()
}

fn dcx(dir: &Path, recording: &str, args: &[&str]) -> (i32, String, String) {
    let path = dir.join("keyboard.txt");
    std::fs::write(
        &path,
        "no waits\ndevice 3151 5030\n".to_owned() + &model() + recording,
    )
    .unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_dcx"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("HOME", dir)
        .env("APPDATA", dir.join("data"))
        .env("TZ", "UTC")
        .arg("--replay")
        .arg(&path)
        .arg("input")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        status.code().unwrap(),
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

/// The memory of a keyboard is written to once a second at most, by the clock on the wall, which these runs are now faster than.
fn rest() {
    std::thread::sleep(std::time::Duration::from_millis(1_050));
}

/// What is asked for the first change of `was`: the reading of the command, the one for the copy, and that of the change.
fn first(was: &Keyboard) -> String {
    was.read().repeat(3)
}

#[test]
fn four_keys_get_a_depth_with_one_store_and_go_back() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new().with_depths(&[D], 120);
    let then = Keyboard::new().with_depths(&WASD, 80);
    // In the order of the places of the keys. Only the last says to store.
    let changed = [A, W, S, D];
    let recording = first(&was) + &sets(0, &changed, &80_u16.to_le_bytes()) + &then.again();
    let (code, out, err) = dcx(dir.path(), &recording, &["depth", NAME, "w,A, s,d", "0.8"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");

    // A later run finds the copy, and each key gets its own.
    let back = |place: usize, store: u8, depth: u16| {
        let place = u8::try_from(place).unwrap();
        line(
            "out",
            &report(&[0x65, 0, 0, place, store], &depth.to_le_bytes()),
        )
    };
    let writes = back(A, 0, 200) + &back(W, 0, 200) + &back(S, 0, 200) + &back(D, 1, 120);
    let recording = then.read().repeat(2) + &writes + &was.again();
    rest();
    let (code, out, err) = dcx(
        dir.path(),
        &recording,
        &["depth", NAME, "w,a,s,d", "original"],
    );
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
}

#[test]
fn the_key_that_did_not_take_it_is_named_and_the_code_is_3() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new();
    let then = was.clone().with_depths(&[W, A, S], 80);
    let recording = first(&was) + &sets(0, &[A, W, S, D], &80_u16.to_le_bytes()) + &then.again();
    let (code, out, _) = dcx(dir.path(), &recording, &["depth", NAME, "w,a,s,d", "0.8"]);
    assert_eq!(code, 3);
    assert!(
        out.starts_with("Not confirmed by the device. D does"),
        "{out}"
    );
    assert!(!out.contains("W does"), "{out}");
}

#[test]
fn all_leaves_out_what_cannot_be_changed_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut was = Keyboard::new();
    // Only letters and digits do what is printed on them here; P does several things.
    was.modes[62] = 2;
    let mut then = was.clone();
    let all: Vec<usize> = (0..128)
        .filter(|k| FUN60.contains(k) && ![62, 65].contains(k))
        .collect();
    for k in &all {
        then.modes[*k] = 0x80;
    }
    let recording = first(&was) + &sets(7, &all, &[0x80]) + &then.again();
    let (code, out, err) = dcx(
        dir.path(),
        &recording,
        &["rapid-trigger", NAME, "all", "on"],
    );
    assert_eq!(
        (code, out.as_str()),
        (0, "These stay as they are: P; Fn.\nConfirmed\n"),
        "{err}"
    );
}

#[test]
fn a_list_with_a_key_that_cannot_take_it_sends_nothing() {
    let once = Keyboard::new().read();
    for (args, code, says) in [
        (&["depth", NAME, "w,q1", "0.8"][..], 2, "has no key \"q1\""),
        (
            &["depth", NAME, "w,fn", "0.8"],
            1,
            "Fn: the Fn key always stays",
        ),
        (&["depth", NAME, "w,a", "9"], 2, "takes a depth of 0.1"),
        (&["depth", NAME, "w,,a", "0.8"], 2, "has no key \"\""),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (got, out, err) = dcx(dir.path(), &once, args);
        assert_eq!((got, out.as_str()), (code, ""), "{args:?}: {err}");
        assert!(err.contains(says), "{args:?}: {err}");
    }
}

/// One key gets `value` in `table`, and that is stored when it is the last.
fn set(table: u8, place: usize, store: u8, value: u8) -> String {
    let place = u8::try_from(place).unwrap();
    line("out", &report(&[0x65, table, 0, place, store], &[value]))
}

#[test]
fn a_pair_is_made_shown_and_taken_off() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new();
    let mut known = was.clone();
    let (a, d) = (u8::try_from(A).unwrap(), u8::try_from(D).unwrap());
    (known.partners[A], known.partners[D]) = (d, a);
    let mut then = known.clone();
    (then.modes[A], then.modes[D]) = (7, 7);
    // Each key knows the other, that is read back, and only then they are a pair.
    let recording = first(&was)
        + &(set(9, A, 0, d) + &set(9, D, 1, a))
        + &known.again()
        + &(set(7, A, 0, 7) + &set(7, D, 1, 7))
        + &then.again();
    let (code, out, err) = dcx(
        dir.path(),
        &recording,
        &["job", NAME, "a", "last-wins", "d"],
    );
    let warns = "Confirmed\nSome games forbid this. Check the rules of your game before you use it there.\n";
    assert_eq!((code, out.as_str()), (0, warns), "{err}");

    let (code, out, err) = dcx(dir.path(), &then.read(), &["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    for says in [
        "second job: last key wins, with D",
        "last-wins, tap-hold, stays",
        "nobody has tried how second jobs of a key work on this model yet",
    ] {
        assert!(out.contains(says), "{says}\n{out}");
    }

    let recording = then.read().repeat(2)
        + &(set(7, D, 0, 0) + &set(7, A, 1, 0))
        + &known.again()
        + &(set(9, D, 0, 255) + &set(9, A, 1, 255))
        + &was.again();
    rest();
    let (code, out, err) = dcx(dir.path(), &recording, &["job", NAME, "d", "off"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
}

#[test]
fn a_job_that_cannot_be_sends_nothing() {
    let once = Keyboard::new().read();
    for (args, code, says) in [
        (
            &["job", NAME, "a", "last-wins", "a"][..],
            1,
            "a pair with itself",
        ),
        (
            &["job", NAME, "a", "last-wins", "fn"],
            1,
            "Fn: the Fn key always stays",
        ),
        (&["job", NAME, "fn", "stays"], 1, "The Fn key always stays"),
        (
            &["job", NAME, "a", "tap-hold", "esc", "--within", "15"],
            2,
            "in steps of 10",
        ),
        (
            &["job", NAME, "a", "tap-hold", "mute"],
            2,
            "give a key as on a US keyboard",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (got, out, err) = dcx(dir.path(), &once, args);
        assert_eq!((got, out.as_str()), (code, ""), "{args:?}: {err}");
        assert!(err.contains(says), "{args:?}: {err}");
    }
}

#[test]
fn a_dead_zone_at_the_bottom_is_set_and_goes_back_with_the_depth() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new();
    let mut then = Keyboard::new();
    (then.zones[A], then.zones[D]) = (50, 50);
    let recording = first(&was) + &sets(6, &[A, D], &[50, 0]) + &then.again();
    let (code, out, err) = dcx(dir.path(), &recording, &["dead-zone", NAME, "a,d", "0.5"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
    let (code, out, err) = dcx(dir.path(), &then.read(), &["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("a, at 2.00 mm, dead zone 0.5 mm at the bottom\n"),
        "{out}"
    );
    assert!(out.contains("to change the dead zone at the bottom of a key of this model yet"));

    let recording = then.read().repeat(2) + &sets(6, &[A, D], &[30, 0]) + &was.again();
    rest();
    let (code, out, err) = dcx(dir.path(), &recording, &["depth", NAME, "a,d", "original"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");

    // Nothing goes out for one that is too large, and the most is told.
    let (code, _, err) = dcx(dir.path(), &was.read(), &["dead-zone", NAME, "a", "0.6"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("can be 0 to 0.50 mm"), "{err}");
}

// The sources disagree on what it means: without a yes in a trial nothing goes out.
#[test]
fn the_number_for_letting_go_is_closed_before_a_trial() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new();
    let (code, _, err) = dcx(dir.path(), &was.read(), &["let-go", NAME, "a", "1.5"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("only after a yes in \"Try it\""), "{err}");
}

#[test]
fn a_ready_set_is_listed_used_and_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut was = Keyboard::new();
    let beat = [D, 27, 45, 51];
    // They have rapid trigger with 0.5 mm already: only the depth has to be changed.
    for key in beat {
        was.modes[key] = 0x80;
    }
    let then = was.clone().with_depths(&beat, 100);
    let (code, out, err) = dcx(dir.path(), &was.read(), &["ready", NAME]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("on-the-beat\n  4 keys at 1.0 mm; rapid trigger on, 0.5 mm down and up\n"),
        "{out}"
    );
    assert!(out.contains("not from the maker"), "{out}");

    let recording = first(&was) + &sets(0, &beat, &100_u16.to_le_bytes()) + &then.again();
    let (code, out, err) = dcx(
        dir.path(),
        &recording,
        &["ready", NAME, "use", "on-the-beat"],
    );
    let done = "Confirmed: 4 of 4 keys have the set.\n";
    assert_eq!((code, out.as_str()), (0, done), "{err}");

    rest();
    let recording = first(&then) + &sets(0, &beat, &200_u16.to_le_bytes()) + &was.again();
    let (code, out, err) = dcx(dir.path(), &recording, &["ready", NAME, "put-back"]);
    let done = "Confirmed: every key has what it had before the set.\n";
    assert_eq!((code, out.as_str()), (0, done), "{err}");
}
