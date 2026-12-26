//! Sound presets stored in the headphones (`dc_api::sound_preset`), as the app holds them: the copy
//! of the old values, and the one change that runs.
//!
//! The copy is read and written on worker threads. The first request of a change is sent only once
//! the copy is on disk. Requests go out through [`Writes`](crate::writes::Writes), as every other.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use dc_api::sound_preset::{
    End, Job, Next, Offer, Original, Originals, OriginalsError, SoundPreset, current, offer_of,
};
use dc_api::{ApiError, DeviceSnapshot, EqPreset, Equalizer, Repaint, Setting, WriteOutcome};
use dc_core::{DeviceId, Timestamp};

use super::AppCore;
use crate::route::{Route, SubPage};
use crate::view::sound_presets::{Copy, Doing, Notice, State};

/// How soon the app looks again while a worker or a wait is due.
const SOON: Duration = Duration::from_millis(100);

type Loaded = Result<Original, OriginalsError>;

/// What the page asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetIntent {
    /// Choose the slot, so what is in it can be seen.
    Open,
    /// Put a preset in the slot, over the values shown.
    Store(SoundPreset, [i8; 6]),
    /// Put the original back, over the values shown.
    PutBack([i8; 6]),
}

/// Where the running change is.
enum Stage {
    /// The copy is being read again and written; then this is sent.
    Saving(Receiver<Loaded>, Setting),
    /// To be sent as soon as no other request of the device waits.
    ToSend(Setting),
    /// Sent.
    Sent,
    /// Waiting until then.
    Until(Timestamp),
}

struct Running {
    device: DeviceId,
    what: Doing,
    /// `None` while only the slot is chosen.
    job: Option<Job>,
    /// The copy, as it is on disk once the change is sent.
    copy: Original,
    stage: Stage,
}

/// The app's side of the presets in the headphones.
pub struct SoundPresets {
    originals: Option<Originals>,
    repaint: Repaint,
    /// The device whose page is open: its copy is read again each time it opens.
    shown: Option<DeviceId>,
    reading: Option<(DeviceId, Receiver<Loaded>)>,
    copies: BTreeMap<DeviceId, Loaded>,
    running: Option<Running>,
    notice: Option<(DeviceId, Notice)>,
}

impl Default for SoundPresets {
    /// Without a folder: nothing can be kept, so nothing is changed.
    fn default() -> Self {
        Self {
            originals: None,
            repaint: std::sync::Arc::new(|| {}),
            shown: None,
            reading: None,
            copies: BTreeMap::new(),
            running: None,
            notice: None,
        }
    }
}

/// Runs `work` on its own thread. When no thread can start, the answer never comes and the
/// receiver says so.
fn on_a_thread<T: Send + 'static>(
    repaint: &Repaint,
    work: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let (tx, rx) = channel();
    let repaint = Repaint::clone(repaint);
    let started = std::thread::Builder::new()
        .name("dc-sound-originals".to_owned())
        .spawn(move || {
            let _ = tx.send(work());
            repaint();
        });
    if let Err(error) = started {
        tracing::warn!(kind = ?error.kind(), "no thread for the copy of the old sound");
    }
    rx
}

const GONE: OriginalsError = OriginalsError::Io(std::io::ErrorKind::Other);

/// A worker's answer, if it is there; a worker that went away failed.
fn answer<T>(rx: &Receiver<Result<T, OriginalsError>>) -> Option<Result<T, OriginalsError>> {
    match rx.try_recv() {
        Ok(answer) => Some(answer),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(GONE)),
    }
}

impl SoundPresets {
    /// The presets, with the copies inside `dir`.
    #[must_use]
    pub fn in_data_dir(dir: &Path, repaint: Repaint) -> Self {
        Self {
            originals: Some(Originals::in_data_dir(dir)),
            repaint,
            ..Self::default()
        }
    }

