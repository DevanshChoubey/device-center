//! `dc scan` and `dc pair`: list nearby devices and pair one, confirmed as the app confirms it.
//!
//! The runners take an injected [`Terminal`], so tests need no pseudo-terminal and no test flag
//! ships. Pairing is a sensitive action (rule A4): `dc pair` names Device, Model, Controls, Part
//! and Effect before it asks, and refuses without a terminal.

use std::fmt::Write as _;
use std::io::{self, IsTerminal as _, Write as _};
use std::pin::pin;
use std::time::Duration;

use dc_api::{
    AdapterView, Answer, CancelReason, CodeKind, DeviceManager, NearbyRow, PAIR_EFFECT,
    PairConfirmation, PairDone, PairFailure, PairView, Pairing, Prompt, Recognition, Scan, Support,
};
use dc_core::Brand;
use tokio::time::{Instant, sleep_until};

use crate::Failure;
use crate::app::App;
use crate::select::MIN_PREFIX;

/// What stderr says when `dc pair` has no terminal to confirm on.
pub(crate) const NEEDS_TERMINAL: &str = "dc pair needs a terminal to confirm; nothing was paired";

/// The terminal `dc pair` talks to.
pub(crate) trait Terminal {
    /// Whether a person can answer.
    fn is_tty(&self) -> bool;
    /// One line typed by the person, without its line ending; empty at end of input.
    fn read_line(&mut self) -> io::Result<String>;
    /// Prints `s` and flushes it.
    fn write(&mut self, s: &str) -> io::Result<()>;
}

/// The real terminal: stdin for answers, stdout for everything printed.
pub(crate) struct StdTerminal;

impl Terminal for StdTerminal {
    fn is_tty(&self) -> bool {
        io::stdin().is_terminal()
    }

    fn read_line(&mut self) -> io::Result<String> {
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        Ok(line.trim_end_matches(['\r', '\n']).to_owned())
    }

    fn write(&mut self, s: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        out.write_all(s.as_bytes())?;
        out.flush()
    }
}

/// Runs `dc scan` on a small runtime of its own; the manager runs on its own threads.
pub(crate) fn scan(app: &App, seconds: u64, all: bool) -> Result<u8, Failure> {
    block_on(run_scan(&app.manager, seconds, all, &mut StdTerminal))
}

/// Runs `dc pair` on a small runtime of its own.
pub(crate) fn pair(app: &App, target: &str) -> Result<u8, Failure> {
    block_on(run_pair(&app.manager, target, &mut StdTerminal))
}

fn block_on(f: impl std::future::Future<Output = u8>) -> Result<u8, Failure> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Failure::new(1, format!("Cannot start the scan: {e}")))?;
    Ok(runtime.block_on(f))
}

/// How long `dc pair` looks for the device it was named by (up to), and how long after the first
/// match it keeps looking for a second one with the same name, so a name that fits two devices is
/// refused rather than guessed.
const FIND_LIMIT: Duration = Duration::from_secs(10);
const MATCH_SETTLE: Duration = Duration::from_secs(2);
/// How long after pairing `dc pair` waits for the model information (ruling 12).
const MODEL_NOT_REPORTED_AFTER: Duration = Duration::from_secs(15);

/// The exit codes.
const PAIRED: u8 = 0;
const FAILED: u8 = 1;
const REFUSED: u8 = 2;

/// Prints `s`. A closed stdout is not an error worth stopping a pairing for.
fn out(t: &mut impl Terminal, s: &str) {
    let _ = t.write(s);
}

fn outln(t: &mut impl Terminal, s: &str) {
    out(t, &format!("{s}\n"));
}

/// The moment `d` from now (now, if the clock cannot represent it).
fn after(d: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(d).unwrap_or(now)
}

/// Waits for Ctrl-C; never resolves if it cannot be listened for.
async fn interrupted() {
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}

fn brand_label(brand: Brand) -> &'static str {
    match brand {
        Brand::Sony => "Sony",
        Brand::Samsung => "Samsung",
    }
}

/// The name a row is shown by.
fn name_of(row: &NearbyRow) -> String {
    row.name.clone().unwrap_or_else(|| "(no name)".to_owned())
}

/// What the scan says about a row.
fn tag(row: &NearbyRow) -> String {
    if row.paired {
        "Paired".to_owned()
    } else if let Some(hint) = row.hint {
        format!("Likely {} {}", brand_label(hint.brand), hint.model)
    } else if row.audio_looking {
        "Not recognised".to_owned()
    } else {
        "Not an audio device".to_owned()
    }
}

