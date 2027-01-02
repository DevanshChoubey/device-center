//! A curve of earbuds as it was before this app changed it, kept on this computer so it can be put back.
//!
//! One small file in the app's folder: per device and saved curve, the bytes the curve had, and the values this app has sent
//! since. While the earbuds hold one of those, the old copy stands. A curve that is something else, or has another name, was
//! changed or made elsewhere: it becomes the new old copy before anything is sent over it. No change is sent while the file
//! cannot be written.
//!
//! A saved curve's name is the person's own words: it is kept in this file only, to tell one curve from another under the same
//! number, and never logged.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dc_core::DeviceId;
use dc_protocol::edifier::touch::{Gesture, TouchAction};

use crate::disk;
use crate::input_devices::whole;

const FILE: &str = "saved-curves.json";
/// Held while the file is read and written again: the app and `dcx` change it too.
const LOCK: &str = "saved-curves.lock";
/// How long another program's change is waited for; one takes a moment.
const LOCK_WAIT: Duration = Duration::from_millis(500);
/// What is heard of the strength of noise cancelling of earbuds that are sent it with every change of the mode.
const STRENGTHS: &str = "noise-strengths.json";
/// What a tap or hold of Edifier earbuds did before this app first changed it.
const TAPS: &str = "edifier-taps.json";
const TIMERS: &str = "power-off-timers.json";
/// More than every curve of many devices takes.
const LIMIT: usize = 256 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
struct Strength {
    device: DeviceId,
    /// The level byte noise cancelling last reported.
    level: u8,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Tap {
    device: DeviceId,
    /// The group of gestures it was read in: an old action goes back onto the same one alone.
    group: u8,
    gesture: Gesture,
    before: TouchAction,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Timer {
    device: DeviceId,
    /// The menu of durations it was read with: an old value goes back onto the same one alone.
    group: u8,
    /// What it said before this app first changed it, until the device says that again.
    before: Option<u16>,
    /// The last time we sent that the device read back.
    #[serde(default)]
    confirmed: Option<Sent>,
    /// The last time we sent, until it is read back.
    #[serde(default)]
    pending: Option<Sent>,
}

/// A time this app sent, and when: an Edifier reading below it may be what is left of it.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Sent {
    minutes: u16,
    at: i64,
}

impl Sent {
    /// Whether `value` at `now` lies between the minutes sent less the whole minutes since, less one, and the minutes sent.
    /// Once more than the minutes sent and one have passed, the countdown has run out and explains nothing. A clock that
    /// went backwards explains nothing either, and "never" (0) is no countdown.
    fn explains(self, value: u16, now: i64) -> bool {
        let Some(since) = now.checked_sub(self.at).filter(|since| *since >= 0) else {
            return false;
        };
        if since
            > i64::from(self.minutes)
                .saturating_add(1)
                .saturating_mul(60_000)
        {
            return false;
        }
        let since = u16::try_from(since / 60_000).unwrap_or(u16::MAX);
        let least = self.minutes.saturating_sub(since).saturating_sub(1);
        value > 0 && (least..=self.minutes).contains(&value)
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    device: DeviceId,
    /// The number of the curve on the device; 0 where it has one.
    slot: u8,
    name: String,
    /// The old copy: what is sent to put it back.
    before: Vec<u8>,
    /// The old copy's values, as [`Curve::mark`] says them.
    mark: Vec<u8>,
    /// The values the device may hold because of this app: those before its last send, and those it sent.
    ours: Vec<Vec<u8>>,
}

/// A curve as the device holds it now.
pub(crate) struct Curve<'a> {
    /// The number of the curve on the device.
    pub(crate) slot: u8,
    /// Its name; empty where it has none.
    pub(crate) name: &'a str,
    /// Its values, to tell it from another: what this app would send reads back as this.
    pub(crate) mark: Vec<u8>,
}

/// The store; without a folder nothing is kept, so nothing is changed.
#[derive(Debug, Clone, Default)]
pub(crate) struct Curves(Arc<Mutex<Option<PathBuf>>>);

impl Curves {
    /// Keeps the curves in this folder from now on.
    pub(crate) fn keep_in(&self, dir: &Path) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(dir.to_owned());
    }

