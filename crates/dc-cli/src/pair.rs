//! `dcx scan` and `dcx pair`: list nearby devices and pair one, confirmed as the app confirms it.
//!
//! The runners take an injected [`Terminal`] and an injected [`Interrupt`], so tests need no
//! pseudo-terminal, no signal and no test flag. Pairing is a sensitive action (rule A4): `dcx pair`
//! names Device, Model, Controls, Part and Effect before it asks, and refuses without a terminal.
//!
//! Every wait, including every read of a typed answer, is raced against Ctrl-C and, while a
//! question is open, against dc-api closing that question (timeout, cancel, done). Nothing blocks
//! the runtime thread, and an answer is never sent after Ctrl-C.

mod run;
#[cfg(test)]
mod tests;

use std::future::Future;
use std::io::{self, BufRead as _, IsTerminal as _, Write as _};
use std::pin::Pin;
use std::time::Duration;

use dc_api::{AdapterView, DeviceManager, NearbyRow, Support};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};

use crate::Failure;
use crate::app::App;
use crate::render::printable;

pub(crate) use run::run_pair;

/// What stderr says when `dcx pair` has no terminal to confirm on.
pub(crate) const NEEDS_TERMINAL: &str = "dcx pair needs a terminal to confirm; nothing was paired";

/// The exit codes: paired (or scanned), failed, and refused by the command or the person.
const DONE: u8 = 0;
const FAILED: u8 = 1;
const REFUSED: u8 = 2;

/// Lines the stdin reader may hold before it waits for a question to read them.
const LINES_QUEUE: usize = 8;

/// The terminal `dcx pair` talks to.
pub(crate) trait Terminal {
    /// Whether a person can answer.
    fn is_tty(&self) -> bool;
    /// The next line the person types, without its line ending. `Err` at end of input. Dropping
    /// the future must lose nothing but the wait: the runners race it against Ctrl-C.
    async fn read_line(&mut self) -> io::Result<String>;
    /// Prints `s` to stdout and flushes it.
    fn write(&mut self, s: &str) -> io::Result<()>;
    /// Prints `s` to stderr: refusals and failures, as the other commands do.
    fn write_err(&mut self, s: &str) -> io::Result<()>;
}

/// The real terminal: stdin for answers, stdout and stderr for what is printed.
///
/// Answers are read by one std thread that feeds a bounded channel, so a read is a channel
/// receive: it can be raced against Ctrl-C and dropped without loss.
#[derive(Default)]
pub(crate) struct StdTerminal {
    lines: Option<mpsc::Receiver<io::Result<String>>>,
}

impl StdTerminal {
    fn reader() -> mpsc::Receiver<io::Result<String>> {
        let (tx, rx) = mpsc::channel(LINES_QUEUE);
        // If the thread cannot start, `tx` is dropped and every read reports end of input.
        let _ = std::thread::Builder::new()
            .name("dc-stdin".to_owned())
            .spawn(move || {
                let stdin = io::stdin();
                loop {
                    let mut line = String::new();
                    let sent = match stdin.lock().read_line(&mut line) {
                        Ok(0) => break,
                        Ok(_) => {
                            tx.blocking_send(Ok(line.trim_end_matches(['\r', '\n']).to_owned()))
                        }
                        Err(e) => {
                            let _ = tx.blocking_send(Err(e));
                            break;
                        }
                    };
                    if sent.is_err() {
                        break;
                    }
                }
            });
        rx
    }
}

impl Terminal for StdTerminal {
    fn is_tty(&self) -> bool {
        io::stdin().is_terminal()
    }

    async fn read_line(&mut self) -> io::Result<String> {
        let lines = self.lines.get_or_insert_with(Self::reader);
        // Whatever was typed before the question was asked is not an answer to it.
        while lines.try_recv().is_ok() {}
        lines
            .recv()
            .await
            .unwrap_or_else(|| Err(io::ErrorKind::UnexpectedEof.into()))
    }

