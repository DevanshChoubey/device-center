//! The short visit in Corsair's special mode, with the device in hand: the note on disk and the time limits of
//! [`dc_protocol::corsair_visit::Visit`], for the mouse and the headset alike.
//!
//! The note says that a device is owed the way back. It is on the disk before the special mode is switched on, and goes only when the device
//! says that it is back. It names the kind of device and holds a one-way mark of the USB serial number, mixed with a random number that is made
//! for each note. The mark goes nowhere else: no log, no report, no recording, no output.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dc_core::Timestamp;
use dc_protocol::corsair_visit::{
    ANSWER, Device, End, Frame, LIMIT, Property, Reply, Step, Visit, ask_mode, question, reply,
};
use serde::{Deserialize, Serialize};

use crate::headsets::SpecialMode;
use crate::input_devices::whole;

const FILE: &str = "corsair-visits.json";
const LOCK: &str = "corsair-visits.lock";
/// Where a file goes that cannot be understood. One is kept.
const ASIDE: &str = "corsair-visits.broken.json";
/// Every device that a note can be about.
const DEVICES: [Device; 2] = [Device::Ironclaw, Device::VirtuosoXt];
/// A note about a device that did not come back for this long goes away.
const KEEP: Duration = Duration::from_hours(30 * 24);
/// The most reports that are thrown away before a question.
const STALE: usize = 32;

/// One device that is owed the way back.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Note {
    device: Device,
    /// When it was written, in milliseconds since 1970.
    at: i64,
    random: [u8; 32],
    /// `None` for a device without a serial number.
    mark: Option<[u8; 32]>,
    /// Written after a file that could not be understood: any device of this kind may be owed the way back, and is asked for its mode first.
    #[serde(default)]
    perhaps: bool,
}

fn mark(random: &[u8; 32], serial: &str) -> [u8; 32] {
    *blake3::keyed_hash(random, serial.as_bytes()).as_bytes()
}

impl Note {
    /// Whether it is about this very device, as far as the serial number tells. One without a number is never one that had a number.
    fn is_of(&self, device: Device, serial: Option<&str>) -> bool {
        let same = match (self.mark, serial) {
            (Some(ours), Some(serial)) => ours == mark(&self.random, serial),
            (None, None) => true,
            (None, Some(_)) | (Some(_), None) => false,
        };
        self.device == device && (self.perhaps || same)
    }

    fn is_old(&self, now: Timestamp) -> bool {
        let age = now.as_millis().saturating_sub(self.at);
        u64::try_from(age).is_ok_and(|age| Duration::from_millis(age) > KEEP)
    }
}

/// Why nothing can be done now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotNow {
    /// There is no place for the note, or it could not be read or written.
    NoPlace,
    /// Another Device Center is at it.
    Busy,
}

/// The notes on disk.
#[derive(Debug, Clone, Default)]
pub(crate) struct Notes(Option<PathBuf>);

/// The right to change them, until it is dropped.
pub(crate) struct Held<'a> {
    dir: &'a Path,
    _lock: File,
}

impl Notes {
    /// In this folder.
    pub(crate) fn within(dir: &Path) -> Self {
        Self(Some(dir.to_owned()))
    }

    /// Whether a note can be written at all.
    pub(crate) const fn have_a_place(&self) -> bool {
        self.0.is_some()
    }

    fn hold(&self) -> Result<Held<'_>, NotNow> {
        let dir = self.0.as_deref().ok_or(NotNow::NoPlace)?;
        let lock = whole::lock(dir, LOCK).map_err(|_| NotNow::NoPlace)?;
        lock.map(|lock| Held { dir, _lock: lock })
            .ok_or(NotNow::Busy)
    }

    /// Whether nothing is known but that the notes were lost.
    fn is_only_perhaps(&self, with: With<'_>) -> bool {
        let all = self.0.as_deref().and_then(|dir| load(dir).ok());
        let all = all.unwrap_or_default();
        let mut its = all.iter().filter(|n| n.is_of(with.device, with.serial));
        its.all(|n| n.perhaps)
    }

    /// Whether this device is owed the way back. Another one of the same model is not.
    ///
    /// # Errors
    /// [`NotNow::NoPlace`] when the file is there and cannot be read: then nobody knows.
    pub(crate) fn owes(
        &self,
        device: Device,
        serial: Option<&str>,
        now: Timestamp,
    ) -> Result<bool, NotNow> {
        let Some(dir) = self.0.as_deref() else {
            return Ok(false);
        };
        let all = match load(dir) {
            Err(Failure::Broken) => self.hold()?.mend(now)?,
            other => other.map_err(NotNow::from)?,
        };
        Ok(all
            .iter()
            .any(|n| !n.is_old(now) && n.is_of(device, serial)))
    }
}

/// Why the notes were not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    /// The system did not give them.
    Unread,
    /// They are no notes.
    Broken,
}

