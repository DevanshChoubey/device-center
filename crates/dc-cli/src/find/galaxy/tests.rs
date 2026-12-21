//! The Galaxy start on a scripted terminal and a replayed device: a yes sends one start, and
//! whatever ends the wait sends one stop; no yes sends nothing.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test helpers outside #[test] functions"
)]

use std::io;
use std::time::Duration;

use clap::Parser as _;
use dc_api::ApiError;
use tokio::time::sleep;

use super::{DECLINED, NEEDS_TERMINAL, run_with, start_of};
use crate::NOT_CONFIRMED;
use crate::args::Cli;
use crate::find::tests::{Fake, never, replayed, sent};
use crate::pair::Interrupt;

// provenance: derived-upstream, dc-api's `buds_pro_init_derived.txt` (BudsLink c7d169b) with the wear
// byte 0x22, both earbuds idle, or 0x12, the left one worn (GalaxyBudsEarDetectionState).
const HEAD: &str = "# provenance: derived-upstream\n# model: Galaxy Buds Pro\n\
# address: 02:00:00:00:00:01\n# name: Pocket Buds\n0 out fd 03 00 61 87 7c dd\n40 in ";
const IDLE: &str = "fd 28 00 61 09 00 48 41 01 00 22 28 00 03 00 21 02 00 00 00 00 00 00 00 00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 ef 94 dd";
const WORN: &str = "fd 28 00 61 09 00 48 41 01 00 12 28 00 03 00 21 02 00 00 00 00 00 00 00 00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 47 30 dd";
const INIT_END: &str = "\n41 out fd 06 00 88 01 01 22 da 58 dd\n41 out fd 03 00 26 a4 44 dd\n";
// provenance: BudsLink a7fce99 galaxyBudsSocket.js:889-899; GalaxyBudsClient 9896f5e
// SppMessageEnums.cs:190-191 and SppMessageReceiver.cs:79-80 (the earbuds' own 161); Gadgetbridge
// a0948ee GalaxyBudsProtocol.java:321-324. CRCs by an independent script.
const START: &str = "fd 03 00 a0 ea b5 dd";
const STOP: &str = "fd 03 00 a1 cb a5 dd";

fn device(status: &str, tail: &str) -> String {
    format!("{HEAD}{status}{INIT_END}{tail}")
}

fn typed(lines: &[&str]) -> Fake {
    Fake::answering(lines.iter().map(|l| Ok((*l).to_owned())).collect())
}

fn started_and_stopped() -> String {
    device(
        IDLE,
        &format!("1000 out {START}\n1000 out {STOP}\n1100 in {STOP}\n"),
    )
}

#[tokio::test(start_paused = true)]
async fn enter_after_a_yes_stops_the_beeping() {
    let (m, records) = replayed(&started_and_stopped()).await;
    let s = m.devices()[0].clone();
    let before = sent(&records).len();
    let mut t = typed(&["y", ""]);
    assert_eq!(run_with(&m, &s, &mut t, never()).await, Ok(0));
    assert_eq!(sent(&records)[before..], [START, STOP]);
    assert!(
        t.out.contains("Take them out of your ears first."),
        "{}",
        t.out
    );
    assert!(t.out.contains("cannot show whether they beep"), "{}", t.out);
    assert!(
        t.out.ends_with("The earbuds say they stopped.\n"),
        "{}",
        t.out
    );
}

// The end of input and Ctrl-C end the wait too: nobody is left to stop them later.
#[tokio::test(start_paused = true)]
async fn the_end_of_input_and_ctrl_c_stop_it_too() {
    for ctrl_c in [false, true] {
        let (m, records) = replayed(&started_and_stopped()).await;
        let s = m.devices()[0].clone();
        let before = sent(&records).len();
        let mut lines = vec![Ok("yes".to_owned())];
        let interrupt = if ctrl_c {
            Interrupt::new(sleep(Duration::from_secs(20)))
        } else {
            lines.push(Err(io::ErrorKind::UnexpectedEof.into()));
            never()
        };
        let mut t = Fake::answering(lines);
        assert_eq!(run_with(&m, &s, &mut t, interrupt).await, Ok(0));
        assert_eq!(sent(&records)[before..], [START, STOP], "ctrl_c {ctrl_c}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_with_no_answer_says_how_to_stop_again() {
    let text = device(IDLE, &format!("1000 out {START}\n1000 out {STOP}\n"));
    let (m, _records) = replayed(&text).await;
    let s = m.devices()[0].clone();
    let mut t = typed(&["y", ""]);
    assert_eq!(run_with(&m, &s, &mut t, never()).await, Ok(NOT_CONFIRMED));
    let hint = format!("run `dcx set {} find stop`", s.id.short());
    assert!(t.out.contains(&hint), "{}", t.out);
}

#[tokio::test(start_paused = true)]
async fn no_yes_sends_nothing() {
    let (m, records) = replayed(&device(IDLE, "")).await;
    let s = m.devices()[0].clone();
    let before = sent(&records);
    let mut t = typed(&["n"]);
    assert_eq!(run_with(&m, &s, &mut t, never()).await, Ok(DECLINED));
    let mut t = typed(&["y"]);
    let fired = Interrupt::new(std::future::ready(()));
    assert_eq!(run_with(&m, &s, &mut t, fired).await, Ok(DECLINED));
    sleep(Duration::from_secs(3)).await;
    assert_eq!(sent(&records), before);
}

#[tokio::test(start_paused = true)]
async fn a_worn_earbud_refuses_the_start() {
    let (m, records) = replayed(&device(WORN, "")).await;
    let s = m.devices()[0].clone();
    let before = sent(&records);
    let mut t = typed(&["y", ""]);
    let answer = run_with(&m, &s, &mut t, never()).await;
    assert!(
        matches!(answer, Err(ApiError::NotSupported { reason }) if reason.contains("in your ear")),
        "{answer:?}"
    );
    sleep(Duration::from_secs(3)).await;
    assert_eq!(sent(&records), before);
}

// The OPPO form is not taken for this one, and a stop is an ordinary set.
#[test]
fn only_a_galaxy_start_asks_here() {
    let parse = |args: &[&str]| Cli::try_parse_from(args).unwrap();
    let start = parse(&["dcx", "set", "Pocket Buds", "find", "start"]);
    assert_eq!(start_of(&start.command), Some("Pocket Buds"));
    assert_eq!(crate::find::start_of(&start.command), None);
    for args in [
        &["dcx", "set", "Pocket Buds", "find", "stop"][..],
        &["dcx", "set", "Pocket Buds", "oppo", "find", "start"],
    ] {
        assert_eq!(start_of(&parse(args).command), None, "{args:?}");
    }
    assert!(NEEDS_TERMINAL.contains("nothing was sent"));
}