    fn write(&mut self, s: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        out.write_all(s.as_bytes())?;
        out.flush()
    }

    fn write_err(&mut self, s: &str) -> io::Result<()> {
        let mut err = io::stderr().lock();
        err.write_all(s.as_bytes())?;
        err.flush()
    }
}

/// One Ctrl-C (or a test's stand-in), listened for from the start of a run to its end.
///
/// The listener exists for the whole run, so a Ctrl-C that comes while no question is open is
/// not lost, and it fires once: after it fired, [`fire`](Self::fire) never resolves again.
pub(crate) struct Interrupt<'a> {
    wait: Pin<Box<dyn Future<Output = ()> + 'a>>,
    fired: bool,
}

impl<'a> Interrupt<'a> {
    /// Fires when `wait` resolves.
    pub(crate) fn new(wait: impl Future<Output = ()> + 'a) -> Self {
        Self {
            wait: Box::pin(wait),
            fired: false,
        }
    }

    /// Fires on Ctrl-C.
    pub(crate) fn ctrl_c() -> Self {
        Self::new(async {
            if tokio::signal::ctrl_c().await.is_err() {
                std::future::pending::<()>().await;
            }
        })
    }

    /// Resolves once, when the interrupt comes; cancel-safe.
    pub(crate) async fn fire(&mut self) {
        if self.fired {
            std::future::pending::<()>().await;
        }
        self.wait.as_mut().await;
        self.fired = true;
    }

    /// Whether it has fired.
    pub(crate) fn has_fired(&self) -> bool {
        self.fired
    }
}

/// Prints `s` to stdout. A closed stdout is not worth stopping a pairing for.
fn out(t: &mut impl Terminal, s: &str) {
    let _ = t.write(s);
}

fn outln(t: &mut impl Terminal, s: &str) {
    out(t, &format!("{s}\n"));
}

/// Prints a line to stderr.
fn errln(t: &mut impl Terminal, s: &str) {
    let _ = t.write_err(&format!("{s}\n"));
}

/// The moment `d` from now (now, if the clock cannot represent it).
fn after(d: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(d).unwrap_or(now)
}

fn brand_label(brand: dc_core::Brand) -> &'static str {
    match brand {
        dc_core::Brand::Sony => "Sony",
        dc_core::Brand::Samsung => "Samsung",
        dc_core::Brand::Google => "Google",
        dc_core::Brand::Nothing => "Nothing",
        dc_core::Brand::Soundcore => "Soundcore",
        dc_core::Brand::Bose => "Bose",
        dc_core::Brand::OnePlus => "OnePlus",
        dc_core::Brand::Realme => "Realme",
        dc_core::Brand::CambridgeAudio => "Cambridge Audio",
        dc_core::Brand::Xiaomi => "Xiaomi",
        dc_core::Brand::Sennheiser => "Sennheiser",
        dc_core::Brand::Apple => "Apple",
        dc_core::Brand::Edifier => "Edifier",
        dc_core::Brand::Oppo => "OPPO",
        dc_core::Brand::Dizo => "DIZO",
        dc_core::Brand::Vivo => "vivo",
        dc_core::Brand::Iqoo => "iQOO",
        dc_core::Brand::Jbl => "JBL",
        dc_core::Brand::Huawei => "Huawei",
        dc_core::Brand::Honor => "Honor",
        dc_core::Brand::Jabra => "Jabra",
        dc_core::Brand::Soundpeats => "SOUNDPEATS",
        dc_core::Brand::Truefree => "TRUEFREE",
        dc_core::Brand::Earfun => "EarFun",
        dc_core::Brand::OneMore => "1MORE",
        dc_core::Brand::Technics => "Technics",
        dc_core::Brand::Moondrop => "Moondrop",
        dc_core::Brand::Motorola => "Motorola",
        dc_core::Brand::Baseus => "Baseus",
        dc_core::Brand::Haylou => "Haylou",
        dc_core::Brand::Qcy => "QCY",
        dc_core::Brand::Tozo => "TOZO",
        dc_core::Brand::Shokz => "Shokz",
        dc_core::Brand::Skullcandy => "Skullcandy",
    }
}