impl From<Failure> for NotNow {
    fn from(_: Failure) -> Self {
        Self::NoPlace
    }
}

fn load(dir: &Path) -> Result<Vec<Note>, Failure> {
    let bytes = whole::read(dir, FILE).map_err(|_| Failure::Unread)?;
    bytes.map_or_else(
        || Ok(Vec::new()),
        |bytes| serde_json::from_slice(&bytes).map_err(|_| Failure::Broken),
    )
}

impl Held<'_> {
    /// The notes. A file that cannot be understood is put aside, and every device it can have been about is then to be asked.
    fn mend(&self, now: Timestamp) -> Result<Vec<Note>, NotNow> {
        match load(self.dir) {
            // Another program was faster.
            Ok(all) => return Ok(all),
            Err(Failure::Unread) => return Err(NotNow::NoPlace),
            Err(Failure::Broken) => {}
        }
        tracing::warn!("the notes about Corsair devices cannot be understood and are put aside");
        std::fs::copy(self.dir.join(FILE), self.dir.join(ASIDE)).map_err(|_| NotNow::NoPlace)?;
        let perhaps = |device| Note {
            device,
            at: now.as_millis(),
            random: [0; 32],
            mark: None,
            perhaps: true,
        };
        let all = DEVICES.map(perhaps).to_vec();
        // Takes the place of the broken one, so there is no moment without either.
        self.save(&all)?;
        Ok(all)
    }

    fn save(&self, notes: &[Note]) -> Result<(), NotNow> {
        let bytes = serde_json::to_vec(notes).map_err(|_| NotNow::NoPlace)?;
        whole::write(self.dir, FILE, &bytes).map_err(|_| NotNow::NoPlace)
    }

    /// Everything but what is old and what is about this device.
    fn others(
        &self,
        device: Device,
        serial: Option<&str>,
        now: Timestamp,
    ) -> Result<Vec<Note>, NotNow> {
        let mut all = self.mend(now)?;
        all.retain(|n| !n.is_old(now) && !n.is_of(device, serial));
        Ok(all)
    }

    /// Writes that this device is owed the way back, and returns only when it is on the disk.
    fn write(&self, device: Device, serial: Option<&str>, now: Timestamp) -> Result<(), NotNow> {
        let mut random = [0; 32];
        getrandom::fill(&mut random).map_err(|_| NotNow::NoPlace)?;
        let mut all = self.others(device, serial, now)?;
        all.push(Note {
            device,
            at: now.as_millis(),
            random,
            mark: serial.map(|s| mark(&random, s)),
            perhaps: false,
        });
        self.save(&all)
    }

    fn forget(&self, device: Device, serial: Option<&str>, now: Timestamp) {
        let left = self.others(device, serial, now);
        if left.and_then(|left| self.save(&left)).is_err() {
            // It is asked again at the next look, which then finds it in its own mode.
            tracing::warn!("a note about a Corsair device could not be taken away");
        }
    }
}

/// The open interface of one of the two devices.
pub(crate) trait Wire {
    /// Why it cannot be used.
    type Error;
    /// Writes a report.
    fn send(&mut self, frame: &Frame) -> Result<(), Self::Error>;
    /// The next report within `limit`; `None` when none came.
    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, Self::Error>;
}

/// How a visit ended, with what the device said.
pub(crate) struct Ended<E> {
    pub(crate) end: End,
    /// Each number it was asked for after the change.
    pub(crate) now: Vec<(Property, u32)>,
    /// The first error of the interface.
    pub(crate) error: Option<E>,
}

/// Which device it is, and what the visit needs beside it.
#[derive(Clone, Copy)]
pub(crate) struct With<'a> {
    pub(crate) device: Device,
    pub(crate) serial: Option<&'a str>,
    pub(crate) notes: &'a Notes,
    pub(crate) now: Timestamp,
    /// The app closes.
    pub(crate) stop: &'a AtomicBool,
}

/// Throws away what waits, so that a late answer is not taken for the next one.
fn drain<W: Wire>(wire: &mut W) -> Result<(), W::Error> {
    for _ in 0..STALE {
        if wire.next(Duration::ZERO)?.is_none() {
            break;
        }
    }
    Ok(())
}

/// Sends one report and gives `heard` every report after it, until that says that it was the answer. Whether it came.
fn exchange<W: Wire>(
    wire: &mut W,
    frame: &Frame,
    mut heard: impl FnMut(&[u8]) -> bool,
) -> Result<bool, W::Error> {
    drain(wire)?;
    wire.send(frame)?;
    let start = Instant::now();
    loop {
        let left = ANSWER.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Ok(false);
        }
        match wire.next(left)? {
            Some(report) if heard(&report) => return Ok(true),
            Some(_) => {}
            None => return Ok(false),
        }
    }
}

