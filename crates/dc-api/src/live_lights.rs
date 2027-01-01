//! Lights that change by themselves: a colour of the person's own sequence, of the screen or of the sound, sent to the
//! mice and keyboards that are **known not to store** such a change (`InputSettings::unstored`). A device that stores
//! its lights is left alone: its memory would wear out.
//!
//! Only the colour of a light is changed. Each change is confirmed by the device as any other; one that is not ends it
//! for that light, and nothing is tried again by itself.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use dc_core::input::{Colour, InputField, InputSetting, Light, LightEffect, LightZone, Unstored};
use dc_core::{DeviceId, Reading, WriteState};
use serde::{Deserialize, Serialize};

use crate::input_devices::{InputSnapshot, InputState};
use crate::{disk, ui_guard};

/// The shortest time between two changes of one device.
pub const APART_MS: u64 = 500;
/// A colour that differs less than this, over red, green and blue together, is not sent.
const LEAST: u16 = 12;
/// The most colours of a sequence.
pub const MAX_COLOURS: usize = 8;

/// How long one colour of a sequence lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// Four seconds.
    Slow,
    /// Two seconds.
    #[default]
    Medium,
    /// One second.
    Fast,
}

impl Pace {
    /// All of them, as the page lists them.
    pub const ALL: [Self; 3] = [Self::Slow, Self::Medium, Self::Fast];

    fn lasts_ms(self) -> u64 {
        match self {
            Self::Slow => 4000,
            Self::Medium => 2000,
            Self::Fast => 1000,
        }
    }
}

/// A sequence of colours of the person's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sequence {
    /// In their order; one at least, [`MAX_COLOURS`] at most.
    pub colours: Vec<Colour>,
    /// How long each lasts.
    pub pace: Pace,
    /// Whether one turns into the next, or changes at once.
    pub fade: bool,
}

/// A value between `from` and `to`, `part` of `whole` of the way.
fn between(from: u8, to: u8, part: u64, whole: u64) -> u8 {
    let (from, to, whole) = (u64::from(from), u64::from(to), whole.max(1));
    let part = part.min(whole);
    let mixed = from
        .saturating_mul(whole.saturating_sub(part))
        .saturating_add(to.saturating_mul(part));
    u8::try_from(mixed.checked_div(whole).unwrap_or(0)).unwrap_or(u8::MAX)
}

impl Sequence {
    /// The colour after `ms` milliseconds; `None` for an empty sequence.
    #[must_use]
    pub fn at(&self, ms: u64) -> Option<Colour> {
        let count = u64::try_from(self.colours.len()).ok().filter(|n| *n > 0)?;
        let lasts = self.pace.lasts_ms();
        let step = ms.checked_div(lasts)?;
        let index = usize::try_from(step.checked_rem(count)?).ok()?;
        let now = *self.colours.get(index)?;
        if !self.fade {
            return Some(now);
        }
        let next = index.checked_add(1).and_then(|i| self.colours.get(i));
        let next = *next.or_else(|| self.colours.first())?;
        let into = ms.checked_rem(lasts)?;
        Some(Colour {
            r: between(now.r, next.r, into, lasts),
            g: between(now.g, next.g, into, lasts),
            b: between(now.b, next.b, into, lasts),
        })
    }
}

/// `colour` as loud as `level` (0 to 100): silence leaves a faint glow, so that the light does not look broken.
#[must_use]
pub fn loudness(colour: Colour, level: u8) -> Colour {
    const FAINT: u64 = 8;
    let level = u64::from(level.min(100)).max(FAINT);
    let scaled = |v: u8| between(0, v, level, 100);
    Colour {
        r: scaled(colour.r),
        g: scaled(colour.g),
        b: scaled(colour.b),
    }
}

fn apart(a: Colour, b: Colour) -> u16 {
    let d = |x: u8, y: u8| u16::from(x.abs_diff(y));
    d(a.r, b.r)
        .saturating_add(d(a.g, b.g))
        .saturating_add(d(a.b, b.b))
}

fn colour_light(colour: Colour) -> Light {
    Light {
        effect: LightEffect::Static,
        colour: Some(colour),
        second: None,
        speed: None,
    }
}

