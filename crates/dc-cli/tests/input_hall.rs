//! `dcx input` with the magnetic keys of a Keychron keyboard, on recordings, run as a process: the real conversation with a Q0 HE. Its answers
//! are synthetic, as the firmware gives them that the maker published (the audit, "Magnetic keys of Keychron and Lemokey").
#![cfg(feature = "replay")]
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

#[path = "input_hall/q1.rs"]
mod q1;

const NAME: &str = "Keychron Q0 HE";
const ROWS: u8 = 6;
const COLS: u8 = 5;
const PLACES: usize = 30;
const PAIRS_AT: usize = 4 * (PLACES + 1) + 20 * 19;
const SIZE: usize = PAIRS_AT + 20 * 3 + 32;
/// The keys that type W, A, S and D: of a number pad with letters on it, since only the places are those of the real one.
const W: usize = 6;
const A: usize = 10;

fn line(word: &str, message: &[u8]) -> String {
    let mut bytes = vec![0];
    bytes.extend(message);
    bytes.resize(33, 0);
    bytes.iter().fold(word.to_owned(), |mut line, b| {
        write!(line, " {b:02x}").unwrap();
        line
    }) + "\n"
}

/// A question, and its answer: what names it, and `values` behind that.
fn asks(question: &[u8], values: &[u8]) -> String {
    let answer = [question, values].concat();
    line("out", question) + &line("in", &answer)
}

/// What the keyboard holds.
#[derive(Clone)]
struct Keyboard {
    profile: Vec<u8>,
}

impl Keyboard {
    /// 2.0 mm and 0.4 mm for all keys, no rapid trigger.
    fn new() -> Self {
        let mut profile = vec![0; SIZE];
        profile[..4].copy_from_slice(&slot(1, 20));
        Self { profile }
    }

    fn with(mut self, place: usize, slot: [u8; 4]) -> Self {
        let at = 4 * (place + 1);
        self.profile[at..at + 4].copy_from_slice(&slot);
        self
    }

    fn paired(mut self, pair: [u8; 3]) -> Self {
        self.profile[PAIRS_AT..PAIRS_AT + 3].copy_from_slice(&pair);
        self
    }

    /// Two layers: letters from E on, with W and A where the constants say; the second leaves all to the first.
    fn code(index: usize) -> u16 {
        match index {
            W => 0x1A,
            A => 0x04,
            0..PLACES => 0x1E + u16::try_from(index).unwrap(),
            PLACES..60 => 1,
            _ => 0,
        }
    }

    fn how_keys_react(&self) -> String {
        let pieces = self.profile.chunks(26).enumerate();
        pieces.fold(String::new(), |text, (i, piece)| {
            let [low, high] = u16::try_from(i * 26).unwrap().to_le_bytes();
            let count = u8::try_from(piece.len()).unwrap();
            text + &asks(&[0xA9, 0x12, 0, low, high, count], piece)
        })
    }

    /// One whole reading of it: how the keys react, then what they do.
    fn read(&self) -> String {
        let [low, high] = u16::try_from(SIZE).unwrap().to_le_bytes();
        let mut text = asks(&[1], &[0, 12]);
        text += &asks(&[0xA9, 0x01], &[4]);
        text += &asks(&[0xA9, 0x10], &[0, 3, low, high, 20, 20]);
        text += &self.how_keys_react();
        text + &keymap(COLS, Self::code)
    }
}

