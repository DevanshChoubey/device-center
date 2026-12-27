//! Says when a program starts and ends, and what the looking cost, for trying a system by hand:
//! `cargo run --release -p dc-desktop --example running -- 60 quake 620` looks for a program and a game of Steam for a minute.
#![allow(clippy::print_stdout, reason = "it is a program that prints")]

use std::sync::Arc;
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use dc_desktop::running::{Running, Sign};

fn main() {
    let mut words = std::env::args().skip(1);
    let seconds = words.next().and_then(|s| s.parse().ok()).unwrap_or(60);
    let names: Vec<String> = words.collect();
    let sign = |name: &String| match name.parse() {
        Ok(number) => Sign::Steam {
            number,
            folder: name.clone(),
        },
        Err(_) => Sign::Program(name.clone()),
    };
    let end = Instant::now().checked_add(Duration::from_secs(seconds));
    let (changed, woken) = sync_channel(1);
    let running = Running::start(
        names.iter().map(sign).collect(),
        Arc::new(move || {
            let _full = changed.try_send(());
        }),
    );
    while let Some(left) = end.and_then(|e| e.checked_duration_since(Instant::now())) {
        if let Some(now) = running.take() {
            let now: Vec<_> = now.iter().filter_map(|at| names.get(*at)).collect();
            println!("{:?}, running: {now:?}", running.state());
        }
        let _timeout = woken.recv_timeout(left);
    }
    // Linux: the time all threads of this program used the processor, in ticks of 10 ms.
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        let mut fields = stat.rsplit(") ").next().unwrap_or_default().split(' ');
        println!(
            "ticks: user {:?}, system {:?}",
            fields.nth(11),
            fields.next()
        );
    }
}