    fn state(&self, id: DeviceId) -> State<'_> {
        State {
            copy: match self.copies.get(&id) {
                None if self.originals.is_some() => Copy::Reading,
                Some(Ok(original)) => Copy::Read(original),
                None | Some(Err(_)) => Copy::Unreadable,
            },
            doing: self.running.as_ref().filter(|r| r.device == id).map(|r| {
                let checking = r.job.as_ref().is_some_and(Job::checking);
                (r.what, checking)
            }),
            busy: self.running.is_some(),
            notice: self.notice.filter(|(of, _)| *of == id).map(|(_, n)| n),
        }
    }

    /// The page of `shown` is open, or none is.
    fn show(&mut self, shown: Option<DeviceId>) {
        if shown == self.shown {
            return;
        }
        self.shown = shown;
        self.notice = None;
        let (Some(id), Some(originals)) = (shown, self.originals.clone()) else {
            return;
        };
        self.reading = Some((id, on_a_thread(&self.repaint, move || originals.load(id))));
    }

    fn poll_reading(&mut self) -> bool {
        let Some((id, Some(read))) = self.reading.as_ref().map(|(id, rx)| (*id, answer(rx))) else {
            return false;
        };
        self.reading = None;
        // A change that runs knows better than a copy read before it.
        if self.running.as_ref().is_none_or(|r| r.device != id) {
            self.copies.insert(id, read);
        }
        true
    }

    /// Reads the copy of `id` again, changes it and writes it, on a worker. It is read again because
    /// `dcx` may have written it since the page was opened.
    fn save(
        &self,
        id: DeviceId,
        change: impl FnOnce(&mut Original) + Send + 'static,
    ) -> Receiver<Loaded> {
        let originals = self.originals.clone();
        on_a_thread(&self.repaint, move || {
            let originals = originals.ok_or(GONE)?;
            let mut copy = originals.load(id)?;
            change(&mut copy);
            originals.save(id, &copy)?;
            Ok(copy)
        })
    }

    /// Begins what the page asked for. Nothing is begun while another change runs, before the copy
    /// is read, or over values the page did not show.
    fn begin(&mut self, device: &DeviceSnapshot, offer: &Offer, ask: PresetIntent) {
        let id = device.id;
        let Some(Ok(copy)) = self.copies.get(&id) else {
            return;
        };
        if self.running.is_some() {
            return;
        }
        let copy = copy.clone();
        let now = current(device);
        let (what, job, first, saved) = match ask {
            PresetIntent::Open => {
                let before = now.map(|n| n.preset).filter(|p| can_choose(*p));
                let saved = self.save(id, move |copy| {
                    if copy.replaced.is_none() {
                        copy.before = before;
                    }
                });
                let first = Setting::EqPreset(offer.slot);
                (Doing::Opening, None, first, saved)
            }
            PresetIntent::Store(preset, shown) => {
                let Some(new) = offer.bands(preset) else {
                    return;
                };
                let Ok((job, first)) = Job::begin(offer, now, shown, new, None) else {
                    return;
                };
                let saved = self.save(id, move |copy| copy.replace(shown, new));
                (Doing::Storing(preset), Some(job), first, saved)
            }
            PresetIntent::PutBack(shown) => {
                let Some(old) = copy.replaced.as_ref().map(|r| r.bands) else {
                    return;
                };
                let Ok((job, first)) = Job::begin(offer, now, shown, old, copy.before) else {
                    return;
                };
                // As the page showed it; there is nothing to change in it.
                let saved = self.save(id, |_| {});
                (Doing::PuttingBack, Some(job), first, saved)
            }
        };
        self.notice = None;
        self.running = Some(Running {
            device: id,
            what,
            job,
            copy,
            stage: Stage::Saving(saved, first),
        });
    }

    /// Ends the running change with `end`.
    fn end(&mut self, end: End) {
        let Some(run) = self.running.take() else {
            return;
        };
        let id = run.device;
        let notice = match (run.what, end) {
            // The slot shows what it has; there is nothing to say.
            (Doing::Opening, End::Kept | End::KeptNotSelected) => None,
            (Doing::PuttingBack, end @ (End::Kept | End::KeptNotSelected)) => {
                if let Some(originals) = self.originals.clone() {
                    let _ = on_a_thread(&self.repaint, move || {
                        if let Err(error) = originals.forget(id) {
                            tracing::warn!(%error, "the copy of the old sound was not removed");
                        }
                    });
                }
                self.copies.insert(id, Ok(Original::default()));
                let before = run.copy.before;
                self.notice = Some((id, Notice::Restored(before, end == End::Kept)));
                return;
            }
            (what, End::Kept | End::KeptNotSelected) => Some(Notice::Kept(what)),
            (what, End::NotKept | End::Refused(_)) => Some(Notice::NotKept(what)),
        };
        self.copies.insert(id, Ok(run.copy));
        self.notice = notice.map(|n| (id, n));
    }
}

/// Whether the app can choose this preset again.
fn can_choose(preset: EqPreset) -> bool {
    !matches!(preset, EqPreset::Unknown(_))
}

impl AppCore {
    /// The core with the presets' copies kept in `presets`' folder.
    #[must_use]
    pub fn with_sound_presets(mut self, presets: SoundPresets) -> Self {
        self.sound_presets = presets;
        self
    }

    /// As [`AppCore::with_sound_presets`], on a core that runs.
    #[cfg(feature = "test-seams")]
    pub fn use_sound_presets(&mut self, presets: SoundPresets) {
        self.sound_presets = presets;
    }