/// Makes a visit, or sends the way back that is owed. Nobody else can start one meanwhile.
///
/// # Errors
/// [`NotNow`], and then nothing was sent.
pub(crate) fn run<W: Wire>(
    mut visit: Visit,
    wire: &mut W,
    with: With<'_>,
) -> Result<Ended<W::Error>, NotNow> {
    let held = with.notes.hold()?;
    let start = Instant::now();
    let mut error = None;
    loop {
        if start.elapsed() >= LIMIT || with.stop.load(Ordering::Relaxed) {
            visit.hurry();
        }
        match visit.step() {
            Step::Send(frame) => match exchange(wire, &frame, |r| visit.heard(r)) {
                Ok(true) => {}
                Ok(false) => visit.silence(),
                Err(e) => {
                    error.get_or_insert(e);
                    visit.silence();
                }
            },
            Step::Note => {
                let saved = held.write(with.device, with.serial, with.now);
                visit.noted(saved.is_ok());
            }
            Step::Forget => {
                held.forget(with.device, with.serial, with.now);
                visit.forgotten();
            }
            Step::End(end) => {
                return Ok(Ended {
                    end,
                    now: visit.now().to_vec(),
                    error,
                });
            }
        }
    }
}

/// Sends the way back when it is owed, and says where the device stands afterwards. `open` opens its interface; `before` is where it stood.
pub(crate) fn settle<W: Wire>(
    before: SpecialMode,
    with: With<'_>,
    open: impl FnOnce() -> Option<W>,
) -> SpecialMode {
    if !with.notes.have_a_place() {
        return SpecialMode::NoNote;
    }
    let owed = match before {
        SpecialMode::StillOwed => SpecialMode::StillOwed,
        SpecialMode::Never
        | SpecialMode::Before
        | SpecialMode::Owed
        | SpecialMode::Back
        | SpecialMode::AnotherProgram
        | SpecialMode::JustWoke
        | SpecialMode::NoNote => SpecialMode::Owed,
    };
    match with.notes.owes(with.device, with.serial, with.now) {
        Err(_) => SpecialMode::NoNote,
        Ok(false) => match before {
            SpecialMode::AnotherProgram => {
                let asked = open().map(|mut wire| is_in_its_own_mode(&mut wire, with.device));
                if matches!(asked, Some(Ok(Some(true)))) {
                    SpecialMode::Before
                } else {
                    before
                }
            }
            // The half minute after waking up ends with the clock (`SpecialMode::after_waking`).
            SpecialMode::Back | SpecialMode::JustWoke => before,
            SpecialMode::Never
            | SpecialMode::Before
            | SpecialMode::Owed
            | SpecialMode::StillOwed
            | SpecialMode::NoNote => SpecialMode::Before,
        },
        Ok(true) => match open().map(|mut wire| way_back(&mut wire, with)) {
            // It never was there, as far as anybody knows.
            Some(Ok(None)) => SpecialMode::Before,
            Some(Ok(Some(End::Back))) => SpecialMode::Back,
            // Another Device Center makes its visit now: the note is that one's.
            Some(Err(NotNow::Busy)) => before,
            Some(Ok(_) | Err(NotNow::NoPlace)) | None => owed,
        },
    }
}

/// Sends the way back. `None`: the note says only that the device may be owed it, and the device says that it is in its own mode.
fn way_back<W: Wire>(wire: &mut W, with: With<'_>) -> Result<Option<End>, NotNow> {
    if with.notes.is_only_perhaps(with)
        && matches!(is_in_its_own_mode(wire, with.device), Ok(Some(true)))
    {
        let held = with.notes.hold()?;
        held.forget(with.device, with.serial, with.now);
        return Ok(None);
    }
    run(Visit::way_back(with.device), wire, with).map(|ended| Some(ended.end))
}

/// Reads one number, once the device said it twice. It needs no visit. `None` when it does not have it, or did not answer.
pub(crate) fn read<W: Wire>(
    wire: &mut W,
    device: Device,
    property: Property,
) -> Result<Option<u32>, W::Error> {
    match question(device, property) {
        Ok(frame) => twice(wire, device, &frame),
        Err(_) => Ok(None),
    }
}

/// Whether the device is in its own mode. It needs no visit. `None` when it did not say.
pub(crate) fn is_in_its_own_mode<W: Wire>(
    wire: &mut W,
    device: Device,
) -> Result<Option<bool>, W::Error> {
    let mode = twice(wire, device, &ask_mode(device))?;
    Ok(mode.map(|mode| mode == 1))
}

fn twice<W: Wire>(wire: &mut W, device: Device, frame: &Frame) -> Result<Option<u32>, W::Error> {
    let mut last = None;
    // The third one settles it when the first was of another question.
    for _ in 0..3 {
        let mut said = None;
        exchange(wire, frame, |report| {
            said = reply(device, report);
            said.is_some()
        })?;
        match said {
            Some(Reply::Value(value)) if last == Some(value) => return Ok(last),
            Some(Reply::Value(value)) => last = Some(value),
            Some(Reply::Taken | Reply::Refused) | None => return Ok(None),
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