/// The name a row is shown by. Names come from the air (rule D5): control characters cannot reach
/// the terminal, so a name cannot start a line of its own or draw over the facts.
fn name_of(row: &NearbyRow) -> String {
    row.name
        .as_deref()
        .map_or_else(|| "(no name)".to_owned(), printable)
}

/// What the scan says about a row. The tags are the mock's (design/mock/index.html:1109-1113,
/// commit ad7aa27) with Task 12's `RowView` wording; a model whose controls are not ported says
/// so, as the mock's warn tag does (G65, interim).
fn tag(row: &NearbyRow) -> String {
    if row.paired {
        return "Paired".to_owned();
    }
    if !row.pairable() {
        return "Low Energy only, sound cannot be paired yet".to_owned();
    }
    match row.hint {
        Some(h) => match h.support {
            Support::NotPorted => format!("Likely {} (controls not supported yet)", h.model),
            Support::InApp | Support::CliOnly => format!("Likely {}", h.model),
        },
        None if row.audio_looking => "Not recognised".to_owned(),
        None => "Not an audio device".to_owned(),
    }
}

/// dc-transport's text for discovery that stays stuck after one recovery
/// (`dc-transport/src/bluez_scan.rs` `STUCK`, commit 73d2ea8). dc-cli cannot import it.
const DISCOVERY_STUCK: &str = "Bluetooth discovery is stuck; restart Device Center";

/// Why nothing can be scanned or paired, adapted from the mock's empty states
/// (design/mock/index.html:1157-1159, commit ad7aa27; G62 for a build without a backend), or
/// `None` when the adapter is fine or not known yet.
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
        // dc-api carries only text for this (`error: String`, no typed cause), so the transport's
        // stuck-discovery sentence is told apart by an exact match, the narrowest check there is.
        // There the service runs and Device Center is what needs a restart.
        AdapterView::ServiceUnavailable { error } if error == DISCOVERY_STUCK => {
            Some("Bluetooth discovery is stuck. Restart Device Center, then try again.".to_owned())
        }
        AdapterView::ServiceUnavailable { error } => Some(format!(
            "{} Bluetooth error: {error}.",
            dc_api::SERVICE_GONE
        )),
        AdapterView::NotOnThisPlatform => Some(
            "Adding devices is not available on this system yet. Pair it in the system Bluetooth \
             settings; it then appears in `dcx list`."
                .to_owned(),
        ),
    }
}

/// Runs `dcx scan` on a small runtime of its own; the manager runs on its own threads.
pub(crate) fn scan(app: &App, seconds: u64, all: bool) -> Result<u8, Failure> {
    block_on(run_scan(
        app.own()?,
        seconds,
        all,
        &mut StdTerminal::default(),
    ))
}

/// Runs `dcx pair` on a small runtime of its own.
pub(crate) fn pair(app: &App, target: &str) -> Result<u8, Failure> {
    block_on(run_pair(app.own()?, target, &mut StdTerminal::default()))
}

fn block_on(f: impl Future<Output = u8>) -> Result<u8, Failure> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Failure::new(1, format!("Cannot start the scan: {e}")))?;
    Ok(runtime.block_on(f))
}

/// `dcx scan`: lists what is nearby for `seconds`, or until Ctrl-C. Returns the exit code.
pub(crate) async fn run_scan(
    m: &DeviceManager,
    seconds: u64,
    all: bool,
    t: &mut impl Terminal,
) -> u8 {
    run_scan_with(m, seconds, all, t, Interrupt::ctrl_c()).await
}