/// Why nothing can be scanned or paired, in the mock's words (design/mock/index.html:1157-1159,
/// commit ad7aa27; G62 for a build without a backend), or `None` when the adapter is fine or not
/// known yet.
fn adapter_notice(adapter: &AdapterView) -> Option<String> {
    match adapter {
        AdapterView::Unknown | AdapterView::Ready => None,
        AdapterView::PoweredOff => {
            Some("Bluetooth is off. Turn Bluetooth on in your system settings.".to_owned())
        }
        AdapterView::NoAdapter => Some(
            "No Bluetooth adapter found. Connect a Bluetooth adapter or check that it is enabled."
                .to_owned(),
        ),
        AdapterView::ServiceUnavailable { error } => Some(format!(
            "The Bluetooth service is not running. Start it from your system, then try again. \
             Bluetooth error: {error}."
        )),
        AdapterView::NotOnThisPlatform => Some(
            "Adding devices is not available on this system yet. Pair it in the system Bluetooth \
             settings; it then appears in `dc list`."
                .to_owned(),
        ),
    }
}

/// `dc scan`: lists what is nearby for `seconds`, or until Ctrl-C. Returns the exit code.
///
/// The list is printed once, at the end: a row's name and model hint can arrive after the row, and
/// a line printed early would show a guess as the answer.
pub(crate) async fn run_scan(
    m: &DeviceManager,
    seconds: u64,
    all: bool,
    t: &mut impl Terminal,
) -> u8 {
    let mut scan = m.scan();
    outln(
        t,
        &format!("Scanning for {seconds} seconds. Press Ctrl-C to stop early."),
    );
    let deadline = after(Duration::from_secs(seconds));
    let mut ctrl_c = pin!(interrupted());
    let mut view = scan.view();
    loop {
        tokio::select! {
            () = &mut ctrl_c => break,
            () = sleep_until(deadline) => break,
            v = scan.changed() => view = v,
        }
    }
    drop(scan);
    if let Some(notice) = adapter_notice(&view.adapter) {
        outln(t, &notice);
        return FAILED;
    }
    let mut shown = 0_usize;
    for row in view
        .rows
        .iter()
        .filter(|r| all || r.audio_looking || r.paired)
    {
        outln(
            t,
            &format!("{}  {}  {}", row.id.short(), name_of(row), tag(row)),
        );
        shown = shown.saturating_add(1);
    }
    if shown == 0 {
        outln(
            t,
            "No devices found. Check that the device is on and in pairing mode, and close to \
             this computer.",
        );
    }
    PAIRED
}

/// The rows `query` names: an id prefix (at least [`MIN_PREFIX`] hex characters) or an exact name.
fn matching<'a>(rows: &'a [NearbyRow], query: &str) -> Vec<&'a NearbyRow> {
    let prefix = (query.len() >= MIN_PREFIX && query.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| query.to_ascii_lowercase());
    rows.iter()
        .filter(|r| {
            r.name.as_deref() == Some(query)
                || prefix
                    .as_deref()
                    .is_some_and(|p| r.id.to_string().starts_with(p))
        })
        .collect()
}

/// What looking for the named device found.
enum Found {
    One(Box<NearbyRow>),
    Many(Vec<NearbyRow>),
    Nothing,
    /// Bluetooth cannot scan; the words say why.
    Unavailable(String),
    Interrupted,
}

async fn find(scan: &mut Scan, query: &str) -> Found {
    let limit = after(FIND_LIMIT);
    let mut first_match: Option<Instant> = None;
    let mut ctrl_c = pin!(interrupted());
    loop {
        let view = scan.view();
        if let Some(notice) = adapter_notice(&view.adapter) {
            return Found::Unavailable(notice);
        }
        let rows = matching(&view.rows, query);
        if !rows.is_empty() && first_match.is_none() {
            first_match = Some(Instant::now());
        }
        let wake = first_match
            .and_then(|at| at.checked_add(MATCH_SETTLE))
            .map_or(limit, |settled| settled.min(limit));
        if Instant::now() >= wake {
            return match rows.as_slice() {
                [] => Found::Nothing,
                [one] => Found::One(Box::new((*one).clone())),
                many => Found::Many(many.iter().map(|r| (*r).clone()).collect()),
            };
        }
        tokio::select! {
            () = &mut ctrl_c => return Found::Interrupted,
            () = sleep_until(wake) => {}
            _ = scan.changed() => {}
        }
    }
}

/// The facts of the confirmation, as the app's dialog names them (design/mock/index.html:1200,
/// commit ad7aa27; the Controls lines are the Task 12 copy table). Part is a constant: the
/// confirmation carries none.
fn facts(row: &NearbyRow) -> String {
    let (model, controls) = match row.hint {
        Some(h) => (
            format!(
                "Likely {} {} (from its name)",
                brand_label(h.brand),
                h.model
            ),
            match h.support {
                Support::InApp => {
                    "Only if it is confirmed as that model once paired. Untested on hardware."
                }
                Support::CliOnly => {
                    "In the dc command-line tool for now, once it is confirmed as that model. \
                     Untested on hardware."
                }
                Support::NotPorted => "None until it is recognised, normal audio device",
            },
        ),
        None => (
            "Not recognised".to_owned(),
            "None until it is recognised, normal audio device",
        ),
    };
    format!(
        "Device    {}\nModel     {model}\nControls  {controls}\nPart      {PAIR_PART}\nEffect    {PAIR_EFFECT}\n",
        name_of(row)
    )
}