/// What `zone` of this device shows and whether it can follow: it is on, its light takes a colour, and a change is not
/// stored.
fn lights_of(s: &InputSnapshot) -> Vec<(LightZone, &Reading<WriteState<InputSetting>>)> {
    let Some(settings) = &s.settings else {
        return Vec::new();
    };
    if s.state != InputState::On {
        return Vec::new();
    }
    let volatile = |field| {
        settings
            .unstored
            .iter()
            .any(|(f, how)| *f == field && *how == Unstored::Any)
    };
    let any = Colour { r: 1, g: 1, b: 1 };
    settings
        .offers
        .iter()
        .filter_map(|offer| {
            let InputField::Light(zone) = offer.field else {
                return None;
            };
            let takes = offer.takes(&InputSetting::Light(zone, colour_light(any)));
            let value = settings.values.get(&offer.field)?;
            (takes && volatile(offer.field)).then_some((zone, value))
        })
        .collect()
}

/// Whether a light of this device can follow.
#[must_use]
pub fn can_follow(s: &InputSnapshot) -> bool {
    !lights_of(s).is_empty()
}

/// The old light of a device that follows, as it is kept on the disk until the device shows it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The device.
    pub device: DeviceId,
    /// Which of its lights.
    pub zone: LightZone,
    /// What it showed before it followed.
    pub before: Light,
    /// The colours sent to it last, the newest first, each on the disk before it went out. The old light goes back only
    /// while the device shows one of them: anything else was chosen since.
    #[serde(default)]
    pub last: [Option<Colour>; OURS],
}

/// The file of the old lights, in the data folder.
pub const FILE: &str = "lights-followed.json";
/// The file of the colours sent last, in a folder that need not outlast the computer.
pub const LAST: &str = "device-center-lights-last.json";
const MAX_BYTES: usize = 64 * 1024;

fn read_list(path: &Path) -> Vec<Kept> {
    disk::read(path, MAX_BYTES)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn take_away(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        Ok(()) | Err(_) => Ok(()),
    }
}

/// What of the lights that follow could not be written.
#[derive(Debug, thiserror::Error)]
pub enum NotKept {
    /// The old lights.
    #[error("the old lights could not be written: {0}")]
    Old(std::io::Error),
    /// The colours sent last; the old lights are on the disk.
    #[error("the colours sent last could not be written: {0}")]
    Last(std::io::Error),
}

/// What is kept of the lights that follow, on the disk. The old light of each is synced to the disk, and is written only
/// when it changes. The colour sent last changes up to twice a second for hours: it goes to a file of its own that is
/// not synced. Losing it in a power cut does no harm, since a light that forgets with the power forgets then, too.
///
/// Never used on the window's thread.
#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    last_dir: PathBuf,
    /// The old lights as they are on the disk.
    old: Option<Vec<Kept>>,
}

impl Store {
    /// The old lights are kept in `dir`, the colours sent last in `last_dir`.
    #[must_use]
    pub fn new(dir: PathBuf, last_dir: PathBuf) -> Self {
        Self {
            dir,
            last_dir,
            old: None,
        }
    }

    /// What an earlier run left followed; nothing when there is no file or it cannot be read.
    pub fn load(&mut self) -> Vec<Kept> {
        ui_guard::may_block("reading the lights that followed");
        let mut kept = read_list(&self.dir.join(FILE));
        self.old = Some(kept.clone());
        let last = read_list(&self.last_dir.join(LAST));
        for k in &mut kept {
            let same = |l: &&Kept| (l.device, l.zone, l.before) == (k.device, k.zone, k.before);
            k.last = last.iter().find(same).map_or([None; OURS], |l| l.last);
        }
        kept
    }

    /// Writes them, or takes the files away when there are none. Whether the file that is synced was written.
    ///
    /// # Errors
    /// [`NotKept`], which says what of it is not on the disk.
    pub fn save(&mut self, kept: &[Kept]) -> Result<bool, NotKept> {
        ui_guard::may_block("keeping the lights that follow");
        let last_file = self.last_dir.join(LAST);
        if kept.is_empty() {
            take_away(&self.dir.join(FILE)).map_err(NotKept::Old)?;
            let _ = take_away(&last_file);
            self.old = Some(Vec::new());
            return Ok(false);
        }
        let bare = |k: &Kept| Kept {
            last: [None; OURS],
            ..*k
        };
        let old: Vec<Kept> = kept.iter().map(bare).collect();
        let changed = self.old.as_ref() != Some(&old);
        if changed {
            serde_json::to_string(&old)
                .map_err(std::io::Error::other)
                .and_then(|text| disk::replace(&self.dir, FILE, &text))
                .map_err(NotKept::Old)?;
            self.old = Some(old);
        }
        serde_json::to_string(kept)
            .map_err(std::io::Error::other)
            .and_then(|text| disk::replace_unsynced(&self.last_dir, LAST, &text))
            .map_err(NotKept::Last)?;
        Ok(changed)
    }
}

