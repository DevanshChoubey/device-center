//! The find-my-earbuds question on a scripted terminal: only a typed yes makes a confirmation,
//! and only for this device and [`FIND_EFFECT`].
//!
//! Provenance: the facts' layout is `dcx pair`'s (design/mock/index.html:1200, commit ad7aa27);
//! the Effect sentence and Part are ours (no mock shows this dialog). The model name is
//! derived-upstream (BudsLink c7d169b, via the model table). Snapshots are synthetic.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] functions"
)]

use std::collections::VecDeque;
use std::future::pending;
use std::io;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_api::frames::{FrameDirection, FrameRecord, FrameSink};
use dc_api::testing::{self, ReplayOptions, start_on};
use dc_api::{
    ApiError, DeviceManager, DeviceSnapshot, FIND_EFFECT, ManagerConfig, Repaint, Ticket,
    WriteOutcome,
};
use dc_core::{Brand, Clock, DeviceClass, DeviceId, Timestamp};
use tokio::runtime::Handle;
use tokio::time::{Instant, sleep};

use super::{NEEDS_TERMINAL, confirm, outcome_line, run_start_with, start_of, stop_after_wait};
use crate::args::Cli;
use crate::pair::{Interrupt, Terminal};
use clap::Parser as _;

/// Answers from a script; reading past it never answers (a test that needs an answer gives one).
pub(super) struct Fake {
    lines: VecDeque<io::Result<String>>,
    pub(super) out: String,
}

impl Fake {
    pub(super) fn answering(lines: Vec<io::Result<String>>) -> Self {
        Self {
            lines: lines.into(),
            out: String::new(),
        }
    }
}

impl Terminal for Fake {
    fn is_tty(&self) -> bool {
        true
    }

    async fn read_line(&mut self) -> io::Result<String> {
        match self.lines.pop_front() {
            Some(line) => line,
            None => pending().await,
        }
    }

    fn write(&mut self, s: &str) -> io::Result<()> {
        self.out.push_str(s);
        Ok(())
    }

    fn write_err(&mut self, s: &str) -> io::Result<()> {
        self.out.push_str(s);
        Ok(())
    }
}

fn buds() -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([1; 16]),
        Some("Studio Cans".to_owned()),
        Some("Buds Air 7"),
        Some(DeviceClass::Headphones),
    );
    s.brand = Some(Brand::Realme);
    s
}

pub(super) fn never() -> Interrupt<'static> {
    Interrupt::new(pending())
}

// mock :1197-1200's layout: the facts, then the question.
const ASKED: &str = "Device    Studio Cans\n\
Model     Buds Air 7\n\
Part      Both earbuds\n\
Effect    Both earbuds play a loud tone until you stop it. Take them out of your ears first.\n\
Ring Studio Cans now? [y/N] ";

#[tokio::test(start_paused = true)]
async fn a_yes_makes_a_confirmation_for_this_device_and_find() {
    for answer in ["y", "yes", " YES "] {
        let mut t = Fake::answering(vec![Ok(answer.to_owned())]);
        let c = confirm(&buds(), &mut t, never()).await.unwrap();
        assert_eq!(c.device(), buds().id);
        assert_eq!(c.effect(), FIND_EFFECT);
        assert_eq!(c.model(), Some("Buds Air 7"));
        assert_eq!(t.out, ASKED);
    }
}

#[tokio::test(start_paused = true)]
async fn anything_but_yes_makes_none() {
    for answer in [
        Ok(String::new()),
        Ok("n".to_owned()),
        Ok("yep".to_owned()),
        Err(io::ErrorKind::UnexpectedEof.into()),
    ] {
        let mut t = Fake::answering(vec![answer]);
        assert!(confirm(&buds(), &mut t, never()).await.is_none());
        assert_eq!(t.out, format!("{ASKED}\n"));
    }
}

// Ctrl-C wins, even over a yes that is already typed.
#[tokio::test(start_paused = true)]
async fn ctrl_c_makes_none() {
    let mut t = Fake::answering(vec![Ok("y".to_owned())]);
    let fired = Interrupt::new(std::future::ready(()));
    assert!(confirm(&buds(), &mut t, fired).await.is_none());
    let mut t = Fake::answering(Vec::new());
    let later = Interrupt::new(tokio::time::sleep(std::time::Duration::from_secs(3)));
    assert!(confirm(&buds(), &mut t, later).await.is_none());
}

