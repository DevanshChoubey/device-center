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

use dc_api::{DeviceSnapshot, FIND_EFFECT};
use dc_core::{Brand, DeviceClass, DeviceId};

use super::{NEEDS_TERMINAL, confirm, start_of};
use crate::args::Cli;
use crate::pair::{Interrupt, Terminal};
use clap::Parser as _;

/// Answers from a script; reading past it never answers (a test that needs an answer gives one).
struct Fake {
    lines: VecDeque<io::Result<String>>,
    out: String,
}

impl Fake {
    fn answering(lines: Vec<io::Result<String>>) -> Self {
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

fn never() -> Interrupt<'static> {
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
