//! Keep music quality on a Mac, kept in a small file, so that the app and `dcx` agree on it and it
//! is still on after the app or the Mac starts again.
//!
//! A headset is named by its [`DeviceId`], never its address (rule D7). Another microphone is
//! named by Core Audio's unique id, which stays in this file, on this Mac.

use std::path::PathBuf;

use dc_core::DeviceId;
use serde_json::{Value, json};

/// More than this is not read.
const MAX_BYTES: u64 = 4096;

/// An input device, as it is found again after it was away.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Input {
    /// A Bluetooth headset's.
    Headset(DeviceId),
    /// Another one, by its Core Audio unique id.
    Other(String),
}

/// What turning it on changed.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Kept {
    /// The default input before; `None` when it needed no change.
    pub(crate) before: Option<Input>,
    /// The microphone apps use while it is on: the one put in its place, or the person's own.
    pub(crate) set: Option<Input>,
}

/// Where it is kept: a file, or this run only.
pub(crate) struct Store {
    file: Option<PathBuf>,
    memory: Option<Kept>,
}

/// The app's data directory on a Mac, as `dc-app` and `dcx` name it.
#[cfg(target_os = "macos")]
pub(crate) fn file_of_this_user() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .map(|home| home.join("Library/Application Support/device-center/music-quality.json"))
}

impl Store {
    pub(crate) fn new(file: Option<PathBuf>) -> Self {
        Self { file, memory: None }
    }

    /// What is kept now: `None` is off. Read from the file each time, as another program of ours
    /// may have changed it.
    pub(crate) fn read(&self) -> Option<Kept> {
        let Some(file) = &self.file else {
            return self.memory.clone();
        };
        use std::io::Read as _;
        let mut text = String::new();
        std::fs::File::open(file)
            .ok()?
            .take(MAX_BYTES)
            .read_to_string(&mut text)
            .ok()?;
        let kept = parse(&text);
        if kept.is_none() {
            tracing::warn!("the file of Keep music quality could not be read: taken as off");
        }
        kept
    }

    /// Keeps `kept`. When the file cannot be written it is kept for this run only.
    pub(crate) fn write(&mut self, kept: Option<Kept>) {
        if let Some(file) = &self.file {
            let written = match &kept {
                None => match std::fs::remove_file(file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                    Ok(()) | Err(_) => Ok(()),
                },
                Some(kept) => save(file, kept),
            };
            if let Err(error) = written {
                tracing::warn!(error = %error.kind(), "Keep music quality lasts for this run only");
                self.file = None;
            }
        }
        self.memory = kept;
    }
}

/// Writes a new file and puts it in the old one's place, so a reader never sees half of it.
fn save(file: &std::path::Path, kept: &Kept) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = file.with_extension("new");
    let input = |i: &Option<Input>| match i {
        None => Value::Null,
        Some(Input::Headset(id)) => json!({ "headset": id.to_string() }),
        Some(Input::Other(uid)) => json!({ "input": uid }),
    };
    let text = json!({ "before": input(&kept.before), "set": input(&kept.set) }).to_string();
    std::fs::write(&new, text)?;
    std::fs::rename(&new, file)
}

fn parse(text: &str) -> Option<Kept> {
    let value: Value = serde_json::from_str(text).ok()?;
    Some(Kept {
        before: input(value.get("before")?)?,
        set: input(value.get("set")?)?,
    })
}

/// One input: `Some(None)` for "none", `None` for one that cannot be read.
#[expect(clippy::option_option, reason = "none and unreadable are different")]
fn input(value: &Value) -> Option<Option<Input>> {
    if value.is_null() {
        return Some(None);
    }
    if let Some(uid) = value.get("input").and_then(Value::as_str) {
        return Some(Some(Input::Other(uid.to_owned())));
    }
    let hex = value.get("headset")?.as_str()?;
    let mut bytes = [0u8; 16];
    if hex.len() != 32 {
        return None;
    }
    for (at, byte) in bytes.iter_mut().enumerate() {
        let from = at.checked_mul(2)?;
        *byte = u8::from_str_radix(hex.get(from..from.checked_add(2)?)?, 16).ok()?;
    }
    Some(Some(Input::Headset(DeviceId::from_bytes(bytes))))
}