// Only a start for both earbuds asks; a stop is an ordinary set, and a start for one earbud is
// refused by `dcx set` as usual.
#[test]
fn only_a_start_for_both_earbuds_asks() {
    let parse = |args: &[&str]| Cli::try_parse_from(args).unwrap();
    let start = parse(&["dcx", "set", "Studio Cans", "oppo", "find", "start"]);
    assert_eq!(start_of(&start.command), Some("Studio Cans"));
    let both = parse(&[
        "dcx",
        "set",
        "Studio Cans",
        "oppo",
        "find",
        "start",
        "--part",
        "both",
    ]);
    assert_eq!(start_of(&both.command), Some("Studio Cans"));
    for args in [
        &["dcx", "set", "Studio Cans", "oppo", "find", "stop"][..],
        &[
            "dcx",
            "set",
            "Studio Cans",
            "oppo",
            "find",
            "start",
            "--part",
            "left",
        ],
        &["dcx", "set", "Studio Cans", "oppo", "game-mode", "on"],
    ] {
        assert_eq!(start_of(&parse(args).command), None, "{args:?}");
    }
    assert!(NEEDS_TERMINAL.contains("nothing was sent"));
}

/// dc-api's Air 7 init (derived-upstream, BudsLink c7d169b) with the handshake answer of a Buds
/// Air7 Pro capture (hakimifr/realme-buds tests/test_real_capture.py:17-19, b8122f9), which sets
/// bit 5 (find, derived-private: PN-OPPO-421) and bits 29 and 34, so the init also reads the
/// custom equalizer list and the dual connection list (synthetic answers, as `tests/cli.rs`
/// `air7_with_bitmap`); then the start `0400 01` at 1000 ms, acknowledged `8400 00`
/// (PN-OPPO-420). The replay checks every frame sent against it.
fn air7_find() -> String {
    let init = include_str!("../../../dc-api/tests/fixtures/oppo_air7_init_derived.txt");
    let handshake = "10 in aa 10 00 00 00 81 01 09 00 00 bf 4f 5a e6 65 dc 40 04";
    let reads = "180 out aa 07 00 00 22 01 0a 00 00\n\
                 190 in aa 16 00 00 22 81 0a 0f 00 00 01 00 fa 06 04 01 43 02 3e 00 fa 80 3e 06\n\
                 200 out aa 07 00 00 12 01 0b 00 00\n\
                 210 in aa 1e 00 00 12 81 0b 17 00 00 01 21 00 00 00 00 02 0e 02 01 0b 44 65 73 6b \
                 20 4c 61 70 74 6f 70\n";
    let mut text: String = init
        .lines()
        .map(|l| {
            if l.starts_with("10 in ") {
                format!("{handshake}\n")
            } else if l.starts_with("170 in ") {
                format!("{l}\n{reads}")
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    text.push_str(
        "1000 out aa 08 00 00 00 04 0c 01 00 01\n1010 in aa 08 00 00 00 84 0c 01 00 00\n",
    );
    text
}

/// A manager on the replayed Air 7, every frame it sends recorded, once the init is over.
async fn air7() -> (DeviceManager, Arc<Mutex<Vec<FrameRecord>>>) {
    replayed(&air7_find()).await
}

/// A manager on the device of `text`, every frame it sends recorded, after one second.
pub(super) async fn replayed(text: &str) -> (DeviceManager, Arc<Mutex<Vec<FrameRecord>>>) {
    let records = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&records);
    let sink = FrameSink::new(move |r: &FrameRecord| into.lock().unwrap().push(r.clone()));
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let repaint: Repaint = Arc::new(|| {});
    let config = ManagerConfig {
        frames: Some(sink),
        ..ManagerConfig::new([7; 32])
    };
    let transport = testing::recorded(text, ReplayOptions::default()).unwrap();
    let m = start_on(&Handle::current(), transport, clock, repaint, config);
    sleep(Duration::from_millis(1000)).await;
    (m, records)
}

/// The frames sent so far, as hex.
pub(super) fn sent(records: &Mutex<Vec<FrameRecord>>) -> Vec<String> {
    records
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.direction == FrameDirection::ToDevice)
        .map(|r| {
            r.bytes
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

async fn answer(ticket: &Ticket<WriteOutcome>) -> Result<WriteOutcome, ApiError> {
    loop {
        if let Some(answer) = ticket.poll() {
            return answer;
        }
        sleep(Duration::from_millis(10)).await;
    }
}

// No, the end of input and Ctrl-C send nothing: not a frame more than the init's.
#[tokio::test(start_paused = true)]
async fn no_answer_but_yes_sends_a_frame() {
    let (m, records) = air7().await;
    let s = m.devices()[0].clone();
    let before = sent(&records);
    assert_ne!(before.len(), 0, "the init sent its requests");
    let mut no = Fake::answering(vec![Ok("n".to_owned())]);
    assert!(run_start_with(&m, &s, &mut no, never()).await.is_none());
    let mut eof = Fake::answering(vec![Err(io::ErrorKind::UnexpectedEof.into())]);
    assert!(run_start_with(&m, &s, &mut eof, never()).await.is_none());
    let mut typed = Fake::answering(vec![Ok("y".to_owned())]);
    let fired = Interrupt::new(std::future::ready(()));
    assert!(run_start_with(&m, &s, &mut typed, fired).await.is_none());
    sleep(Duration::from_millis(3000)).await;
    assert_eq!(sent(&records), before);
}

// A yes sends the start once, `0400 01` with the next sequence number (`0c`), and the
// acknowledgement confirms it; nothing is sent after it.
#[tokio::test(start_paused = true)]
async fn a_yes_sends_the_start_once() {
    let (m, records) = air7().await;
    let s = m.devices()[0].clone();
    let before = sent(&records);
    let mut yes = Fake::answering(vec![Ok("y".to_owned())]);
    let ticket = run_start_with(&m, &s, &mut yes, never()).await.unwrap();
    assert_eq!(answer(&ticket).await, Ok(WriteOutcome::Confirmed));
    sleep(Duration::from_millis(5000)).await;
    let after = sent(&records);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert_eq!(after.last().unwrap(), "aa 08 00 00 00 04 0c 01 00 01");
}

// The session stops the sound when it closes, so `dcx` holds it open until Enter, the end of input
// or Ctrl-C, and then sends one stop, `0400 00`.
// provenance: the start's frame above (derived-private: PN-OPPO-420) with the next sequence number
// and the stop's byte, as dc-api's `session/oppo/tests/find.rs`.
#[tokio::test(start_paused = true)]
async fn the_sound_goes_on_until_the_person_ends_it_then_one_stop_is_sent() {
    const STOP: &str = "aa 08 00 00 00 04 0d 01 00 00";
    let text = format!(
        "{}20000 out {STOP}\n20010 in aa 08 00 00 00 84 0d 01 00 00\n",
        air7_find()
    );
    for end in ["enter", "end of input", "ctrl-c"] {
        let (m, records) = replayed(&text).await;
        let s = m.devices()[0].clone();
        let mut yes = Fake::answering(vec![Ok("y".to_owned())]);
        let ticket = run_start_with(&m, &s, &mut yes, never()).await.unwrap();
        let started = answer(&ticket).await.unwrap();
        let before = sent(&records).len();
        sleep(Duration::from_secs(20)).await;
        assert_eq!(sent(&records).len(), before, "{end}: no stop on its own");
        let (lines, interrupt) = match end {
            "enter" => (vec![Ok(String::new())], never()),
            "end of input" => (vec![Err(io::ErrorKind::UnexpectedEof.into())], never()),
            _ => (Vec::new(), Interrupt::new(sleep(Duration::from_secs(5)))),
        };
        let mut t = Fake::answering(lines);
        let code = stop_after_wait(&m, &s, &mut t, interrupt, started).await;
        assert_eq!(code, Ok(0), "{end}");
        assert_eq!(sent(&records)[before..], [STOP], "{end}");
        assert!(
            t.out.ends_with("The earbuds acknowledged the stop.\n"),
            "{end}: {}",
            t.out
        );
    }
}

// The earbuds report no ringing state (derived-private: PN-OPPO-420: the reply is `8400 00` and
// nothing more), and the realme Buds T200 Lite and T200x list the command and play no tone. So an
// acknowledgement says only that: never that they ring (rule A1). The exit codes stay: 0 for an
// acknowledgement, 3 for none.
#[test]
fn an_acknowledged_start_never_says_the_earbuds_ring() {
    let (line, code) = outcome_line(WriteOutcome::Confirmed);
    assert_eq!(
        line,
        "The earbuds acknowledged the start. They report no ringing state, so this cannot show \
         whether they ring. Press Enter to stop."
    );
    assert_eq!(code, 0);
    assert!(!line.contains("playing"), "{line}");
    let (line, code) = outcome_line(WriteOutcome::NotConfirmed);
    assert_eq!(
        line,
        "Not confirmed: the earbuds did not acknowledge it, so they may or may not be ringing. It \
         is not sent again. Press Enter to stop."
    );
    assert_eq!(code, crate::NOT_CONFIRMED);
}
