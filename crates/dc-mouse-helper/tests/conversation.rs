//! The whole conversation over a pipe, with a pretend mouse that types while it is asked. The answers have the form of
//! `OpenMouse` `da38edb5`, `captures/vxe-r1-pro/receiver-atk-hub.txt`; the keys are made up.

#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test helpers outside #[test] functions: a wrong one must stop the test"
)]

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dc_mouse_helper::wire::{
    ANSWER, Answer, Hello, QUESTION, Question, Refusal, Unknown, read_answer,
};
use dc_mouse_helper::{Door, Limits, MAX_REPORT, Node, serve};
use dc_protocol::input::{Family, Frame};

/// What is typed: "secret" as key reports of number 1, and media keys of number 3.
const TYPED: [&[u8]; 8] = [
    &[1, 0, 0, 0x16, 0, 0, 0, 0, 0],
    &[1, 0, 0, 0x08, 0, 0, 0, 0, 0],
    &[1, 0, 0, 0x06, 0, 0, 0, 0, 0],
    &[1, 0, 0, 0x15, 0, 0, 0, 0, 0],
    &[1, 0, 0, 0x08, 0, 0, 0, 0, 0],
    &[1, 0, 0, 0x17, 0, 0, 0, 0, 0],
    &[3, 0xE9, 0],
    &[1, 0, 0, 0, 0, 0, 0, 0, 0],
];

/// A report of the first protocol: all 17 bytes sum to 0x55.
fn sealed(command: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![8, command, 0, 0, 0, u8::try_from(data.len()).unwrap()];
    out.extend(data);
    out.resize(16, 0);
    out.push(out.iter().fold(0x55, |a: u8, b| a.wrapping_sub(*b)));
    out
}

const BATTERY: u8 = 4;

#[derive(Default)]
struct State {
    /// What the interface sends after a question.
    says: VecDeque<Vec<u8>>,
    /// It never stops typing.
    chatters: bool,
    sent: Vec<Vec<u8>>,
    opened: usize,
    open: usize,
    /// How often something was read while it was open.
    reads: usize,
    gone: bool,
    /// The buffer it was given still had something in it.
    left: bool,
}

#[derive(Clone, Default)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl Door for Mouse {
    fn check(&self, _: &Hello) -> Result<(), Refusal> {
        self.with(|m| {
            if m.gone {
                Err(Refusal::Unplugged)
            } else {
                Ok(())
            }
        })
    }

    fn open(&self, hello: &Hello) -> Result<Box<dyn Node>, Refusal> {
        self.check(hello)?;
        self.with(|m| {
            m.opened += 1;
            m.open += 1;
        });
        Ok(Box::new(Open(self.clone())))
    }
}

struct Open(Mouse);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.with(|m| m.open -= 1);
    }
}

impl Node for Open {
    fn send(&mut self, report: &[u8]) -> Result<(), Refusal> {
        self.0.with(|m| m.sent.push(report.to_vec()));
        Ok(())
    }

    fn next(&mut self, into: &mut [u8], limit: Duration) -> Result<Option<usize>, Refusal> {
        assert_eq!(into.len(), MAX_REPORT, "no report is cut");
        let next = self.0.with(|m| {
            m.reads += 1;
            m.left |= into.iter().any(|b| *b != 0);
            if m.chatters {
                return Some(TYPED[m.reads % TYPED.len()].to_vec());
            }
            m.says.pop_front()
        });
        let Some(report) = next else {
            std::thread::sleep(limit);
            return Ok(None);
        };
        into[..report.len()].copy_from_slice(&report);
        Ok(Some(report.len()))
    }
}

const QUICK: Limits = Limits {
    answer: Duration::from_millis(80),
    idle: Duration::from_millis(400),
    whole: Duration::from_secs(5),
};

/// The app's end of the pipe, and the thread that is the helper.
struct Talk {
    pipe: UnixStream,
    helper: Option<std::thread::JoinHandle<()>>,
    /// Every byte the helper said.
    said: Vec<u8>,
}

fn start(mouse: &Mouse, limits: Limits) -> Talk {
    let (pipe, theirs) = UnixStream::pair().unwrap();
    let door = mouse.clone();
    let to = theirs.try_clone().unwrap();
    let helper = std::thread::spawn(move || serve(theirs, to, &door, limits));
    pipe.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    Talk {
        pipe,
        helper: Some(helper),
        said: Vec::new(),
    }
}