/// How often a colour or an old light that did not show is asked again before it is given up.
const TRIES: u8 = 3;
/// How many of the colours sent last a device may still show.
pub const OURS: usize = 3;
/// How far a colour that a device reports may be from the one sent, over red, green and blue together at full
/// brightness. A device rounds, and some keep the brightness of a colour apart from it.
const NEAR: u16 = 40;
/// How long a device has to show the old light before it is asked again.
const BACK_WAIT_MS: u64 = 3000;

#[derive(Debug, Clone)]
struct Followed {
    /// What it showed before, to go back to.
    before: Light,
    /// Whether that is on the disk: nothing is sent before.
    saved: bool,
    /// Whether a colour was sent to it.
    changed: bool,
    /// The colours sent last, the newest first.
    ours: [Option<Colour>; OURS],
    /// Those of them that are on the disk.
    written: [Option<Colour>; OURS],
    /// The colour to send once it is on the disk.
    next: Option<Colour>,
    /// The colour that was asked last and did not show yet.
    asked: Option<Colour>,
    at_ms: u64,
    /// When the old light was last asked for.
    back_at: Option<u64>,
    misses: u8,
    /// It did not take a colour: nothing more is sent to it.
    failed: bool,
}

/// `colour` at full brightness; black stays black.
fn full(colour: Colour) -> Colour {
    let most = colour.r.max(colour.g).max(colour.b);
    let part = |v| between(0, u8::MAX, u64::from(v), u64::from(most));
    if most == 0 {
        colour
    } else {
        Colour {
            r: part(colour.r),
            g: part(colour.g),
            b: part(colour.b),
        }
    }
}

/// Whether a device that reports `shown` can have been sent `sent`.
fn same_colour(sent: Colour, shown: Colour) -> bool {
    apart(full(sent), full(shown)) <= NEAR
}

impl Followed {
    fn new(before: Light) -> Self {
        Self {
            before,
            saved: false,
            changed: false,
            ours: [None; OURS],
            written: [None; OURS],
            next: None,
            asked: None,
            at_ms: 0,
            back_at: None,
            misses: 0,
            failed: false,
        }
    }
}

/// What follows and what was sent to it.
#[derive(Debug, Default)]
pub struct Follower {
    lights: BTreeMap<(DeviceId, LightZone), Followed>,
    /// Devices whose light something else set: left as they are until the person chooses again.
    left: BTreeSet<DeviceId>,
}

fn waits(s: &InputSnapshot) -> bool {
    let all = s.settings.iter().flat_map(|x| x.values.values());
    let mut all = all.map(Reading::value);
    all.any(|r| matches!(r, Some(WriteState::Pending { .. })))
}

fn same_light(a: &Light, b: &Light) -> bool {
    a.effect == b.effect && a.colour == b.colour
}

impl Followed {
    /// Whether `now` is what this app left on the light: one of the colours it sent, or what was there before. Anything
    /// else was set by somebody else, by hand or with another program.
    fn explains(&self, now: &Light) -> bool {
        let sent = now.effect == LightEffect::Static && now.colour.is_some();
        let ours = |now| self.ours.iter().flatten().any(|c| same_colour(*c, now));
        same_light(now, &self.before) || sent && now.colour.is_some_and(ours)
    }
}

