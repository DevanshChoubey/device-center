//! How loud the default output plays, from `parec` on its monitor: 8000 values a second, of which only a level is kept.
//!
//! **Never a microphone.** The source is named: the monitor of the default output. After `parec` began, `pactl` is asked
//! which source its stream is on, and again every two seconds; only a stream on a monitor is listened to. When that
//! cannot be seen, nothing is listened to. `pactl` is asked with `LC_ALL=C`.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use super::{NoSource, Quiet};

/// A tenth of a second of 16 bit mono at 8000 a second.
const PART: usize = 1600;
/// The mean value of a loud sound, which counts as 100.
const LOUD: u64 = 8000;
/// How often, in parts, the source of the stream is looked at again: every two seconds.
const LOOK_EVERY: u32 = 20;
/// How long before it is tried again.
const AGAIN: Duration = Duration::from_secs(3);
/// How long the stream is waited for in `pactl`'s list.
const APPEARS: u32 = 20;
const STEP: Duration = Duration::from_millis(100);

struct Shared {
    heard: Mutex<Result<u8, Quiet>>,
    /// The `parec` that runs, so that dropping can end its output.
    child: Mutex<Option<Child>>,
    changed: Arc<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn say(&self, now: Result<u8, Quiet>) {
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        let differs = *heard != now;
        *heard = now;
        drop(heard);
        if differs {
            (self.changed)();
        }
    }

    fn end_child(&self) {
        let child = self
            .child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(mut child) = child {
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
    thread: Option<JoinHandle<()>>,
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
            child: Mutex::new(None),
            changed,
        });
        let theirs = Arc::clone(&shared);
        let (stop, stopped) = channel();
        let thread = std::thread::Builder::new()
            .name("dc-sound-level".to_owned())
            .spawn(move || run(&programs, &theirs, &stopped))
            .map_err(|_| NoSource::NotHere)?;
        Ok(Self {
            shared,
            stop,
            thread: Some(thread),
        })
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
        let _ = self.stop.send(());
        // Its output ends, and with it the reading.
        self.shared.end_child();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Listens, and begins anew after a pause whenever that ends.
fn run(programs: &Programs, shared: &Shared, stopped: &Receiver<()>) {
    loop {
        let why = listen(programs, shared, stopped);
        shared.end_child();
        let Some(why) = why else { return };
        shared.say(Err(why));
        match stopped.recv_timeout(programs.again) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn asked(pactl: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(pactl)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The monitor of the default output, when there is one.
fn monitor(pactl: &Path) -> Option<String> {
    let sink = asked(pactl, &["get-default-sink"])?;
    let wanted = format!("{}.monitor", sink.trim());
    let sources = asked(pactl, &["list", "short", "sources"])?;
    let there = sources
        .lines()
        .any(|l| l.split('\t').nth(1) == Some(wanted.as_str()));
    there.then_some(wanted)
}

/// Whether the stream of the program `pid` is on the source `monitor`; `None` while it is not listed.
fn on_monitor(pactl: &Path, pid: u32, monitor: &str) -> Option<bool> {
    let outputs = asked(pactl, &["list", "source-outputs"])?;
    let source = source_of(&outputs, pid)?;
    let sources = asked(pactl, &["list", "short", "sources"])?;
    let name = sources.lines().find_map(|l| {
        let mut parts = l.split('\t');
        (parts.next()?.trim() == source).then(|| parts.next())?
    })?;
    Some(name == monitor)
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
    let Some(monitor) = monitor(&programs.pactl) else {
        return Some(Quiet::NoMonitor);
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
    *shared.child.lock().unwrap_or_else(PoisonError::into_inner) = Some(child);
    let Some(mut out) = out else {
        return Some(Quiet::NotRunning);
    };
    // Nothing of it is counted before it is seen to be on the monitor.
    let mut seen = None;
    for _ in 0..APPEARS {
        seen = on_monitor(&programs.pactl, pid, &monitor);
        if seen.is_some() {
            break;
        }
        match stopped.recv_timeout(STEP) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
    match seen {
        Some(true) => {}
        Some(false) => return Some(Quiet::NoMonitor),
        None => return Some(Quiet::NotRunning),
    }
    let mut part = [0_u8; PART];
    let mut parts = 0_u32;
    while out.read_exact(&mut part).is_ok() {
        shared.say(Ok(level_of(&part)));
        parts = parts.wrapping_add(1);
        if parts.is_multiple_of(LOOK_EVERY)
            && (on_monitor(&programs.pactl, pid, &monitor) != Some(true)
                || self::monitor(&programs.pactl).as_ref() != Some(&monitor))
        {
            // Moved, or another output is the default now: begun anew.
            return Some(Quiet::NotRunning);
        }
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