impl Talk {
    fn answer(&mut self) -> Option<Answer> {
        let mut bytes = [0; ANSWER];
        self.pipe.read_exact(&mut bytes).ok()?;
        self.said.extend(bytes);
        Some(read_answer(&bytes).unwrap())
    }

    fn hello(&mut self) -> Option<Answer> {
        self.hello_to((0x373B, 0x101B))
    }

    fn hello_to(&mut self, ids: (u16, u16)) -> Option<Answer> {
        let hello = Hello::new(ids, "1-4").unwrap();
        self.pipe.write_all(&hello.bytes()).unwrap();
        self.answer()
    }

    fn ask(&mut self, report: &[u8]) -> Option<Answer> {
        let question = Question::new(report).unwrap();
        self.pipe.write_all(&question.bytes()).unwrap();
        self.answer()
    }

    fn ended(&mut self) -> bool {
        let start = Instant::now();
        self.helper.take().unwrap().join().unwrap();
        start.elapsed() < Duration::from_secs(3)
    }
}

/// Greets a new helper for `mouse`.
fn greeted(mouse: &Mouse) -> Talk {
    let mut talk = start(mouse, QUICK);
    assert_eq!(talk.hello(), Some(Ok(Vec::new())));
    talk
}

#[test]
fn between_keys_only_the_answer_comes_out() {
    let mouse = Mouse::default();
    let right = sealed(BATTERY, &[80, 0, 0x0F, 0xA0]);
    mouse.with(|m| {
        m.says.extend(TYPED.map(<[u8]>::to_vec));
        // Number 8 too, but the answer to another question, one that is cut, and one with a wrong checksum.
        m.says.push_back(sealed(0x10, &[2, 8, 0]));
        m.says.push_back(right[..9].to_vec());
        let mut wrong = right.clone();
        wrong[6] = 81;
        m.says.push_back(wrong);
        m.says.push_back(right.clone());
        m.says.extend(TYPED.map(<[u8]>::to_vec));
    });
    let mut talk = greeted(&mouse);
    assert_eq!(talk.ask(&sealed(BATTERY, &[])), Some(Ok(right.clone())));
    // Nothing else, and nothing that says how much there was.
    let mut expected = vec![0; ANSWER];
    expected.extend([0, 17]);
    expected.extend(&right);
    expected.resize(2 * ANSWER, 0);
    assert_eq!(talk.said, expected);
    assert!(!mouse.with(|m| m.left), "each report is overwritten");
    assert_eq!(mouse.with(|m| (m.opened, m.open)), (1, 0));
}

/// The receiver of a V3 mouse of MCHOSE.
const V3: (u16, u16) = (0x3837, 0x1018);

/// A report of its protocol: number 4D, version, checksum there, length, command, two zeros, the data and its checksum.
fn framed(command: u16, data: &[u8]) -> Vec<u8> {
    let [low, high] = command.to_le_bytes();
    let length = u8::try_from(data.len()).unwrap();
    let mut out = vec![0x4D, 1, 1, length, low, high, 0, 0];
    out.extend(data);
    out.push(out.iter().skip(2).fold(0, |a, b| a ^ b));
    out.resize(64, 0);
    out
}

/// What a K7 V2 Ultra+ said of itself behind 3837:1014: `mitsimi/mchose-tray` `f76a748b`, `PROTOCOL.md` 24.
const K7: [u8; 16] = [
    0x37, 0x38, 0x26, 0x40, 4, 0, 0, 0, 0, 0x10, 2, 0, 0x53, 0, 8, 0xE4,
];

// The same for the mice of the other maker. What such a mouse says by itself has the command 0600.
#[test]
fn between_keys_and_news_only_the_answer_of_an_mchose_mouse_comes_out() {
    let mouse = Mouse::default();
    let right = framed(0x0900, &K7);
    assert_eq!(right[24], 0xD8);
    mouse.with(|m| {
        m.says.extend(TYPED.map(<[u8]>::to_vec));
        m.says.push_back(framed(0x0600, &K7));
        m.says.push_back(framed(0x0002, &[0; 19]));
        m.says.push_back(framed(0x0900, &K7[..9]));
        m.says.push_back(right[..40].to_vec());
        // A wrong level, no checksum, another version, and one that says that something went wrong.
        for (at, byte) in [(20, 0x54), (2, 0), (1, 2), (6, 1)] {
            let mut wrong = right.clone();
            wrong[at] = byte;
            m.says.push_back(wrong);
        }
        m.says.push_back(right.clone());
        m.says.extend(TYPED.map(<[u8]>::to_vec));
    });
    let mut talk = start(&mouse, QUICK);
    assert_eq!(talk.hello_to(V3), Some(Ok(Vec::new())));
    assert_eq!(talk.ask(&framed(0x0900, &[])), Some(Ok(right)));
    assert!(!mouse.with(|m| m.left), "each report is overwritten");
    assert_eq!(mouse.with(|m| (m.opened, m.open, m.says.len())), (1, 0, 8));
    // The resolutions of the profile that was asked about, and of no other.
    let mut table = [0; 17];
    table[..5].copy_from_slice(&[1, 0, 2, 0, 0]);
    let other = framed(0x0003, &table);
    table[0] = 0;
    let wanted = framed(0x0003, &table);
    mouse.with(|m| m.says = [other, wanted.clone()].into());
    assert_eq!(talk.ask(&framed(0x0003, &[0, 0])), Some(Ok(wanted)));
}