/// The part pairing acts on: always the whole device (the same word the app's dialog uses).
const PAIR_PART: &str = "Whole device";

fn yes(line: &str) -> bool {
    let line = line.trim();
    line.eq_ignore_ascii_case("y") || line.eq_ignore_ascii_case("yes")
}

/// `dc pair`: pairs the nearby device `target` names. Returns the exit code: 0 paired, 1 failed,
/// 2 refused.
pub(crate) async fn run_pair(m: &DeviceManager, target: &str, t: &mut impl Terminal) -> u8 {
    if !t.is_tty() {
        outln(t, NEEDS_TERMINAL);
        return REFUSED;
    }
    let mut scan = m.scan();
    let row = match find(&mut scan, target).await {
        Found::One(row) => *row,
        Found::Many(rows) => {
            let mut text = format!("\"{target}\" matches {} nearby devices:\n", rows.len());
            for r in &rows {
                let _ = writeln!(text, "  {}  {}", r.id.short(), name_of(r));
            }
            text.push_str("Give the id instead (at least 4 characters of it).");
            outln(t, &text);
            return REFUSED;
        }
        Found::Nothing => {
            outln(
                t,
                &format!(
                    "No nearby device matches \"{target}\". Put it in pairing mode, keep it close \
                     and try again; `dc scan` lists what is nearby."
                ),
            );
            return REFUSED;
        }
        Found::Unavailable(notice) => {
            outln(t, &notice);
            return FAILED;
        }
        Found::Interrupted => return REFUSED,
    };
    let name = name_of(&row);
    if row.paired {
        outln(
            t,
            &format!("{name} is already paired with this computer. `dc list` shows it."),
        );
        return REFUSED;
    }
    out(t, &facts(&row));
    out(t, &format!("Pair {name} with this computer? [y/N] "));
    if !t.read_line().is_ok_and(|l| yes(&l)) {
        outln(t, "Nothing was paired.");
        return REFUSED;
    }
    let mut pairing = match m.pair(PairConfirmation::shown(&row, PAIR_EFFECT)) {
        Ok(p) => p,
        Err(e) => {
            outln(t, &format!("{e}"));
            return FAILED;
        }
    };
    outln(
        t,
        "Pairing with this computer… Stops by itself after 60 seconds.",
    );
    let code = drive(&mut pairing, &name, t).await;
    // The scan lives until here: pairing needs its row.
    drop(scan);
    code
}