/// [`run_scan`] with the interrupt given.
///
/// The list is printed once, at the end: a row's name and model hint can arrive after the row, and
/// a line printed early would show a guess as the answer.
pub(crate) async fn run_scan_with(
    m: &DeviceManager,
    seconds: u64,
    all: bool,
    t: &mut impl Terminal,
    mut interrupt: Interrupt<'_>,
) -> u8 {
    let mut scan = m.scan();
    outln(
        t,
        &format!("Scanning for {seconds} seconds. Press Ctrl-C to stop early."),
    );
    let deadline = after(Duration::from_secs(seconds));
    let mut view = scan.view();
    // A scan that ends resets the adapter to Unknown, so the last report that was not Unknown is
    // the one that counts (a fault seen mid-scan is not lost).
    let mut adapter = AdapterView::Unknown;
    loop {
        if view.adapter != AdapterView::Unknown {
            adapter = view.adapter.clone();
        }
        tokio::select! {
            () = interrupt.fire() => break,
            () = sleep_until(deadline) => break,
            v = scan.changed() => view = v,
        }
    }
    drop(scan);
    if let Some(notice) = adapter_notice(&adapter) {
        errln(t, &notice);
        return FAILED;
    }
    let shown: Vec<&NearbyRow> = view
        .rows
        .iter()
        .filter(|r| all || r.audio_looking || r.paired)
        .collect();
    let hidden = view.rows.len().saturating_sub(shown.len());
    let (nameless, listed): (Vec<&NearbyRow>, Vec<&NearbyRow>) =
        shown.iter().partition(|r| r.counted_only() && !r.paired);
    for row in &listed {
        outln(
            t,
            &format!("{}  {}  {}", row.id.short(), name_of(row), tag(row)),
        );
    }
    if !nameless.is_empty() {
        outln(t, &format!("{} more without a name", nameless.len()));
    }
    // No devices (mock :1160 without its "yet"; interim copy, G65) or only hidden ones (mock :1188).
    match (shown.is_empty(), hidden) {
        (true, 0) => outln(
            t,
            "No devices found. Check that the device is on and in pairing mode, and close to this \
             computer. Devices already paired are listed by `dcx list`.",
        ),
        (true, n) => outln(
            t,
            &format!(
                "No audio devices found. {}; `--all` lists them.",
                hidden_note(n)
            ),
        ),
        (false, 0) => {}
        (false, n) => outln(t, &format!("{}; `--all` lists them.", hidden_note(n))),
    }
    DONE
}

/// "1 other device seen in this scan is hidden" (mock :1188 says "other devices seen in this scan
/// are hidden").
fn hidden_note(n: usize) -> String {
    if n == 1 {
        "1 other device seen in this scan is hidden".to_owned()
    } else {
        format!("{n} other devices seen in this scan are hidden")
    }
}

/// The part pairing acts on: always the whole device (the same word the app's dialog uses).
const PAIR_PART: &str = "Whole device";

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
                    "In the dcx command-line tool for now, once it is confirmed as that model. \
                     Untested on hardware."
                }
                Support::NotPorted => "None until it is recognised, normal audio device",
            },
        ),
        None if row.low_energy && !row.audio_looking => (
            "Not recognised".to_owned(),
            "None. Device Center has no controls for it.",
        ),
        None => (
            "Not recognised".to_owned(),
            "None until it is recognised, normal audio device",
        ),
    };
    format!(
        "Device    {}\nModel     {model}\nControls  {controls}\nPart      {PAIR_PART}\nEffect    {}\n",
        name_of(row),
        dc_api::PAIR_EFFECT
    )
}

pub(crate) fn yes(line: &str) -> bool {
    let line = line.trim();
    line.eq_ignore_ascii_case("y") || line.eq_ignore_ascii_case("yes")
}

/// `482915` as `482 915`.
fn grouped(n: u32) -> String {
    let n = n % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}
