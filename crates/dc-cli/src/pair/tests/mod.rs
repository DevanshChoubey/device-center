//! Tests of `dcx scan` and `dcx pair` on a scripted radio, a scripted terminal and tokio's paused
//! clock.
//!
//! Provenance: radio scripts are ours (a scripted radio is not a device). Expected copy comes from
//! the approved mock (`design/mock/index.html:<line>, commit ad7aa27`) and the Galaxy plan's Task
//! 12 copy table and rulings (6, 12, 16, 17, 20, 21), never from this crate's output. Model names
//! are derived-upstream (BudsLink c7d169b, via the model tables).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] functions"
)]

mod confirm;
mod interrupts;
mod prompts;
mod result;
mod scanning;

use std::collections::VecDeque;
use std::future::pending;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use dc_api::testing::{
    self, AdapterState, BtAddr, Expect, FakeRadio, GALAXY_MEP_UUID, Nearby, PairScript, PairStep,
    RadioScript, SPP_UUID, ScanEvent, Uuid128, start_on,
};
use dc_api::{DeviceManager, ManagerConfig, Prompt, Repaint};
use dc_core::{Clock, Timestamp};
use tokio::runtime::Handle;
use tokio::time::{Instant, sleep};

use super::run::run_pair_with;
use super::{Interrupt, Terminal, run_scan_with};

/// A scan step far in the future, so a script's scan channel stays open for the whole test.
const HOLD: u64 = 3_000_000_000;
const AUDIO_VIDEO: Option<u32> = Some(0x0024_0404);
/// A computer's class: not audio.
const COMPUTER: Option<u32> = Some(0x0000_0104);

/// mock :1197-1200: the five facts, then the question.
const FACTS: &str = "Device    Galaxy Buds Pro\n\
Model     Likely Samsung Galaxy Buds Pro (from its name)\n\
Controls  Only if it is confirmed as that model once paired. Untested on hardware.\n\
Part      Whole device\n\
Effect    Pairs it with this computer, marks it trusted and connects it. You can unpair it later.\n\
Pair Galaxy Buds Pro with this computer? [y/N] ";

/// One scripted read.
enum Step {
    /// This line, at once.
    Line(String),
    /// This line, after this many milliseconds.
    After(u64, String),
    /// Never answers.
    Hang,
    /// End of input.
    Eof,
}

/// A terminal that answers from a script and records what is printed. Reading with nothing
/// scripted panics: an unexpected extra question is a failure, never a silent "no".
struct Fake {
    tty: bool,
    steps: VecDeque<Step>,
    out: String,
    err: String,
}

impl Fake {
    fn answering(lines: &[&str]) -> Self {
        Self::with(lines.iter().map(|l| Step::Line((*l).to_owned())).collect())
    }

    fn with(steps: Vec<Step>) -> Self {
        Self {
            tty: true,
            steps: steps.into(),
            out: String::new(),
            err: String::new(),
        }
    }

    /// Everything printed, either stream.
    fn all(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
}

impl Terminal for Fake {
    fn is_tty(&self) -> bool {
        self.tty
    }