/// Two layers on a six-row VIA board.
fn keymap(cols: u8, code: fn(usize) -> u16) -> String {
    let rows = ROWS;
    let places = usize::from(rows) * usize::from(cols);
    let mut text = asks(&[1], &[0, 12]);
    text += &asks(&[0x11], &[2]);
    for from in (0..places * 2).step_by(14) {
        let codes = (from..(places * 2).min(from + 14)).flat_map(|i| code(i).to_be_bytes());
        let codes: Vec<u8> = codes.collect();
        let count = u8::try_from(codes.len()).unwrap();
        let [hi, lo] = u16::try_from(from * 2).unwrap().to_be_bytes();
        text += &asks(&[0x12, hi, lo, count], &codes);
    }
    let key = |layer: u8, row: u8, col: u8| {
        let place = usize::from(row) * usize::from(cols) + usize::from(col);
        let inside = row < rows && col < cols;
        let index = usize::from(layer) * places + place;
        let code = if inside { code(index) } else { 0 };
        asks(&[4, layer, row, col], &code.to_be_bytes())
    };
    // Where the matrix ends, then the first key of every row and of the next layer.
    text += &(key(0, 5, 0) + &key(0, 0, cols - 1) + &key(0, 6, 0) + &key(0, 0, cols));
    (0..rows).for_each(|row| text += &key(0, row, 0));
    text + &key(1, 0, 0)
}

fn slot(mode: u32, depth: u32) -> [u8; 4] {
    (mode | depth << 2 | 4 << 8 | 4 << 14).to_le_bytes()
}

/// A key gets this mode and depth.
fn sets(place: usize, mode: u8, depth: u8) -> String {
    let mut message = vec![0xA9, 0x14, 0, mode, depth, 4, 4, 0];
    message.resize(32, 0);
    message[8 + place / 5 * 3] = 1 << (place % 5);
    let mut answer = message.clone();
    answer[2] = 0;
    line("out", &message) + &line("in", &answer)
}

fn stores() -> String {
    asks(&[0xA9, 0x1F], &[0])
}

fn dcx(dir: &Path, recording: &str, args: &[&str]) -> (i32, String, String) {
    dcx_as(dir, "0b00", NAME, recording, args)
}

fn dcx_as(
    dir: &Path,
    pid: &str,
    name: &str,
    recording: &str,
    args: &[&str],
) -> (i32, String, String) {
    let path = dir.join("keyboard.txt");
    let start = format!("no waits\nvia 3434 {pid} {name}\n") + &asks(&[1], &[0, 12]);
    std::fs::write(&path, start + recording).unwrap();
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

#[test]
fn two_keys_are_named_by_what_they_type_and_get_a_depth() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new();
    let then = was.clone().with(W, slot(1, 8)).with(A, slot(1, 8));
    let recording =
        was.read().repeat(3) + &sets(W, 1, 8) + &sets(A, 1, 8) + &then.how_keys_react() + &stores();
    let (code, out, err) = dcx(dir.path(), &recording, &["depth", NAME, "w,a", "0.8"]);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");
}

