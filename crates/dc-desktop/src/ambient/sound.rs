//! How loud the default output plays, from `parec` on its monitor: 8000 values a second, of which only a level is kept.

use std::io::Read as _;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread::JoinHandle;

use super::NoSource;

/// No level yet.
const NONE: u8 = u8::MAX;
/// A tenth of a second of 16 bit mono at 8000 a second.
const PART: usize = 1600;
/// The mean value of a loud sound, which counts as 100.
const LOUD: u64 = 8000;

pub(super) struct Recording {
    child: Child,
    level: Arc<AtomicU8>,
    thread: Option<JoinHandle<()>>,
}

impl Recording {
    pub(super) fn start(changed: Arc<dyn Fn() + Send + Sync>) -> Result<Self, NoSource> {
        let mut child = Command::new("parec")
            .args([
                "--raw",
                "--format=s16le",
                "--rate=8000",
                "--channels=1",
                "--latency-msec=100",
                "--device=@DEFAULT_MONITOR@",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| NoSource::NoProgram)?;
        let Some(mut out) = child.stdout.take() else {
            let _ = child.kill();
            return Err(NoSource::NotHere);
        };
        let level = Arc::new(AtomicU8::new(NONE));
        let theirs = Arc::clone(&level);
        let thread = std::thread::Builder::new()
            .name("dc-sound-level".to_owned())
            .spawn(move || {
                let mut part = [0_u8; PART];
                while out.read_exact(&mut part).is_ok() {
                    let now = level_of(&part);
                    if theirs.swap(now, Ordering::Relaxed) != now {
                        changed();
                    }
                }
                theirs.store(NONE, Ordering::Relaxed);
                changed();
            });
        if let Ok(thread) = thread {
            return Ok(Self {
                child,
                level,
                thread: Some(thread),
            });
        }
        let _ = child.kill();
        let _ = child.wait();
        Err(NoSource::NotHere)
    }

    pub(super) fn level(&self) -> Option<u8> {
        Some(self.level.load(Ordering::Relaxed)).filter(|l| *l != NONE)
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        // Its output ends, and with it the thread.
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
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
mod tests {
    use super::*;

    #[test]
    fn silence_is_zero_and_loud_is_a_hundred() {
        assert_eq!(level_of(&[0; PART]), 0);
        let loud: Vec<u8> = std::iter::repeat_n(8000_i16.to_le_bytes(), 100)
            .flatten()
            .collect();
        assert_eq!(level_of(&loud), 100);
        let louder: Vec<u8> = std::iter::repeat_n(i16::MIN.to_le_bytes(), 100)
            .flatten()
            .collect();
        assert_eq!(level_of(&louder), 100);
        let quiet: Vec<u8> = std::iter::repeat_n(80_i16.to_le_bytes(), 100)
            .flatten()
            .collect();
        assert_eq!(level_of(&quiet), 10);
    }
}