impl Follower {
    /// The changes to ask for now, so that every light that can follow shows `colour`. At most one for each device, and
    /// none while one waits. A light whose old value is not on the disk yet gets nothing ([`Self::saved`]). What the
    /// caller could send, it says with [`Self::sent`].
    pub fn step(
        &mut self,
        devices: &[InputSnapshot],
        colour: Colour,
        now_ms: u64,
    ) -> Vec<(DeviceId, InputSetting)> {
        let mut out = Vec::new();
        for s in devices {
            let id = s.peripheral.id;
            if self.left.contains(&id) {
                continue;
            }
            let recently = self.lights.iter().any(|((d, _), f)| {
                *d == id && f.asked.is_some() && now_ms.saturating_sub(f.at_ms) < APART_MS
            });
            if waits(s) || recently {
                continue;
            }
            // The one that waited longest.
            let mut due: Option<(LightZone, u64, Colour)> = None;
            for (zone, value) in lights_of(s) {
                let light = match value.value() {
                    Some(WriteState::Confirmed(InputSetting::Light(_, light))) => light,
                    Some(WriteState::NotConfirmed { .. }) => {
                        if let Some(f) = self.lights.get_mut(&(id, zone))
                            && f.changed
                        {
                            f.failed = true;
                        }
                        continue;
                    }
                    Some(WriteState::Confirmed(_) | WriteState::Pending { .. }) | None => continue,
                };
                let followed = self
                    .lights
                    .entry((id, zone))
                    .or_insert_with(|| Followed::new(*light));
                followed.back_at = None;
                if followed.changed && !followed.explains(light) {
                    self.left.insert(id);
                    break;
                }
                if let Some(asked) = followed.asked.take()
                    && !light.colour.is_some_and(|c| same_colour(asked, c))
                {
                    // It was sent and does not show: refused, or lost.
                    followed.misses = followed.misses.saturating_add(1);
                    followed.failed |= followed.misses >= TRIES;
                } else {
                    followed.misses = 0;
                }
                let same = light.effect == LightEffect::Static
                    && light.colour.is_some_and(|c| apart(c, colour) < LEAST);
                if followed.failed || !followed.saved {
                    continue;
                }
                // A colour is written down first and goes out once it is there.
                let next = followed.next.or_else(|| (!same).then_some(colour));
                let Some(next) = next else { continue };
                if followed.next.is_none() {
                    followed.next = Some(next);
                    if followed.ours.first() != Some(&Some(next)) {
                        followed.ours.rotate_right(1);
                        if let Some(newest) = followed.ours.first_mut() {
                            *newest = Some(next);
                        }
                    }
                }
                if !followed.written.contains(&Some(next)) {
                    continue;
                }
                if due.is_none_or(|(_, at, _)| followed.at_ms < at) {
                    due = Some((zone, followed.at_ms, next));
                }
            }
            if let Some((zone, _, colour)) = due.filter(|_| !self.left.contains(&id)) {
                out.push((id, InputSetting::Light(zone, colour_light(colour))));
            }
        }
        out
    }

    /// A change of [`Self::step`] went to the device.
    pub fn sent(&mut self, id: DeviceId, setting: &InputSetting, now_ms: u64) {
        if let InputSetting::Light(zone, light) = setting
            && let Some(f) = self.lights.get_mut(&(id, *zone))
        {
            f.asked = light.colour;
            f.at_ms = now_ms;
            f.changed = true;
            f.next = None;
        }
    }

    /// What is to be on the disk: the old light of everything that may have to go back.
    #[must_use]
    pub fn to_keep(&self) -> Vec<Kept> {
        self.lights
            .iter()
            .filter(|((id, _), _)| !self.left.contains(id))
            .map(|((device, zone), f)| Kept {
                device: *device,
                zone: *zone,
                before: f.before,
                last: f.ours,
            })
            .collect()
    }

    /// These are on the disk now.
    pub fn saved(&mut self, kept: &[Kept]) {
        for k in kept {
            // Only the old light has to be there before a colour goes out.
            if let Some(f) = self.lights.get_mut(&(k.device, k.zone))
                && f.before == k.before
            {
                f.saved = true;
                f.written = k.last;
            }
        }
    }

    /// What an earlier run left followed: it goes back.
    pub fn recover(&mut self, kept: Vec<Kept>) {
        for k in kept {
            self.lights.entry((k.device, k.zone)).or_insert_with(|| {
                let mut f = Followed::new(k.before);
                f.saved = true;
                f.changed = true;
                f.ours = k.last;
                f.written = k.last;
                f
            });
        }
    }