#[test]
fn it_shows_how_its_keys_react() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new().with(W, slot(2, 8));
    let (code, out, err) = dcx(dir.path(), &was.read(), &["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    let w = out.lines().find(|l| l.contains("column 2: W")).unwrap();
    assert!(
        w.contains("at 0.80 mm") && w.contains("rapid trigger"),
        "{w}"
    );
    assert!(out.contains("0.20 to 3.80 mm"), "{out}");
    assert!(out.contains("last-wins, stays"), "{out}");
    let above = out.lines().find(|l| l.contains("Layer 2, row 2, column 2"));
    assert!(!above.unwrap().contains("mm"), "{out}");
}

/// Row 1, column 1 and row 2, column 0: W and A.
const TWO: [u8; 2] = [1 | 1 << 3, 2];

#[test]
fn which_of_two_keys_counts_is_shown_and_changed() {
    let dir = tempfile::tempdir().unwrap();
    // The second key wins.
    let was = Keyboard::new().paired([TWO[0], TWO[1], 5]);
    let (code, out, err) = dcx(dir.path(), &was.read(), &["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    let of = |key: &str| {
        out.lines()
            .find(|l| l.trim_start().starts_with(key))
            .unwrap()
    };
    let (w, a) = (
        of("Layer 1, row 2, column 2"),
        of("Layer 1, row 3, column 1"),
    );
    assert!(w.contains("second job: the other key wins, with "), "{w}");
    assert!(a.contains("second job: this key wins, with "), "{a}");
    assert!(out.contains("last-wins, stays, one-of"), "{out}");

    let then = Keyboard::new().paired([TWO[0], TWO[1], 6]);
    let sets = asks(&[0xA9, 0x16, 0, 1, 1, 2, 0, 0, 6], &[]);
    let recording = was.read().repeat(3) + &sets + &then.how_keys_react() + &stores();
    let (code, out, err) = dcx(
        dir.path(),
        &recording,
        &["job", NAME, "w", "one-of", "a", "neither"],
    );
    let said = "Confirmed\nSome games forbid this. Check the rules of your game before you use it there.\n";
    assert_eq!((code, out.as_str()), (0, said), "{err}");
}

#[test]
fn a_depth_between_its_steps_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let recording = Keyboard::new().read().repeat(2);
    let (code, out, err) = dcx(dir.path(), &recording, &["depth", NAME, "w", "0.85"]);
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(err.contains("steps of 0.1 mm"), "{err}");
}

/// 0.8 and 3.0 mm, and 0.1 mm above them on the way up; W pressed at the first point down and let go at the first one up, the left Shift pressed at
/// the second one down and let go at the second one up.
const RUN: [u8; 20] = [
    8, 7, 30, 29, 0x1A, 0, 0xE1, 0, 0, 0, 0, 0, 0x12, 0, 0, 0x12, 0, 0, 0, 0,
];

#[test]
fn a_key_does_several_things_by_depth() {
    let dir = tempfile::tempdir().unwrap();
    let was = Keyboard::new();
    let mut then = was.clone().with(W, (3_u32 << 20).to_le_bytes());
    let at = 4 * (PLACES + 1);
    // Six bits for each depth.
    then.profile[at..at + 3].copy_from_slice(&[0xC8, 0xE1, 0x75]);
    then.profile[at + 3..at + 19].copy_from_slice(&RUN[4..]);
    let sets = asks(&[&[0xA9, 0x15, 0, 1, 1, 1, 0][..], &RUN].concat(), &[]);
    let recording = was.read().repeat(3) + &sets + &then.how_keys_react() + &stores();
    let job = [
        "job",
        NAME,
        "w",
        "by-depth",
        "w=press,nothing,nothing,let-go",
        "shift=nothing,press,let-go,nothing",
        "--at",
        "0.8",
        "3",
    ];
    let (code, out, err) = dcx(dir.path(), &recording, &job);
    assert_eq!((code, out.as_str()), (0, "Confirmed\n"), "{err}");

    let (code, out, err) = dcx(dir.path(), &then.read(), &["keys", NAME]);
    assert_eq!(code, 0, "{err}");
    let w = "w: press at the first point down, let go at the first point up";
    assert!(out.contains(w), "{out}");
    let (_, out, _) = dcx(dir.path(), &then.read(), &["keys", NAME, "--json"]);
    let all: serde_json::Value = serde_json::from_str(&out).unwrap();
    let all = all.to_string();
    assert!(all.contains(r#""kind":"by-depth""#), "{all}");
    assert!(all.contains(r#""points":[80,300]"#), "{all}");
}

#[test]
fn what_could_stay_pressed_by_depth_is_not_sent() {
    let dir = tempfile::tempdir().unwrap();
    let recording = Keyboard::new().read().repeat(2);
    let ask = |typed| {
        let job = ["job", NAME, "w", "by-depth", typed, "--at", "0.8", "3"];
        dcx(dir.path(), &recording, &job)
    };
    let walk = "w=press,nothing,nothing,let-go";
    let (code, _, err) = dcx(
        dir.path(),
        &recording,
        &["job", NAME, "w", "by-depth", walk],
    );
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("two points"), "{err}");
    // Pressed only a little, it never comes to the second point.
    let (code, out, err) = ask("w=press,nothing,let-go,nothing");
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(err.contains("could stay pressed"), "{err}");
    let (code, _, err) = ask("w=press,hold,nothing,let-go");
    assert_eq!(code, 2, "{err}");
}