    /// The strength noise cancelling last reported on `device`, if this computer heard one.
    pub(crate) fn strength(&self, device: DeviceId) -> Option<u8> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let all = strengths(dir.as_deref()?).ok()?;
        all.into_iter()
            .find(|s| s.device == device)
            .map(|s| s.level)
    }

    /// Keeps the strength `device` reported with noise cancelling on.
    pub(crate) fn keep_strength(&self, device: DeviceId, level: u8) -> std::io::Result<()> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(dir) = dir.as_deref() else {
            return Ok(());
        };
        let _lock = lock(dir)?;
        // A file that was read and cannot be understood keeps nothing worth having: it is replaced. One that could not be read
        // is left as it is.
        let mut all = match strengths(dir) {
            Ok(all) => all,
            Err(error) if error.kind() == ErrorKind::InvalidData => Vec::new(),
            Err(error) => return Err(error),
        };
        all.retain(|s| s.device != device);
        all.push(Strength { device, level });
        disk::replace(dir, STRENGTHS, &serde_json::to_string(&all)?)
    }

    /// What the tap or hold did before this app first changed it, if that is kept.
    pub(crate) fn tap_before(
        &self,
        device: DeviceId,
        group: u8,
        gesture: Gesture,
    ) -> Option<TouchAction> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let all = taps(dir.as_deref()?).ok()?;
        all.into_iter()
            .find(|t| t.device == device && t.group == group && t.gesture == gesture)
            .map(|t| t.before)
    }

    /// Before a tap or hold that does `now` is changed: makes sure that an old action is on the disk. The first one stays. An
    /// error means that none is: the file cannot be written, or holds what this app cannot read, which is never written over.
    pub(crate) fn keep_tap(
        &self,
        device: DeviceId,
        group: u8,
        gesture: Gesture,
        now: TouchAction,
    ) -> std::io::Result<()> {
        self.change_taps(|all| {
            let kept = all
                .iter()
                .any(|t| t.device == device && t.group == group && t.gesture == gesture);
            if !kept {
                all.push(Tap {
                    device,
                    group,
                    gesture,
                    before: now,
                });
            }
        })
    }

    /// Forgets the old action once the earbuds show it again.
    pub(crate) fn drop_tap(
        &self,
        device: DeviceId,
        group: u8,
        gesture: Gesture,
    ) -> std::io::Result<()> {
        self.change_taps(|all| {
            all.retain(|t| t.device != device || t.group != group || t.gesture != gesture);
        })
    }

    fn change_taps(&self, change: impl FnOnce(&mut Vec<Tap>)) -> std::io::Result<()> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(dir) = dir.as_deref() else {
            return Err(ErrorKind::NotFound.into());
        };
        let _lock = lock(dir)?;
        let mut all = taps(dir)?;
        change(&mut all);
        disk::replace(dir, TAPS, &serde_json::to_string(&all)?)
    }

    /// The minutes the power-off timer of `device` had before this app first changed it.
    pub(crate) fn timer_before(&self, device: DeviceId, group: u8) -> Option<u16> {
        self.timer(device, group)?.before
    }

    /// The time we sent that `value`, read at `now`, may be what is left of. A time equal to `value` comes first.
    pub(crate) fn sent_behind(
        &self,
        device: DeviceId,
        group: u8,
        value: u16,
        now: i64,
    ) -> Option<u16> {
        let entry = self.timer(device, group)?;
        let explains = [entry.pending, entry.confirmed]
            .into_iter()
            .flatten()
            .filter(|sent| sent.explains(value, now));
        let mut times = explains.map(|sent| sent.minutes).collect::<Vec<_>>();
        times.sort_by_key(|minutes| *minutes != value);
        times.first().copied()
    }

    fn timer(&self, device: DeviceId, group: u8) -> Option<Timer> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let all = timers(dir.as_deref()?).ok()?;
        all.into_iter()
            .find(|t| t.device == device && t.group == group)
    }

    /// Before a timer that says `now` is changed: makes sure that an old value is on the disk, as [`Curves::keep_tap`] does.
    pub(crate) fn keep_timer(&self, device: DeviceId, group: u8, now: u16) -> std::io::Result<()> {
        self.change_timer(device, group, |t| {
            t.before.get_or_insert(now);
        })
    }

    /// Before `minutes` are sent at `at`: they and the time go to the disk.
    pub(crate) fn sending_timer(
        &self,
        device: DeviceId,
        group: u8,
        minutes: u16,
        at: i64,
    ) -> std::io::Result<()> {
        self.change_timer(device, group, |t| t.pending = Some(Sent { minutes, at }))
    }

    /// The device read back what was sent.
    pub(crate) fn took_timer(&self, device: DeviceId, group: u8) -> std::io::Result<()> {
        self.change_timer(device, group, |t| {
            t.confirmed = t.pending.take().or(t.confirmed);
        })
    }

    /// The earbuds say "never": nothing that was sent counts down any more. The old value stays.
    pub(crate) fn forget_sent_timers(&self, device: DeviceId, group: u8) -> std::io::Result<()> {
        let sent = self
            .timer(device, group)
            .is_some_and(|t| t.confirmed.is_some() || t.pending.is_some());
        if !sent {
            return Ok(());
        }
        self.change_timer(device, group, |t| {
            (t.confirmed, t.pending) = (None, None);
        })
    }

    /// Forgets the old value once the earbuds say it again. What was sent stays.
    pub(crate) fn drop_timer(&self, device: DeviceId, group: u8) -> std::io::Result<()> {
        self.change_timer(device, group, |t| t.before = None)
    }

    fn change_timer(
        &self,
        device: DeviceId,
        group: u8,
        change: impl FnOnce(&mut Timer),
    ) -> std::io::Result<()> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(dir) = dir.as_deref() else {
            return Err(ErrorKind::NotFound.into());
        };
        let _lock = lock(dir)?;
        let mut all = timers(dir)?;
        let at = all
            .iter()
            .position(|t| t.device == device && t.group == group);
        let mut entry = at.map_or(
            Timer {
                device,
                group,
                before: None,
                confirmed: None,
                pending: None,
            },
            |at| all.remove(at),
        );
        change(&mut entry);
        if entry.before.is_some() || entry.confirmed.is_some() || entry.pending.is_some() {
            all.push(entry);
        }
        disk::replace(dir, TIMERS, &serde_json::to_string(&all)?)
    }

    /// Before the values `wanted` are sent over `now`, whose bytes are `bytes`: makes sure that an old copy is on the disk. An
    /// error means that it is not: the file cannot be written, or holds what this app cannot read, which is never written over.
    pub(crate) fn keep(
        &self,
        device: DeviceId,
        now: &Curve<'_>,
        bytes: &[u8],
        wanted: &[u8],
    ) -> std::io::Result<()> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(dir) = dir.as_deref() else {
            return Err(ErrorKind::NotFound.into());
        };
        let _lock = lock(dir)?;
        let mut all = read(dir)?;
        let at = all
            .iter()
            .position(|s| s.device == device && s.slot == now.slot);
        let old = at.map(|at| all.remove(at)).filter(|s| s.holds(now));
        let (before, mark) = old.map_or_else(
            || (bytes.to_vec(), now.mark.clone()),
            |s| (s.before, s.mark),
        );
        all.push(Saved {
            device,
            slot: now.slot,
            name: now.name.to_owned(),
            before,
            mark,
            ours: vec![now.mark.clone(), wanted.to_vec()],
        });
        disk::replace(dir, FILE, &serde_json::to_string(&all)?)
    }

    /// The device says that the curve this app sent is `mark` there: that is this app's too, however it differs from what
    /// was sent.
    pub(crate) fn left(&self, device: DeviceId, slot: u8, mark: Vec<u8>) -> std::io::Result<()> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(dir) = dir.as_deref() else {
            return Err(ErrorKind::NotFound.into());
        };
        let _lock = lock(dir)?;
        let mut all = read(dir)?;
        let saved = all
            .iter_mut()
            .find(|s| s.device == device && s.slot == slot);
        let Some(saved) = saved.filter(|s| !s.ours.contains(&mark)) else {
            return Ok(());
        };
        saved.ours.push(mark);
        disk::replace(dir, FILE, &serde_json::to_string(&all)?)
    }

    /// The old copy to offer for the curve the device holds now: one of the same number and name, while the device holds what
    /// this app left there, and that is not the old copy already.
    pub(crate) fn before(&self, device: DeviceId, now: &Curve<'_>) -> Option<Vec<u8>> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let all = read(dir.as_deref()?).ok()?;
        let saved = all
            .into_iter()
            .find(|s| s.device == device && s.slot == now.slot)?;
        (saved.holds(now) && saved.mark != now.mark).then_some(saved.before)
    }
}