/// `482915` as `482 915`.
fn grouped(n: u32) -> String {
    let n = n % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

/// Follows the pairing to its end, asking what it asks.
async fn drive(pairing: &mut Pairing, name: &str, t: &mut impl Terminal) -> u8 {
    let mut ctrl_c = pin!(interrupted());
    let mut cancelled = false;
    let mut shown_code: Option<String> = None;
    let mut view = pairing.view();
    loop {
        match &view {
            PairView::Starting | PairView::Pairing | PairView::Bonded => {}
            PairView::Prompt(prompt) => answer(pairing, prompt, name, &mut shown_code, t),
            PairView::Done(Ok(done)) => return finish(pairing, done, name, t).await,
            PairView::Done(Err(failure)) => {
                outln(t, &failure_text(failure, name));
                return FAILED;
            }
        }
        tokio::select! {
            () = &mut ctrl_c, if !cancelled => {
                cancelled = true;
                outln(t, "Cancelling…");
                pairing.cancel();
            }
            v = pairing.changed() => view = v,
        }
    }
}

/// Asks the question of `prompt` and sends the answer.
fn answer(
    pairing: &Pairing,
    prompt: &Prompt,
    name: &str,
    shown_code: &mut Option<String>,
    t: &mut impl Terminal,
) {
    match prompt {
        Prompt::ConfirmNumber { passkey } => {
            *shown_code = None;
            out(
                t,
                &format!("Does this code match? {} [y/N] ", grouped(*passkey)),
            );
            let matches = t.read_line().is_ok_and(|l| yes(&l));
            pairing.answer(if matches { Answer::Yes } else { Answer::No });
        }
        Prompt::EnterCode { kind } => {
            *shown_code = None;
            match kind {
                CodeKind::Pin | CodeKind::Passkey => {}
            }
            outln(
                t,
                &format!("Enter the code for {name} (shown as you type):"),
            );
            // Never logged, never printed back (rule D7).
            match t.read_line() {
                Ok(code) if !code.trim().is_empty() => {
                    pairing.answer(Answer::Code(code.trim().to_owned()));
                }
                Ok(_) | Err(_) => pairing.cancel(),
            }
        }
        Prompt::ShowCode { code, .. } => {
            if shown_code.as_deref() != Some(code.as_str()) {
                let text = match (code.len(), code.bytes().all(|b| b.is_ascii_digit())) {
                    (6, true) => code
                        .split_at_checked(3)
                        .map_or_else(|| code.clone(), |(a, b)| format!("{a} {b}")),
                    _ => code.clone(),
                };
                outln(t, &format!("Type this code on {name}: {text}"));
                *shown_code = Some(code.clone());
            }
        }
    }
}

/// The sentences of a failed pairing: the app's banner (design/mock/index.html:1182-1185, commit
/// ad7aa27), each ending "Nothing was paired.".
fn failure_text(failure: &PairFailure, name: &str) -> String {
    match failure {
        PairFailure::Cancelled {
            reason: CancelReason::CodesDidNotMatch,
        } => format!(
            "You said the codes did not match. Pairing with {name} was stopped on this computer. \
             Nothing was paired."
        ),
        PairFailure::Cancelled {
            reason: CancelReason::ByUser,
        } => format!("Pairing cancelled. {name} was not paired."),
        PairFailure::TimedOut => format!(
            "Pairing timed out. {name} did not finish pairing within 60 seconds. Nothing was \
             paired."
        ),
        PairFailure::Rejected => format!(
            "Pairing was rejected. {name} refused the pairing, or did not accept the code it was \
             given. Nothing was paired."
        ),
        PairFailure::NotReached => format!(
            "Could not reach {name}. It may be switched off, out of range or not in pairing mode. \
             Device Center cannot tell which. Nothing was paired."
        ),
        PairFailure::AlreadyPaired => {
            format!("{name} is already paired with this computer. `dc list` shows it.")
        }
        PairFailure::Busy => "Another pairing is in progress. Nothing was paired.".to_owned(),
        PairFailure::NotOnThisPlatform => {
            adapter_notice(&AdapterView::NotOnThisPlatform).unwrap_or_default()
        }
        PairFailure::Bluetooth { error } => {
            format!("Bluetooth error: {error}. Nothing was paired.")
        }
    }
}

/// Reports the pairing, then the model check (mock :1167-1181, ruling 12).
async fn finish(pairing: &mut Pairing, done: &PairDone, name: &str, t: &mut impl Terminal) -> u8 {
    outln(
        t,
        &format!("Paired with this computer. {name} is now paired."),
    );
    if !done.connected {
        outln(t, "Paired, not connected.");
    }
    if !done.listed {
        outln(
            t,
            "Not listed yet. It appears in `dc list` when Bluetooth reports it.",
        );
    }
    let mut recognised = done.recognised;
    if recognised == Recognition::Checking {
        outln(t, "Checking the model…");
    }
    let deadline = after(MODEL_NOT_REPORTED_AFTER);
    let mut ctrl_c = pin!(interrupted());
    let mut timed_out = false;
    while recognised == Recognition::Checking && !timed_out {
        tokio::select! {
            () = &mut ctrl_c => return PAIRED,
            () = sleep_until(deadline) => timed_out = true,
            v = pairing.changed() => {
                if let PairView::Done(Ok(d)) = v {
                    recognised = d.recognised;
                }
            }
        }
    }
    match recognised {
        Recognition::Model {
            name: model,
            brand,
            support,
        } => {
            outln(t, &format!("Recognised as {} {model}", brand_label(brand)));
            outln(
                t,
                match support {
                    Support::InApp => {
                        "Matched by the model information it reported. Controls are untested on \
                         hardware."
                    }
                    Support::CliOnly => {
                        "Matched by the model information it reported. Its settings are in the dc \
                         command-line tool for now."
                    }
                    Support::NotPorted => {
                        "Matched by the model information it reported. Its protocol is not \
                         supported yet, so it works as a normal audio device."
                    }
                },
            );
        }
        Recognition::NoMatch => outln(
            t,
            &format!(
                "Paired. {name} matches no model Device Center supports. It works as a normal \
                 audio device. Device Center shows no controls for it."
            ),
        ),
        Recognition::Checking => outln(
            t,
            &format!(
                "Paired. {name} did not report its model. Device Center cannot tell whether it is \
                 supported, so it shows no controls. It works as a normal audio device."
            ),
        ),
    }
    PAIRED
}

#[cfg(test)]
mod tests {
    //! Provenance: radio scripts are ours (a scripted radio is not a device). Expected copy comes
    //! from the approved mock (`design/mock/index.html:<line>, commit ad7aa27`) and the Galaxy
    //! plan's Task 12 copy table (rulings 12, 16, 17, 20, 21), never from this crate's output.
    //! Model names are derived-upstream (BudsLink c7d169b, via the model tables).

    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects,
        reason = "test helpers outside #[test] functions"
    )]

    use std::collections::VecDeque;
    use std::sync::Arc;
    use std::time::Duration;

    use dc_api::testing::{self, Expect, FakeRadio, PairScript, PairStep, RadioScript, start_on};
    use dc_api::{DeviceManager, ManagerConfig, Prompt, Repaint, Scan, ScanView};
    use dc_core::{Clock, Timestamp};
    use dc_protocol::model::{GALAXY_MEP_UUID, SPP_UUID, Uuid128};
    use dc_transport::{BtAddr, Nearby, ScanEvent, Transport};
    use tokio::runtime::Handle;
    use tokio::time::Instant;

    use super::{NEEDS_TERMINAL, Terminal, run_pair, run_scan};

    /// A scan step far in the future, so a script's scan channel stays open for the whole test.
    const HOLD: u64 = 3_000_000_000;
    const AUDIO_VIDEO: Option<u32> = Some(0x0024_0404);
    /// A computer's class: not audio.
    const COMPUTER: Option<u32> = Some(0x0000_0104);

    const FACTS: &str = "Device    Galaxy Buds Pro\n\
Model     Likely Samsung Galaxy Buds Pro (from its name)\n\
Controls  Only if it is confirmed as that model once paired. Untested on hardware.\n\
Part      Whole device\n\
Effect    Pairs it with this computer, marks it trusted and connects it. You can unpair it later.\n\
Pair Galaxy Buds Pro with this computer? [y/N] ";

    /// A terminal that answers from a script and records what is printed.
    struct Fake {
        tty: bool,
        input: VecDeque<String>,
        out: String,
    }

    impl Fake {
        fn answering(lines: &[&str]) -> Self {
            Self {
                tty: true,
                input: lines.iter().map(|l| (*l).to_owned()).collect(),
                out: String::new(),
            }
        }
    }

    impl Terminal for Fake {
        fn is_tty(&self) -> bool {
            self.tty
        }
        fn read_line(&mut self) -> std::io::Result<String> {
            Ok(self.input.pop_front().unwrap_or_default())
        }
        fn write(&mut self, s: &str) -> std::io::Result<()> {
            self.out.push_str(s);
            Ok(())
        }
    }

    fn addr(n: u8) -> BtAddr {
        BtAddr([2, 0, 0, 0, 0, n])
    }

    fn found(n: u8, name: &str, class: Option<u32>, paired: bool) -> (u64, ScanEvent) {
        (
            0,
            ScanEvent::Found(Nearby {
                addr: addr(n),
                name: Some(name.to_owned()),
                class,
                uuids: Vec::new(),
                modalias: None,
                paired,
            }),
        )
    }

    fn radio(
        mut scan: Vec<(u64, ScanEvent)>,
        pairs: Vec<(BtAddr, Vec<(u64, PairStep)>)>,
    ) -> Arc<FakeRadio> {
        scan.push((HOLD, ScanEvent::Stopped));
        testing::radio(RadioScript {
            adapter: Vec::new(),
            scan,
            pairs: pairs
                .into_iter()
                .map(|(a, steps)| (a, PairScript { steps }))
                .collect(),
            paired: Vec::new(),
        })
    }

    fn start(transport: Arc<dyn Transport>) -> DeviceManager {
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

    /// The short ids the manager gives the rows of a scan, by name.
    async fn ids(m: &DeviceManager, expected: usize) -> Vec<(String, String)> {
        let mut scan: Scan = m.scan();
        // Rows arrive one at a time; the scripts here send theirs at once, so wait for the last.
        loop {
            let v: ScanView = scan.view();
            if v.rows.len() >= expected {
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

    fn is_short_id(s: &str) -> bool {
        s.len() == 8 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }

    // ---- dc scan ----------------------------------------------------------------------------

    #[tokio::test(start_paused = true)]
    async fn scan_lists_rows_with_hints() {
        let r = radio(
            vec![
                found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false),
                found(2, "Speaker 3C", AUDIO_VIDEO, false),
                found(3, "WH-1000XM4", AUDIO_VIDEO, true),
            ],
            Vec::new(),
        );
        let m = start(r);
        let mut t = Fake::answering(&[]);
        assert_eq!(run_scan(&m, 3, false, &mut t).await, 0);
        let ids = ids(&m, 3).await;
        let id = |n: &str| ids.iter().find(|(name, _)| name == n).unwrap().1.clone();
        assert!(is_short_id(&id("Speaker 3C")));
        // mock :1109-1113 (the tags), :1200 (brand label before the model).
        let lines: Vec<&str> = t.out.lines().filter(|l| l.contains("  ")).collect();
        for want in [
            format!(
                "{}  Galaxy Buds Pro  Likely Samsung Galaxy Buds Pro",
                id("Galaxy Buds Pro")
            ),
            format!("{}  Speaker 3C  Not recognised", id("Speaker 3C")),
            format!("{}  WH-1000XM4  Paired", id("WH-1000XM4")),
        ] {
            assert!(
                lines.contains(&want.as_str()),
                "missing {want:?} in {:?}",
                t.out
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn scan_lists_only_audio_looking_unless_all() {
        let r = radio(
            vec![
                found(1, "Speaker 3C", AUDIO_VIDEO, false),
                found(2, "Living room PC", COMPUTER, false),
            ],
            Vec::new(),
        );
        let m = start(r);
        let mut hidden = Fake::answering(&[]);
        assert_eq!(run_scan(&m, 3, false, &mut hidden).await, 0);
        assert!(hidden.out.contains("Speaker 3C"));
        assert!(!hidden.out.contains("Living room PC"), "{}", hidden.out);
        let mut all = Fake::answering(&[]);
        assert_eq!(run_scan(&m, 3, true, &mut all).await, 0);
        // mock :1112 (the tag of a row that is not an audio device).
        assert!(
            all.out.contains("Living room PC  Not an audio device"),
            "{}",
            all.out
        );
    }

    #[tokio::test(start_paused = true)]
    async fn scan_stops_after_the_seconds_given() {
        let m = start(radio(Vec::new(), Vec::new()));
        let start = Instant::now();
        let mut t = Fake::answering(&[]);
        assert_eq!(run_scan(&m, 4, false, &mut t).await, 0);
        let took = start.elapsed();
        assert!(
            took >= Duration::from_secs(4) && took < Duration::from_secs(5),
            "{took:?}"
        );
    }

    // ---- dc pair: the confirmation -----------------------------------------------------------

    #[tokio::test(start_paused = true)]
    async fn pair_facts_match_the_dialog() {
        // mock :1197-1200: the five facts, then the question.
        let r = buds_radio(bond(galaxy_uuids(), Some(0)));
        let m = start(r.clone());
        let mut t = Fake::answering(&["n"]);
        run_pair(&m, "Galaxy Buds Pro", &mut t).await;
        assert!(t.out.contains(FACTS), "{:?}", t.out);
    }

    #[tokio::test(start_paused = true)]
    async fn answer_no_pairs_nothing() {
        let r = buds_radio(bond(galaxy_uuids(), Some(0)));
        let m = start(r.clone());
        for answer in ["n", "", "no", "maybe"] {
            let mut t = Fake::answering(&[answer]);
            assert_eq!(
                run_pair(&m, "Galaxy Buds Pro", &mut t).await,
                2,
                "{answer:?}"
            );
        }
        assert_eq!(r.pair_calls(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn no_terminal_refuses_before_any_scan() {
        let r = buds_radio(bond(galaxy_uuids(), Some(0)));
        let m = start(r.clone());
        let mut t = Fake::answering(&["y"]);
        t.tty = false;
        assert_eq!(run_pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
        assert!(t.out.contains(NEEDS_TERMINAL), "{}", t.out);
        assert_eq!(r.pair_calls(), 0);
        assert!(!r.scanning());
    }

    #[tokio::test(start_paused = true)]
    async fn xm5_facts_name_the_cli() {
        // Task 12 copy table, `CliOnly` row (G52, ruling 16).
        let r = radio(vec![found(1, "WH-1000XM5", AUDIO_VIDEO, false)], Vec::new());
        let m = start(r);
        let mut t = Fake::answering(&["n"]);
        run_pair(&m, "WH-1000XM5", &mut t).await;
        assert!(
            t.out
                .contains("Model     Likely Sony WH-1000XM5 (from its name)\n"),
            "{}",
            t.out
        );
        assert!(
            t.out.contains(
                "Controls  In the dc command-line tool for now, once it is confirmed as that model. Untested on hardware.\n"
            ),
            "{}",
            t.out
        );
    }

    #[tokio::test(start_paused = true)]
    async fn an_unrecognised_device_says_so() {
        // mock :1200 (audio variant) and G52 (ruling 17: no "Likely Not recognised").
        let r = radio(vec![found(1, "Speaker 3C", AUDIO_VIDEO, false)], Vec::new());
        let m = start(r);
        let mut t = Fake::answering(&["n"]);
        run_pair(&m, "Speaker 3C", &mut t).await;
        assert!(t.out.contains("Model     Not recognised\n"), "{}", t.out);
        assert!(
            t.out
                .contains("Controls  None until it is recognised, normal audio device\n"),
            "{}",
            t.out
        );
    }

    // ---- dc pair: finding the device ----------------------------------------------------------

    #[tokio::test(start_paused = true)]
    async fn ambiguous_name_lists_ids() {
        let r = radio(
            vec![
                found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false),
                found(2, "Galaxy Buds Pro", AUDIO_VIDEO, false),
            ],
            Vec::new(),
        );
        let m = start(r.clone());
        let mut t = Fake::answering(&["y"]);
        assert_eq!(run_pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
        let ids = ids(&m, 2).await;
        assert_eq!(ids.len(), 2);
        for (_, id) in &ids {
            assert!(
                t.out.contains(&format!("  {id}  Galaxy Buds Pro")),
                "{}",
                t.out
            );
        }
        assert!(!t.out.contains("Effect"), "no facts for an ambiguous name");
        assert_eq!(r.pair_calls(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn an_id_prefix_picks_the_row() {
        let r = radio(
            vec![
                found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false),
                found(2, "Galaxy Buds Pro", AUDIO_VIDEO, false),
            ],
            Vec::new(),
        );
        let m = start(r);
        let ids = ids(&m, 2).await;
        let mut t = Fake::answering(&["n"]);
        run_pair(&m, &ids[1].1[..6], &mut t).await;
        assert!(t.out.contains("Device    Galaxy Buds Pro\n"), "{}", t.out);
    }

    #[tokio::test(start_paused = true)]
    async fn no_match_after_ten_seconds_refuses() {
        let m = start(buds_radio(Vec::new()));
        let start = Instant::now();
        let mut t = Fake::answering(&["y"]);
        assert_eq!(run_pair(&m, "Nothing Here", &mut t).await, 2);
        let took = start.elapsed();
        assert!(
            took >= Duration::from_secs(10) && took < Duration::from_secs(11),
            "{took:?}"
        );
        assert!(
            t.out.contains("No nearby device matches \"Nothing Here\""),
            "{}",
            t.out
        );
    }

    #[tokio::test(start_paused = true)]
    async fn an_already_paired_row_is_refused() {
        let r = radio(
            vec![found(1, "Galaxy Buds Pro", AUDIO_VIDEO, true)],
            Vec::new(),
        );
        let m = start(r.clone());
        let mut t = Fake::answering(&["y"]);
        assert_eq!(run_pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
        assert!(
            t.out
                .contains("Galaxy Buds Pro is already paired with this computer."),
            "{}",
            t.out
        );
        assert_eq!(r.pair_calls(), 0);
    }

    // ---- dc pair: prompts ---------------------------------------------------------------------

    fn prompt_steps(prompt: Prompt, expect: Expect) -> Vec<(u64, PairStep)> {
        let mut steps = vec![(0, PairStep::Prompt { prompt, expect })];
        steps.extend(bond(galaxy_uuids(), Some(0)));
        // A device keeps showing its code for a while before the bond lands.
        if let Some((delay, _)) = steps.get_mut(2) {
            *delay = 1000;
        }
        steps
    }

    #[tokio::test(start_paused = true)]
    async fn compare_prompt_and_yes() {
        // mock :1211 (the compare dialog): "Does this code match?" with 482 915.
        let r = buds_radio(prompt_steps(
            Prompt::ConfirmNumber { passkey: 482_915 },
            Expect::Yes,
        ));
        let m = start(r.clone());
        let mut t = Fake::answering(&["y", "y"]);
        assert_eq!(
            run_pair(&m, "Galaxy Buds Pro", &mut t).await,
            0,
            "{}",
            t.out
        );
        assert!(
            t.out.contains("Does this code match? 482 915 [y/N] "),
            "{}",
            t.out
        );
        assert_eq!(r.pair_calls(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn compare_no_stops_pairing() {
        // mock :1182 (fail-mismatch).
        let r = buds_radio(prompt_steps(
            Prompt::ConfirmNumber { passkey: 482_915 },
            Expect::Yes,
        ));
        let m = start(r);
        let mut t = Fake::answering(&["y", "n"]);
        assert_eq!(
            run_pair(&m, "Galaxy Buds Pro", &mut t).await,
            1,
            "{}",
            t.out
        );
        assert!(
            t.out.contains(
                "You said the codes did not match. Pairing with Galaxy Buds Pro was stopped on this computer. Nothing was paired."
            ),
            "{}",
            t.out
        );
    }

    #[tokio::test(start_paused = true)]
    async fn enter_prompt_is_visible() {
        // Task 12 copy table, ruling 21: the typed code is shown, and never echoed back.
        let r = buds_radio(prompt_steps(
            Prompt::EnterCode {
                kind: dc_api::CodeKind::Passkey,
            },
            Expect::Code("739104".to_owned()),
        ));
        let m = start(r);
        let mut t = Fake::answering(&["y", "739104"]);
        assert_eq!(
            run_pair(&m, "Galaxy Buds Pro", &mut t).await,
            0,
            "{}",
            t.out
        );
        assert!(
            t.out
                .contains("Enter the code for Galaxy Buds Pro (shown as you type):\n"),
            "{}",
            t.out
        );
        assert!(!t.out.contains("739104"), "the typed code is never printed");
    }

    #[tokio::test(start_paused = true)]
    async fn show_prompt_names_the_code() {
        let r = buds_radio(prompt_steps(
            Prompt::ShowCode {
                code: "519047".to_owned(),
                entered: None,
            },
            Expect::Nothing,
        ));
        let m = start(r);
        let mut t = Fake::answering(&["y"]);
        assert_eq!(
            run_pair(&m, "Galaxy Buds Pro", &mut t).await,
            0,
            "{}",
            t.out
        );
        assert!(
            t.out
                .contains("Type this code on Galaxy Buds Pro: 519 047\n"),
            "{}",
            t.out
        );
    }

    // ---- dc pair: the result ------------------------------------------------------------------

    #[tokio::test(start_paused = true)]
    async fn model_check_recognised() {
        // mock :1167; the Galaxy Buds Pro matches by its MEP and SPP UUIDs (BudsLink c7d169b).
        let r = buds_radio(bond(galaxy_uuids(), Some(3000)));
        let m = start(r);
        let mut t = Fake::answering(&["y"]);
        assert_eq!(
            run_pair(&m, "Galaxy Buds Pro", &mut t).await,
            0,
            "{}",
            t.out
        );
        let checking = t.out.find("Checking the model…").expect("checking line");
        let recognised = t
            .out
            .find("Recognised as Samsung Galaxy Buds Pro")
            .expect("recognised line");
        assert!(checking < recognised, "{}", t.out);
        assert!(
            t.out.contains("Controls are untested on hardware."),
            "{}",
            t.out
        );
    }

    #[tokio::test(start_paused = true)]
    async fn model_check_no_match() {
        // mock :1175.
        let r = radio(
            vec![found(1, "Speaker 3C", AUDIO_VIDEO, false)],
            vec![(addr(1), bond(Vec::new(), Some(3000)))],
        );
        let m = start(r);
        let mut t = Fake::answering(&["y"]);
        assert_eq!(run_pair(&m, "Speaker 3C", &mut t).await, 0, "{}", t.out);
        assert!(t.out.contains("Checking the model…"), "{}", t.out);
        assert!(
            t.out
                .contains("Paired. Speaker 3C matches no model Device Center supports."),
            "{}",
            t.out
        );
    }

    #[tokio::test(start_paused = true)]
    async fn model_check_not_reported_after_15_s() {
        // mock :1179, ruling 12: 15 s from the end of pairing.
        let r = radio(
            vec![found(1, "Speaker 3C", AUDIO_VIDEO, false)],
            vec![(addr(1), bond(Vec::new(), None))],
        );
        let m = start(r);
        let mut t = Fake::answering(&["y"]);
        let begun = Instant::now();
        assert_eq!(run_pair(&m, "Speaker 3C", &mut t).await, 0, "{}", t.out);
        assert!(
            t.out
                .contains("Paired. Speaker 3C did not report its model."),
            "{}",
            t.out
        );
        // 10 s to find the row is not needed (it is there at once); 15 s of checking is.
        let took = begun.elapsed();
        assert!(
            took >= Duration::from_secs(15) && took < Duration::from_secs(20),
            "{took:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn timeout_message() {
        // mock :1183; dc-api ends the attempt at 60 s (PAIR_TIMEOUT).
        let r = buds_radio(vec![(100_000_000, PairStep::Bond)]);
        let m = start(r);
        let mut t = Fake::answering(&["y"]);
        assert_eq!(
            run_pair(&m, "Galaxy Buds Pro", &mut t).await,
            1,
            "{}",
            t.out
        );
        assert!(
            t.out.contains(
                "Pairing timed out. Galaxy Buds Pro did not finish pairing within 60 seconds. Nothing was paired."
            ),
            "{}",
            t.out
        );
    }

    #[tokio::test(start_paused = true)]
    async fn not_reached_and_rejected_banners() {
        // mock :1184-1185.
        use dc_transport::PairError;
        let m = start(buds_radio(vec![(0, PairStep::Fail(PairError::NotReached))]));
        let mut t = Fake::answering(&["y"]);
        assert_eq!(run_pair(&m, "Galaxy Buds Pro", &mut t).await, 1);
        assert!(
            t.out.contains(
                "Could not reach Galaxy Buds Pro. It may be switched off, out of range or not in pairing mode. Device Center cannot tell which. Nothing was paired."
            ),
            "{}",
            t.out
        );
        let m = start(buds_radio(vec![(0, PairStep::Fail(PairError::Rejected))]));
        let mut t = Fake::answering(&["y"]);
        assert_eq!(run_pair(&m, "Galaxy Buds Pro", &mut t).await, 1);
        assert!(
            t.out.contains(
                "Pairing was rejected. Galaxy Buds Pro refused the pairing, or did not accept the code it was given. Nothing was paired."
            ),
            "{}",
            t.out
        );
    }
}