#[test]
fn a_report_of_one_maker_is_not_sent_to_a_mouse_of_the_other() {
    let mouse = Mouse::default();
    let (atk, mchose) = (sealed(BATTERY, &[]), framed(0x0900, &[]));
    assert!(Frame::new(Family::Atk, atk.clone()).is_ok());
    assert!(Frame::new(Family::Mchose, mchose.clone()).is_ok());
    // What the same maker's mice of another protocol are asked for their battery.
    let mut g3 = vec![0, 0x55, 0x30, 0xA5, 0x0B, 0x2E, 1, 1, 1];
    g3.resize(65, 0);
    let mut l7 = vec![0x11, !0x06];
    l7.resize(21, 0xFF);
    for report in [&g3, &l7] {
        assert!(Frame::new(Family::Mchose, report.clone()).is_ok());
    }
    // One of these does not even fit into a question.
    assert_eq!(Question::new(&g3).err(), Some(Unknown));
    for (ids, wrong) in [
        ((0x373B, 0x101B), vec![mchose.clone()]),
        ((0x373B, 0x1216), vec![mchose]),
        (V3, vec![atk, l7]),
    ] {
        let mut talk = start(&mouse, QUICK);
        assert_eq!(talk.hello_to(ids), Some(Ok(Vec::new())));
        for report in wrong {
            assert_eq!(talk.ask(&report), Some(Err(Refusal::NotAllowed)));
        }
    }
    assert_eq!(mouse.with(|m| (m.opened, m.sent.len())), (0, 0));
}

#[test]
fn what_an_mchose_mouse_must_never_get_is_refused_and_a_change_is_not_answered() {
    let mouse = Mouse::default();
    mouse.with(|m| m.chatters = true);
    let mut talk = start(&mouse, QUICK);
    assert_eq!(talk.hello_to(V3), Some(Ok(Vec::new())));
    // The buttons with the left and right one, reset, another profile, one stage, the firmware's version.
    for command in [0x0101, 0x0105, 0x0906, 0x0104, 0x0901] {
        let said = talk.ask(&framed(command, &[0]));
        assert_eq!(said, Some(Err(Refusal::NotAllowed)), "{command:04x}");
    }
    assert_eq!(mouse.with(|m| m.opened), 0);
    // The settings: `OpenMouse` `da38edb5`, `docs/mchose-protocol.md` 748.
    let mut settings = [0; 19];
    settings[..9].copy_from_slice(&[0, 0x41, 0x41, 3, 0, 0x41, 0, 8, 8]);
    let change = framed(0x0102, &settings);
    assert_eq!(talk.ask(&change), Some(Ok(Vec::new())));
    let seen = mouse.with(|m| (m.sent.clone(), m.reads, m.open));
    assert_eq!(seen, (vec![change], 0, 0));
}

#[test]
fn a_mouse_that_only_types_gives_nothing_and_the_time_ends() {
    let mouse = Mouse::default();
    mouse.with(|m| m.chatters = true);
    let mut talk = greeted(&mouse);
    let began = Instant::now();
    assert_eq!(talk.ask(&sealed(BATTERY, &[])), Some(Ok(Vec::new())));
    assert!(began.elapsed() < Duration::from_secs(2));
    assert_eq!(talk.said, [0; 2 * ANSWER]);
    assert_eq!(mouse.with(|m| m.open), 0);
}