    // Cancel-safe: a step is taken only when its answer is given.
    async fn read_line(&mut self) -> io::Result<String> {
        let wait = match self.steps.front() {
            None => panic!("the terminal was read with no answer scripted"),
            Some(Step::Hang) => {
                pending::<()>().await;
                0
            }
            Some(Step::After(ms, _)) => *ms,
            Some(Step::Line(_) | Step::Eof) => 0,
        };
        if wait > 0 {
            sleep(Duration::from_millis(wait)).await;
        }
        match self.steps.pop_front() {
            Some(Step::Line(l) | Step::After(_, l)) => Ok(l),
            Some(Step::Hang | Step::Eof) | None => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }

    fn write(&mut self, s: &str) -> io::Result<()> {
        self.out.push_str(s);
        Ok(())
    }

    fn write_err(&mut self, s: &str) -> io::Result<()> {
        self.err.push_str(s);
        Ok(())
    }
}

fn addr(n: u8) -> BtAddr {
    BtAddr([2, 0, 0, 0, 0, n])
}

fn nearby(n: u8, name: &str, class: Option<u32>, paired: bool) -> Nearby {
    Nearby {
        addr: addr(n),
        name: Some(name.to_owned()),
        class,
        uuids: Vec::new(),
        modalias: None,
        appearance: None,
        paired,
    }
}

fn found(n: u8, name: &str, class: Option<u32>, paired: bool) -> (u64, ScanEvent) {
    (0, ScanEvent::Found(nearby(n, name, class, paired)))
}

/// A radio whose scan stays open: `scan` plus the hold step.
fn radio(
    scan: Vec<(u64, ScanEvent)>,
    pairs: Vec<(BtAddr, Vec<(u64, PairStep)>)>,
) -> Arc<FakeRadio> {
    let mut scan = scan;
    scan.push((HOLD, ScanEvent::Stopped));
    radio_with(Vec::new(), scan, pairs)
}

/// A radio with exactly these lists (the scan ends when its list does).
fn radio_with(
    adapter: Vec<(u64, AdapterState)>,
    scan: Vec<(u64, ScanEvent)>,
    pairs: Vec<(BtAddr, Vec<(u64, PairStep)>)>,
) -> Arc<FakeRadio> {
    testing::radio(RadioScript {
        adapter,
        scan,
        pairs: pairs
            .into_iter()
            .map(|(a, steps)| (a, PairScript { steps }))
            .collect(),
        paired: Vec::new(),
    })
}

fn start(transport: Arc<FakeRadio>) -> DeviceManager {
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let repaint: Repaint = Arc::new(|| {});
    start_on(
        &Handle::current(),
        transport,
        clock,
        repaint,
        ManagerConfig::new([7; 32]),
    )
}

fn galaxy_uuids() -> Vec<Uuid128> {
    vec![GALAXY_MEP_UUID, SPP_UUID]
}

/// Bond, trust, connect, then resolve the services `resolve_after_ms` later (`None`: never).
fn bond(uuids: Vec<Uuid128>, resolve_after_ms: Option<u64>) -> Vec<(u64, PairStep)> {
    let mut steps = vec![
        (0, PairStep::Uuids(uuids)),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(Some(0))),
    ];
    if let Some(ms) = resolve_after_ms {
        steps.push((ms, PairStep::ServicesResolved));
    }
    steps
}

fn buds_radio(pair: Vec<(u64, PairStep)>) -> Arc<FakeRadio> {
    radio(
        vec![found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false)],
        vec![(addr(1), pair)],
    )
}

/// A prompt, then the bond (after 1 s, as a device keeps showing its code before it bonds).
fn prompt_steps(prompt: Prompt, expect: Expect) -> Vec<(u64, PairStep)> {
    let mut steps = vec![(0, PairStep::Prompt { prompt, expect })];
    steps.extend(bond(galaxy_uuids(), Some(0)));
    if let Some((delay, _)) = steps.get_mut(2) {
        *delay = 1000;
    }
    steps
}

/// The short ids the manager gives the rows of a scan, by name, once `expected` rows are listed.
async fn ids(m: &DeviceManager, expected: usize) -> Vec<(String, String)> {
    let mut scan = m.scan();
    loop {
        if scan.view().rows.len() >= expected {
            break;
        }
        scan.changed().await;
    }
    scan.view()
        .rows
        .iter()
        .map(|r| (r.name.clone().unwrap_or_default(), r.id.short()))
        .collect()
}

fn never<'a>() -> Interrupt<'a> {
    Interrupt::new(pending())
}

/// Ctrl-C `ms` milliseconds from now.
fn ctrl_c_in<'a>(ms: u64) -> Interrupt<'a> {
    Interrupt::new(sleep(Duration::from_millis(ms)))
}

async fn pair(m: &DeviceManager, target: &str, t: &mut Fake) -> u8 {
    run_pair_with(m, target, t, never()).await
}

async fn scan_for(m: &DeviceManager, seconds: u64, all: bool, t: &mut Fake) -> u8 {
    run_scan_with(m, seconds, all, t, never()).await
}

// derived-upstream: opoBuds/deviceConfigs/OnePlusBuds4.js and RealmeBudsAir7.js (`name` starts
// with the brand), c7d169b.
#[test]
fn brand_labels_name_the_oppo_family_brands() {
    assert_eq!(super::brand_label(dc_core::Brand::OnePlus), "OnePlus");
    assert_eq!(super::brand_label(dc_core::Brand::Realme), "Realme");
}
