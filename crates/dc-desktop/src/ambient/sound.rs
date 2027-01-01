//! How loud the default output plays, from `parec` on its monitor: 8000 values a second, of which only a level is kept.
//!
//! **Never a microphone.** The source is named: the monitor of the default output. After `parec` began, `pactl` is asked
//! which source its stream is on; only a stream on a monitor is listened to. One `pactl subscribe` stays beside it and
//! says when a stream, a source, an output or the server changed: before the next level is given, the source is asked
//! again. When that cannot be seen, or the subscription ends, nothing is listened to. `pactl` is asked with `LC_ALL=C`,
//! and not waited for for long.
//!
//! Stopping waits for nothing: the thread is told, its `parec` is ended, and it ends by itself.

use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::{NoSource, Quiet};

/// A tenth of a second of 16 bit mono at 8000 a second.
const PART: usize = 1600;
/// The mean value of a loud sound, which counts as 100.
const LOUD: u64 = 8000;
/// After how many parts a level is given: twice a second.
const LEVEL_EVERY: u32 = 5;
/// How long `pactl` has to answer.
const PACTL_WITHIN: Duration = Duration::from_secs(2);
/// How long before it is tried again.
const AGAIN: Duration = Duration::from_secs(3);
/// How long the stream is waited for in `pactl`'s list.
const APPEARS: u32 = 20;
const STEP: Duration = Duration::from_millis(100);

struct Shared {
    heard: Mutex<Result<u8, Quiet>>,
    /// The programs that run, so that dropping can end them and with them their output.
    children: Mutex<Vec<Child>>,
    changed: Arc<dyn Fn() + Send + Sync>,
    stopping: AtomicBool,
}