#[test]
fn after_a_change_nothing_is_read_at_all() {
    let mouse = Mouse::default();
    mouse.with(|m| m.chatters = true);
    let mut talk = greeted(&mouse);
    // The polling rate to 500 Hz, as the maker's app wrote it.
    let change = sealed(7, &[2, 0x53]);
    assert_eq!(talk.ask(&change), Some(Ok(Vec::new())));
    assert_eq!(
        mouse.with(|m| (m.sent.clone(), m.reads, m.open)),
        (vec![change], 0, 0)
    );
}

#[test]
fn what_may_not_be_sent_is_refused_before_anything_is_opened() {
    let mouse = Mouse::default();
    let mut talk = greeted(&mouse);
    // Pairing, factory reset, the upgrade mode, another profile, the left button, a macro, and no report at all.
    let left = {
        let mut report = sealed(7, &[1, 2, 0, 0x52]);
        report[4] = 0x60;
        report[16] = report[16].wrapping_sub(0x60);
        report
    };
    let never = [5, 6, 9, 0x0D, 0x0F, 0x13, 0x5A].map(|c| sealed(c, &[]));
    for report in never
        .into_iter()
        .chain([left, vec![8; 17], vec![1, 0, 0], vec![0; 64]])
    {
        assert_eq!(
            talk.ask(&report),
            Some(Err(Refusal::NotAllowed)),
            "{report:x?}"
        );
    }
    assert_eq!(mouse.with(|m| (m.opened, m.sent.len())), (0, 0));
    // Allowed as it is, but for mice of the other protocol: the battery, as a mouse behind 373B:1216 is asked for it.
    let mut other = vec![8, 0, 0x72, 1, 0, 0, 7];
    other.resize(64, 0);
    let sum = other.iter().skip(2).fold(0, |a: u8, b| a.wrapping_add(*b));
    for check in 0..=u8::MAX {
        other[1] = sum.wrapping_add(check);
        assert_eq!(talk.ask(&other), Some(Err(Refusal::NotAllowed)));
    }
    // Allowed for a device of another family: a keyboard with VIA is asked for its version so.
    let mut via = vec![0; 33];
    via[1] = 1;
    assert!(Frame::new(Family::Via, via.clone()).is_ok());
    assert_eq!(talk.ask(&via), Some(Err(Refusal::NotAllowed)));
    assert_eq!(mouse.with(|m| m.opened), 0);
    // It goes on for what may be sent.
    mouse.with(|m| m.says.push_back(sealed(BATTERY, &[80, 0, 0, 0])));
    assert!(matches!(talk.ask(&sealed(BATTERY, &[])), Some(Ok(r)) if r.len() == 17));
}

#[test]
fn what_means_nothing_ends_it() {
    let mouse = Mouse::default();
    for hello in [
        vec![0; 37],
        vec![0xFF; 37],
        b"\x01\x37\x3b\x10\x1b\x05/etc/"
            .iter()
            .copied()
            .chain([0; 26])
            .collect(),
    ] {
        let mut talk = start(&mouse, QUICK);
        talk.pipe.write_all(&hello).unwrap();
        assert_eq!(talk.answer(), Some(Err(Refusal::Unknown)), "{hello:x?}");
        assert!(talk.ended());
    }
    // Far too much: it reads one block of it, and stops.
    let mut talk = greeted(&mouse);
    talk.pipe.write_all(&[0xFF; 20 * QUESTION]).unwrap();
    assert_eq!(talk.answer(), Some(Err(Refusal::Unknown)));
    assert!(talk.ended());
    assert_eq!(mouse.with(|m| m.opened), 0);
}