impl Saved {
    /// Whether `now` is this curve as this app left it, or as it was before.
    fn holds(&self, now: &Curve<'_>) -> bool {
        self.name == now.name && (self.mark == now.mark || self.ours.contains(&now.mark))
    }
}

/// The old actions on disk; none where there is no file yet.
fn taps(dir: &Path) -> std::io::Result<Vec<Tap>> {
    match disk::read(&dir.join(TAPS), LIMIT) {
        Ok(Some(bytes)) => Ok(serde_json::from_slice(&bytes)?),
        Ok(None) => Err(ErrorKind::Unsupported.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn timers(dir: &Path) -> std::io::Result<Vec<Timer>> {
    match disk::read(&dir.join(TIMERS), LIMIT) {
        Ok(Some(bytes)) => Ok(serde_json::from_slice(&bytes)?),
        Ok(None) => Err(ErrorKind::Unsupported.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// The strengths on disk; none where there is no file yet.
fn strengths(dir: &Path) -> std::io::Result<Vec<Strength>> {
    match disk::read(&dir.join(STRENGTHS), LIMIT) {
        Ok(Some(bytes)) => {
            serde_json::from_slice(&bytes).map_err(|_| ErrorKind::InvalidData.into())
        }
        Ok(None) => Err(ErrorKind::Unsupported.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Whether a file of old values was read and could not be understood, where the message should name it.
pub(crate) fn unreadable(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::InvalidData | ErrorKind::UnexpectedEof
    )
}

/// The right to change the file, until it is dropped.
fn lock(dir: &Path) -> std::io::Result<std::fs::File> {
    let began = Instant::now();
    loop {
        match whole::lock(dir, LOCK) {
            Ok(Some(file)) => return Ok(file),
            Ok(None) if began.elapsed() < LOCK_WAIT => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(None) => return Err(ErrorKind::WouldBlock.into()),
            Err(_) => return Err(ErrorKind::PermissionDenied.into()),
        }
    }
}

fn read(dir: &Path) -> std::io::Result<Vec<Saved>> {
    match disk::read(&dir.join(FILE), LIMIT) {
        Ok(Some(bytes)) if bytes.len() <= LIMIT => Ok(serde_json::from_slice(&bytes)?),
        Ok(_) => Err(ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> DeviceId {
        DeviceId::from_bytes([1; 16])
    }

    fn curve(name: &str, value: u8) -> Curve<'_> {
        Curve {
            slot: 4,
            name,
            mark: vec![value],
        }
    }

    fn store() -> (tempfile::TempDir, Curves) {
        let dir = tempfile::tempdir().unwrap();
        let curves = Curves::default();
        curves.keep_in(dir.path());
        (dir, curves)
    }

    /// Sends `wanted` over `now`, whose bytes are its mark.
    fn send(curves: &Curves, now: &Curve<'_>, wanted: u8) {
        curves.keep(device(), now, &now.mark, &[wanted]).unwrap();
    }

    #[test]
    fn the_old_copy_stands_while_the_device_holds_what_this_app_sent() {
        let (_dir, curves) = store();
        send(&curves, &curve("Gym", 1), 2);
        // Taken, then another send; then one that was refused, so the device still holds the third value.
        send(&curves, &curve("Gym", 2), 3);
        send(&curves, &curve("Gym", 3), 4);
        send(&curves, &curve("Gym", 3), 5);
        for held in [3, 5] {
            assert_eq!(curves.before(device(), &curve("Gym", held)), Some(vec![1]));
        }
        assert_eq!(
            curves.before(device(), &curve("Gym", 1)),
            None,
            "it is back"
        );
    }

    // Edited, or made anew under the same number, in the maker's app: what is there now is the old copy, and the earlier one
    // is never offered over it.
    #[test]
    fn a_curve_changed_elsewhere_is_kept_before_it_is_written_over() {
        let (_dir, curves) = store();
        send(&curves, &curve("Gym", 1), 2);
        for foreign in [curve("Gym", 7), curve("Run", 2)] {
            assert_eq!(curves.before(device(), &foreign), None);
            send(&curves, &foreign, 9);
            let after = Curve {
                mark: vec![9],
                ..foreign
            };
            assert_eq!(curves.before(device(), &after), Some(foreign.mark));
        }
    }

    // The app and `dcx` keep their curves in one file: while one of them changes it, the other waits, and gives up rather
    // than write over an entry it has not seen.
    #[test]
    fn the_file_is_changed_by_one_program_at_a_time() {
        let (dir, curves) = store();
        let other = lock(dir.path()).unwrap();
        assert!(curves.keep(device(), &curve("Gym", 1), &[1], &[2]).is_err());
        assert!(!dir.path().join(FILE).exists());
        drop(other);
        send(&curves, &curve("Gym", 1), 2);
    }

    // What the device says after a send is this app's, also where it is not byte for byte what was sent.
    #[test]
    fn what_the_device_says_after_a_send_is_this_app_s() {
        let (_dir, curves) = store();
        send(&curves, &curve("Gym", 1), 2);
        curves.left(device(), 4, vec![3]).unwrap();
        assert_eq!(curves.before(device(), &curve("Gym", 3)), Some(vec![1]));
    }

    #[test]
    fn nothing_is_kept_without_a_folder_or_over_a_file_this_app_cannot_read() {
        let now = curve("Gym", 1);
        assert!(Curves::default().keep(device(), &now, &[1], &[2]).is_err());
        let (dir, curves) = store();
        std::fs::write(dir.path().join(FILE), "not it").unwrap();
        assert!(curves.keep(device(), &now, &[1], &[2]).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.path().join(FILE)).unwrap(),
            "not it"
        );
    }

    // A file that cannot be read holds nothing that is worth keeping it for: the next strength heard replaces it.
    #[test]
    fn a_strength_file_that_cannot_be_read_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let curves = Curves::default();
        curves.keep_in(dir.path());
        std::fs::write(dir.path().join(STRENGTHS), "not a file of ours").unwrap();
        assert_eq!(curves.strength(device()), None);
        curves.keep_strength(device(), 2).unwrap();
        assert_eq!(curves.strength(device()), Some(2));
    }
}
#[cfg(test)]
mod read_errors {
    use super::*;

    // Review of 4171751, 7: only a file that was read and cannot be parsed is replaced.
    #[test]
    fn a_strength_file_that_could_not_be_read_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let curves = Curves::default();
        curves.keep_in(dir.path());
        std::fs::create_dir(dir.path().join(STRENGTHS)).unwrap();
        let device = DeviceId::from_bytes([1; 16]);
        assert!(curves.keep_strength(device, 2).is_err());
        assert!(dir.path().join(STRENGTHS).is_dir());
    }
}

// Review of 16a2ef66, 2: an old value goes back onto the same device and menu alone, and a file that cannot be read is not
// written over.
#[cfg(test)]
mod old_values {
    use super::*;

    fn store() -> (tempfile::TempDir, Curves) {
        let dir = tempfile::tempdir().unwrap();
        let curves = Curves::default();
        curves.keep_in(dir.path());
        (dir, curves)
    }

    const ONE: fn() -> DeviceId = || DeviceId::from_bytes([1; 16]);
    const OTHER: fn() -> DeviceId = || DeviceId::from_bytes([2; 16]);

    #[test]
    fn an_old_tap_is_for_its_device_and_group_alone() {
        let (_dir, kept) = store();
        let gesture = Gesture::LeftDouble;
        kept.keep_tap(ONE(), 1, gesture, TouchAction::PlayPause)
            .unwrap();
        assert_eq!(
            kept.tap_before(ONE(), 1, gesture),
            Some(TouchAction::PlayPause)
        );
        assert_eq!(kept.tap_before(OTHER(), 1, gesture), None);
        assert_eq!(kept.tap_before(ONE(), 2, gesture), None);
        kept.drop_tap(OTHER(), 1, gesture).unwrap();
        kept.drop_tap(ONE(), 2, gesture).unwrap();
        assert!(kept.tap_before(ONE(), 1, gesture).is_some());
    }

    #[test]
    fn an_old_timer_is_for_its_device_and_menu_alone() {
        let (_dir, kept) = store();
        kept.keep_timer(ONE(), 1, 30).unwrap();
        assert_eq!(kept.timer_before(ONE(), 1), Some(30));
        assert_eq!(kept.timer_before(OTHER(), 1), None);
        assert_eq!(kept.timer_before(ONE(), 2), None);
    }

    #[test]
    fn a_damaged_file_of_old_values_is_left_as_it_is() {
        for damaged in ["not json", "[{", ""] {
            let (dir, kept) = store();
            for file in [TAPS, TIMERS] {
                std::fs::write(dir.path().join(file), damaged).unwrap();
            }
            let tap = kept.keep_tap(ONE(), 1, Gesture::LeftDouble, TouchAction::PlayPause);
            assert!(tap.is_err_and(|e| unreadable(&e)), "{damaged:?}");
            let timer = kept.keep_timer(ONE(), 1, 30);
            assert!(timer.is_err_and(|e| unreadable(&e)), "{damaged:?}");
            for file in [TAPS, TIMERS] {
                let now = std::fs::read_to_string(dir.path().join(file)).unwrap();
                assert_eq!(now, damaged);
            }
        }
    }
}