    /// The person chose what to follow: what was left or failed is followed again, from what it shows now.
    pub fn choose(&mut self) {
        let left = std::mem::take(&mut self.left);
        self.lights.retain(|(id, _), _| !left.contains(id));
        for f in self.lights.values_mut() {
            f.failed = false;
            f.misses = 0;
            f.asked = None;
            f.next = None;
            f.back_at = None;
        }
    }

    /// Something else set the lights of this device, such as the person by hand or a scene: it is left as it is.
    pub fn leave(&mut self, id: DeviceId) {
        self.left.insert(id);
    }

    /// The same for every device that follows.
    pub fn leave_all(&mut self) {
        self.left.extend(self.lights.keys().map(|k| k.0));
    }

    /// The devices that are left alone since something else set their light.
    #[must_use]
    pub fn left(&self) -> &BTreeSet<DeviceId> {
        &self.left
    }

    /// The devices with a light that did not take a colour.
    #[must_use]
    pub fn failed(&self) -> Vec<DeviceId> {
        let mut ids: Vec<DeviceId> = self
            .lights
            .iter()
            .filter(|(_, f)| f.failed)
            .map(|((id, _), _)| *id)
            .collect();
        ids.dedup();
        ids
    }

    /// Ends it: what puts back what each light showed before. An entry is kept until the device shows the old light; one
    /// change at a time for each device, so this is called until [`Self::restoring`] is false. A device that is away keeps
    /// its entry. What the caller could send, it says with [`Self::sent_back`].
    pub fn restore(
        &mut self,
        devices: &[InputSnapshot],
        now_ms: u64,
    ) -> Vec<(DeviceId, InputSetting)> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        let left = &self.left;
        self.lights.retain(|(id, zone), f| {
            // What was never changed, or was set by something else since, stays as it is.
            if !f.changed || left.contains(id) {
                return left.contains(id);
            }
            let device = devices.iter().find(|s| s.peripheral.id == *id);
            let Some(device) = device.filter(|s| s.state == InputState::On) else {
                return true;
            };
            let value = lights_of(device)
                .into_iter()
                .find(|(z, _)| z == zone)
                .and_then(|(_, r)| r.value());
            match value {
                Some(WriteState::Confirmed(InputSetting::Light(_, now)))
                    if same_light(now, &f.before) =>
                {
                    return false;
                }
                // Something else was chosen since: that stays.
                Some(WriteState::Confirmed(InputSetting::Light(_, now))) if !f.explains(now) => {
                    return false;
                }
                Some(WriteState::Pending { .. }) | None => return true,
                Some(WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) => {}
            }
            let due = f
                .back_at
                .is_none_or(|at| now_ms.saturating_sub(at) >= BACK_WAIT_MS);
            // After a few tries it is not asked again; the old light stays on the disk for the next start.
            if f.back_at.is_some() && f.misses >= TRIES {
                return true;
            }
            if due && !waits(device) && seen.insert(*id) {
                out.push((*id, InputSetting::Light(*zone, f.before)));
            }
            true
        });
        out
    }

    /// A change of [`Self::restore`] went to the device.
    pub fn sent_back(&mut self, id: DeviceId, now_ms: u64) {
        let due = self.lights.iter_mut().find(|((d, _), f)| {
            *d == id
                && f.changed
                && f.back_at
                    .is_none_or(|at| now_ms.saturating_sub(at) >= BACK_WAIT_MS)
        });
        if let Some((_, f)) = due {
            if f.back_at.is_none() {
                f.misses = 0;
            }
            f.back_at = Some(now_ms);
            f.misses = f.misses.saturating_add(1);
        }
    }

    /// Whether a device that is on still has to show its old light.
    #[must_use]
    pub fn restoring(&self, devices: &[InputSnapshot]) -> bool {
        self.lights.iter().any(|((id, _), f)| {
            let on = |s: &InputSnapshot| s.peripheral.id == *id && s.state == InputState::On;
            let gave_up = f.back_at.is_some() && f.misses >= TRIES;
            f.changed && !gave_up && !self.left.contains(id) && devices.iter().any(on)
        })
    }

    /// The devices whose old light is kept.
    pub fn devices(&self) -> impl Iterator<Item = DeviceId> {
        self.lights.keys().map(|k| k.0)
    }

    /// Whether anything is still to be put back or followed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lights.keys().all(|(id, _)| self.left.contains(id))
    }
}

#[cfg(test)]
mod tests;