#[test]
fn it_ends_when_nobody_asks_and_when_the_other_side_is_gone() {
    let mouse = Mouse::default();
    // Half a block, and then nothing.
    let mut talk = start(&mouse, QUICK);
    talk.pipe.write_all(&[1, 2, 3]).unwrap();
    assert!(talk.ended());
    let mut talk = greeted(&mouse);
    assert!(talk.ended());
    let mut talk = greeted(&mouse);
    talk.pipe.shutdown(std::net::Shutdown::Both).unwrap();
    assert!(talk.ended());
    // And after its whole time, however busy it is kept.
    let short = Limits {
        whole: Duration::from_millis(300),
        ..QUICK
    };
    let mut talk = start(&mouse, short);
    talk.hello().unwrap().unwrap();
    let mut questions = 0;
    while questions < 100
        && Question::new(&sealed(9, &[])).is_ok_and(|q| talk.pipe.write_all(&q.bytes()).is_ok())
    {
        if talk.answer().is_none() {
            break;
        }
        questions += 1;
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(questions < 100, "it ended");
}

#[test]
fn a_mouse_that_is_not_there_is_said_and_that_is_all() {
    let mouse = Mouse::default();
    mouse.with(|m| m.gone = true);
    let mut talk = start(&mouse, QUICK);
    assert_eq!(talk.hello(), Some(Err(Refusal::Unplugged)));
    assert!(talk.ended());
    // Ids of no list: refused without a look.
    let mut talk = start(&mouse, QUICK);
    let hello = Hello::new((0x3554, 1), "1-4").unwrap();
    talk.pipe.write_all(&hello.bytes()).unwrap();
    assert_eq!(talk.answer(), Some(Err(Refusal::NotListed)));
    assert!(talk.ended());
    // Unplugged between two questions.
    mouse.with(|m| m.gone = false);
    let mut talk = greeted(&mouse);
    mouse.with(|m| m.gone = true);
    assert_eq!(
        talk.ask(&sealed(BATTERY, &[])),
        Some(Err(Refusal::Unplugged))
    );
}

// The program itself, as it is installed, with no such mouse on this computer.
#[test]
fn the_program_takes_no_argument_and_says_nothing_but_its_answer() {
    use std::process::{Command, Stdio};
    let program = env!("CARGO_BIN_EXE_mouse-helper");
    let run = |args: &[&str], input: &[u8]| {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // It may be gone before it reads.
        let _ = child.stdin.take().unwrap().write_all(input);
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.stderr, b"");
        out.stdout
    };
    let hello = Hello::new((0x373B, 0x101B), "99-99").unwrap().bytes();
    let answer: [u8; ANSWER] = run(&[], &hello).try_into().unwrap();
    assert_eq!(read_answer(&answer), Ok(Err(Refusal::Unplugged)));
    assert_eq!(run(&["/dev/hidraw0"], &hello), b"");
    assert_eq!(run(&[], b""), b"");
}

// As `pkexec` starts it, with all rights when the tests have them.
#[test]
fn before_it_reads_it_gives_away_its_rights_and_what_it_inherited() {
    use std::process::{Command, Stdio};
    let program = env!("CARGO_BIN_EXE_mouse-helper");
    let mut child = Command::new("/bin/sh")
        .args(["-c", "exec \"$0\" 7>&2 9<&0 2>/dev/null", program])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The end of this pipe comes when nobody has it open any more, and the program still runs.
    let mut rest = Vec::new();
    child.stderr.take().unwrap().read_to_end(&mut rest).unwrap();
    assert_eq!((rest, child.try_wait().unwrap()), (Vec::new(), None));
    let had = status(std::process::id());
    let until = Instant::now() + Duration::from_secs(5);
    let none = "0000000000000000";
    let now = loop {
        let now = status(child.id());
        if now("CapPrm") == none && now("NoNewPrivs") == "1" || Instant::now() > until {
            break now;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    for set in ["CapInh", "CapPrm", "CapEff", "CapAmb"] {
        assert_eq!(now(set), none, "{set}");
    }
    // Only who has a capability can take one out of this set.
    if had("CapPrm") != none {
        assert_eq!(now("CapBnd"), none);
    }
    assert_eq!(
        (now("NoNewPrivs"), now("Umask")),
        ("1".into(), "0077".into())
    );
    // Its input, twice inherited, is closed too: it ends.
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
}

/// The lines of `/proc/<pid>/status`, by name.
fn status(pid: u32) -> impl Fn(&str) -> String {
    let all = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
    move |name| {
        let line = all
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'));
        line.unwrap().trim().to_owned()
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig { cases: 64, failure_persistence: None, ..Default::default() })]
    // A right greeting and then anything, or anything at all.
    #[test]
    fn whatever_is_written_to_it_nothing_is_sent_and_it_ends(
        greeted in proptest::bool::ANY,
        bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..400),
    ) {
        let mouse = Mouse::default();
        let (mut pipe, theirs) = UnixStream::pair().unwrap();
        if greeted {
            pipe.write_all(&Hello::new((0x373B, 0x101B), "1-4").unwrap().bytes()).unwrap();
        }
        pipe.write_all(&bytes).unwrap();
        pipe.shutdown(std::net::Shutdown::Write).unwrap();
        let mut said = Vec::new();
        serve(theirs, &mut said, &mouse, QUICK);
        proptest::prop_assert_eq!(said.len() % ANSWER, 0);
        proptest::prop_assert!(said.len() <= 8 * ANSWER);
        proptest::prop_assert_eq!(mouse.with(|m| (m.opened, m.sent.len())), (0, 0));
    }
}