impl Shared {
    fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// Keeps a program that just began, so that stopping ends it; one that began too late is ended here.
    fn hold(&self, mut child: Child) -> bool {
        let mut held = self.children.lock().unwrap_or_else(PoisonError::into_inner);
        if self.stopping() {
            drop(held);
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        held.push(child);
        true
    }

    fn say(&self, now: Result<u8, Quiet>) {
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        let differs = *heard != now;
        *heard = now;
        drop(heard);
        if differs {
            (self.changed)();
        }
    }

    fn end_children(&self) {
        let mut held = self.children.lock().unwrap_or_else(PoisonError::into_inner);
        let children = std::mem::take(&mut *held);
        drop(held);
        for mut child in children {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The programs that are run.
struct Programs {
    pactl: PathBuf,
    parec: PathBuf,
    again: Duration,
}

pub(super) struct Recording {
    shared: Arc<Shared>,
    stop: Sender<()>,
}

impl Recording {
    pub(super) fn start(changed: Arc<dyn Fn() + Send + Sync>) -> Result<Self, NoSource> {
        let found = |name: &str| {
            let path = std::env::var_os("PATH")?;
            std::env::split_paths(&path)
                .map(|d| d.join(name))
                .find(|p| p.is_file())
        };
        let (Some(pactl), Some(parec)) = (found("pactl"), found("parec")) else {
            return Err(NoSource::NoProgram);
        };
        let programs = Programs {
            pactl,
            parec,
            again: AGAIN,
        };
        Self::start_with(programs, changed)
    }

    fn start_with(
        programs: Programs,
        changed: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, NoSource> {
        let shared = Arc::new(Shared {
            heard: Mutex::new(Err(Quiet::NotYet)),
            children: Mutex::new(Vec::new()),
            changed,
            stopping: AtomicBool::new(false),
        });
        let theirs = Arc::clone(&shared);
        let (stop, stopped) = channel();
        std::thread::Builder::new()
            .name("dc-sound-level".to_owned())
            .spawn(move || run(&programs, &theirs, &stopped))
            .map_err(|_| NoSource::NotHere)?;
        Ok(Self { shared, stop })
    }

    pub(super) fn heard(&self) -> Result<u8, Quiet> {
        *self
            .shared
            .heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        let _ = self.stop.send(());
        // Its output ends, and with it the reading. The thread is not waited for: this can be the window's.
        self.shared.end_children();
    }
}

/// Listens, and begins anew after a pause whenever that ends.
fn run(programs: &Programs, shared: &Shared, stopped: &Receiver<()>) {
    loop {
        let why = listen(programs, shared, stopped);
        shared.end_children();
        let Some(why) = why else { return };
        shared.say(Err(why));
        match stopped.recv_timeout(programs.again) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// What `pactl` says; `None` when it failed, took too long, or nobody wants to know any more.
fn asked(pactl: &Path, shared: &Shared, args: &[&str]) -> Option<String> {
    if shared.stopping() {
        return None;
    }
    let mut child = Command::new(pactl)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let (send, said) = channel();
    let reader = std::thread::Builder::new().spawn(move || {
        let mut text = Vec::new();
        let _ = send.send(out.read_to_end(&mut text).ok().map(|_| text));
    });
    let until = Instant::now().checked_add(PACTL_WITHIN);
    let text = loop {
        match said.recv_timeout(STEP) {
            Ok(text) => break text,
            Err(RecvTimeoutError::Timeout)
                if !shared.stopping() && until.is_some_and(|u| Instant::now() < u) => {}
            Err(_) => break None,
        }
    };
    if reader.is_err() || text.is_none() {
        let _ = child.kill();
    }
    let done = child.wait().ok()?;
    let text = text.filter(|_| done.success())?;
    Some(String::from_utf8_lossy(&text).into_owned())
}

/// The monitor of the default output, when there is one.
fn monitor(pactl: &Path, shared: &Shared) -> Option<String> {
    let sink = asked(pactl, shared, &["get-default-sink"])?;
    let wanted = format!("{}.monitor", sink.trim());
    let sources = asked(pactl, shared, &["list", "short", "sources"])?;
    let there = sources
        .lines()
        .any(|l| l.split('\t').nth(1) == Some(wanted.as_str()));
    there.then_some(wanted)
}

/// Whether the stream of the program `pid` is on the source `monitor`; `None` while it is not listed.
fn on_monitor(pactl: &Path, shared: &Shared, pid: u32, monitor: &str) -> Option<bool> {
    let outputs = asked(pactl, shared, &["list", "source-outputs"])?;
    let source = source_of(&outputs, pid)?;
    let sources = asked(pactl, shared, &["list", "short", "sources"])?;
    let name = sources.lines().find_map(|l| {
        let mut parts = l.split('\t');
        (parts.next()?.trim() == source).then(|| parts.next())?
    })?;
    Some(name == monitor)
}

/// What `pactl subscribe` said since it was last looked at.
#[derive(Default)]
struct Heard {
    changed: AtomicBool,
    ended: AtomicBool,
}

/// Whether a line of `pactl subscribe` can mean that the stream is on another source now.
fn may_have_moved(line: &str) -> bool {
    let what = line.split(" on ").nth(1).and_then(|w| w.split(' ').next());
    matches!(what, Some("source-output" | "source" | "sink" | "server"))
}

/// Starts the subscription and reads it on a thread of its own.
fn subscribe(pactl: &Path, shared: &Shared) -> Option<Arc<Heard>> {
    let mut child = Command::new(pactl)
        .arg("subscribe")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let out = child.stdout.take()?;
    if !shared.hold(child) {
        return None;
    }
    let heard = Arc::new(Heard::default());
    let theirs = Arc::clone(&heard);
    std::thread::Builder::new()
        .name("dc-sound-moves".to_owned())
        .spawn(move || {
            let lines = BufReader::new(out).lines().map_while(Result::ok);
            for _ in lines.filter(|l| may_have_moved(l)) {
                theirs.changed.store(true, Ordering::SeqCst);
            }
            theirs.ended.store(true, Ordering::SeqCst);
        })
        .ok()?;
    Some(heard)
}

/// The number of the source that the stream of the program `pid` is on, in the text of `pactl list source-outputs`.
fn source_of(outputs: &str, pid: u32) -> Option<&str> {
    let wanted = format!("application.process.id = \"{pid}\"");
    outputs.split("Source Output #").skip(1).find_map(|block| {
        block.lines().any(|l| l.trim() == wanted).then(|| {
            let line = block.lines().find_map(|l| l.trim().strip_prefix("Source:"));
            line.map(str::trim)
        })?
    })
}

/// One run of `parec`; why it ended, or `None` when it was asked to.
fn listen(programs: &Programs, shared: &Shared, stopped: &Receiver<()>) -> Option<Quiet> {
    let found = monitor(&programs.pactl, shared);
    if shared.stopping() {
        return None;
    }
    let Some(monitor) = found else {
        return Some(Quiet::NoMonitor);
    };
    // Before the first look at the stream, so that no move after it is missed.
    let Some(moves) = subscribe(&programs.pactl, shared) else {
        return (!shared.stopping()).then_some(Quiet::NotRunning);
    };
    let child = Command::new(&programs.parec)
        .args([
            "--raw",
            "--format=s16le",
            "--rate=8000",
            "--channels=1",
            "--latency-msec=100",
            &format!("--device={monitor}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Some(Quiet::NotRunning);
    };
    let pid = child.id();
    let out = child.stdout.take();
    if !shared.hold(child) {
        return None;
    }
    let Some(mut out) = out else {
        return Some(Quiet::NotRunning);
    };
    // Nothing of it is counted before it is seen to be on the monitor.
    let mut seen = None;
    for _ in 0..APPEARS {
        seen = on_monitor(&programs.pactl, shared, pid, &monitor);
        if seen.is_some() {
            break;
        }
        match stopped.recv_timeout(STEP) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
    if shared.stopping() {
        return None;
    }
    match seen {
        Some(true) => {}
        Some(false) => return Some(Quiet::NoMonitor),
        None => return Some(Quiet::NotRunning),
    }
    let mut part = [0_u8; PART];
    let mut parts = 0_u32;
    while out.read_exact(&mut part).is_ok() {
        parts = parts.wrapping_add(1);
        if !parts.is_multiple_of(LEVEL_EVERY) {
            continue;
        }
        if moves.ended.load(Ordering::SeqCst) {
            return (!shared.stopping()).then_some(Quiet::NotRunning);
        }
        if moves.changed.swap(false, Ordering::SeqCst) {
            if on_monitor(&programs.pactl, shared, pid, &monitor) != Some(true)
                || self::monitor(&programs.pactl, shared).as_ref() != Some(&monitor)
            {
                // Moved, or another output is the default now: begun anew.
                return (!shared.stopping()).then_some(Quiet::NotRunning);
            }
            // Something changed again meanwhile: looked at before the next level.
            if moves.changed.load(Ordering::SeqCst) {
                continue;
            }
        }
        shared.say(Ok(level_of(&part)));
    }
    match stopped.try_recv() {
        Ok(()) => None,
        Err(_) => Some(Quiet::NotRunning),
    }
}

/// The level of a part, 0 to 100: the square root of the mean value, so that quiet sounds show too.
fn level_of(part: &[u8]) -> u8 {
    let values = part.as_chunks::<2>().0;
    let sum: u64 = values
        .iter()
        .map(|b| u64::from(i16::from_le_bytes(*b).unsigned_abs()))
        .fold(0, u64::saturating_add);
    let count = u64::try_from(values.len()).unwrap_or(1).max(1);
    let mean = sum.checked_div(count).unwrap_or(0).min(LOUD);
    let squared = mean.saturating_mul(10_000).checked_div(LOUD).unwrap_or(0);
    u8::try_from(squared.isqrt()).unwrap_or(100).min(100)
}

#[cfg(test)]
mod tests;