    /// What the presets' page of `device` shows.
    pub fn sound_presets_page(
        &self,
        device: &DeviceSnapshot,
    ) -> Option<crate::view::sound_presets::Page> {
        let writing = self.write_pending(device.id);
        crate::view::sound_presets::page(device, self.sound_presets.state(device.id), writing)
    }

    /// Whether a change of a preset in the headphones runs.
    pub fn sound_preset_running(&self) -> bool {
        self.sound_presets.running.is_some()
    }

    /// Whether a worker reads or writes the copy (tests let it finish before time moves on).
    #[cfg(feature = "test-seams")]
    pub fn sound_preset_file_busy(&self) -> bool {
        let saving = self.sound_presets.running.as_ref();
        self.sound_presets.reading.is_some()
            || saving.is_some_and(|r| matches!(r.stage, Stage::Saving(..)))
    }

    /// Does what the presets' page of a device asks for.
    pub(crate) fn sound_preset(&mut self, id: DeviceId, ask: PresetIntent) {
        if self.write_pending(id) {
            return;
        }
        let Some(device) = self.devices.iter().find(|d| d.id == id) else {
            return;
        };
        if let Some(offer) = offer_of(device) {
            self.sound_presets.begin(device, offer, ask);
        }
    }

    /// The presets' part of a tick. `answers` are the requests answered in it. Returns whether
    /// anything to draw changed.
    pub(super) fn tick_sound_presets(
        &mut self,
        answers: &[(DeviceId, Result<WriteOutcome, ApiError>)],
    ) -> bool {
        self.sound_presets.show(match self.route {
            Route::Sub(id, SubPage::SoundPresets) => Some(id),
            Route::Sub(..)
            | Route::Home
            | Route::Batteries
            | Route::Device(_)
            | Route::Input(..)
            | Route::Check(_)
            | Route::Settings
            | Route::AddDevice
            | Route::OneColour
            | Route::Scenes(_)
            | Route::Actions(_) => None,
        });
        let mut changed = self.sound_presets.poll_reading();
        // Each step is one of a few, so this ends.
        while self.step_sound_preset(answers) {
            changed = true;
        }
        changed
    }

    /// The next step of the running change. Returns whether there was one.
    fn step_sound_preset(
        &mut self,
        answers: &[(DeviceId, Result<WriteOutcome, ApiError>)],
    ) -> bool {
        let now = self.clock.now();
        let Some(run) = &mut self.sound_presets.running else {
            return false;
        };
        let id = run.device;
        let equalizer: Option<Equalizer> =
            self.devices.iter().find(|d| d.id == id).and_then(current);
        let next = match &run.stage {
            Stage::Saving(saved, first) => {
                let first = *first;
                match answer(saved) {
                    None => return false,
                    Some(Ok(copy)) => {
                        run.copy = copy;
                        Next::Send(first)
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, "the old sound was not kept, so it was not changed");
                        self.sound_presets.running = None;
                        self.sound_presets.notice = Some((id, Notice::NoCopy));
                        return true;
                    }
                }
            }
            Stage::ToSend(setting) => {
                let setting = *setting;
                // Another request of the device waits: its answer ticks again.
                if self.writes.pending(id) {
                    return false;
                }
                run.stage = Stage::Sent;
                if !self.request_write(id, setting) {
                    self.sound_presets.end(End::Refused(ApiError::NotConnected));
                }
                return true;
            }
            Stage::Sent => {
                let Some((_, answer)) = answers.iter().find(|(of, _)| *of == id) else {
                    return false;
                };
                match (&mut run.job, answer) {
                    (Some(job), answer) => job.answered(answer.clone(), equalizer),
                    (None, Ok(WriteOutcome::Confirmed)) => Next::Done(End::Kept),
                    (None, _) => Next::Done(End::NotKept),
                }
            }
            Stage::Until(at) if now < *at => return false,
            Stage::Until(_) => match &mut run.job {
                Some(job) => job.waited(equalizer),
                None => Next::Done(End::NotKept),
            },
        };
        match next {
            Next::Send(setting) => run.stage = Stage::ToSend(setting),
            Next::Wait(wait) => {
                let ms = i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
                let at = now.as_millis().saturating_add(ms);
                run.stage = Stage::Until(Timestamp::from_millis(at));
            }
            Next::Done(end) => self.sound_presets.end(end),
        }
        true
    }

    /// When to look again for the presets, if something of theirs is due.
    pub(super) fn sound_presets_due(&self) -> Option<Duration> {
        let waits = self
            .sound_presets
            .running
            .as_ref()
            .is_some_and(|r| matches!(r.stage, Stage::Until(_) | Stage::Saving(..)));
        (waits || self.sound_presets.reading.is_some()).then_some(SOON)
    }
}
