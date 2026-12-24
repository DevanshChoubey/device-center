//! Prints the program in front each time it changes, for trying a desktop by hand:
//! `cargo run -p dc-desktop --example front -- 10` watches for ten seconds.
#![allow(clippy::print_stdout, reason = "it is a program that prints")]

use std::sync::Arc;
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use dc_desktop::front::Front;

fn main() {
    let seconds = std::env::args().nth(1).and_then(|s| s.parse().ok());
    let end = Instant::now().checked_add(Duration::from_secs(seconds.unwrap_or(10)));
    let (changed, woken) = sync_channel(1);
    let front = Front::start(Arc::new(move || {
        let _full = changed.try_send(());
    }));
    let mut state = None;
    while let Some(left) = end.and_then(|e| e.checked_duration_since(Instant::now())) {
        if state != Some(front.state()) {
            state = Some(front.state());
            println!("{:?}", front.state());
        }
        if let Some(program) = front.take() {
            println!("in front: {program}");
        }
        let _timeout = woken.recv_timeout(left);
    }
}
