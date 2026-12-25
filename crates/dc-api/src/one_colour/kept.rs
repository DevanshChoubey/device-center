//! What the lights of each device were before the first colour, kept in one file until it is put back.
//!
//! The file is written before anything is sent. It has the hashed ids of this computer's devices and the names of
//! their models, as the file of the scenes has, and nothing else that is personal. One that cannot be read is left as it is, and nothing is
//! sent then: it may be the only place that knows what a device had.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use dc_core::{DeviceId, Timestamp};
use serde::{Deserialize, Serialize};

use super::plan::Change;
use crate::input_devices::{InputField, InputSetting};

/// Its name in the app's data folder.
pub const FILE: &str = "lights-before.json";
const FORMAT: &str = "device-center-lights-before";
const VERSION: u32 = 1;
/// More than all devices of a computer need.
const MAX_BYTES: u64 = 256 * 1024;
/// How many of the values that were set here are remembered for one setting.
const MOST_OURS: usize = 32;
/// How many percent a device may say beside what it was told.
const ROUNDED: u8 = 2;

/// Why the file could not be read or written. Without the path, which has the user's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeptError {
    /// The system reported an error.
    #[error(
        "What the lights showed before could not be read or written on this computer ({0}), so nothing was sent."
    )]
    Io(ErrorKind),
    /// What is in it cannot be used.
    #[error(
        "The file lights-before.json in Device Center's data folder is damaged or from a newer version, so nothing was sent."
    )]
    NotOurs,
}

impl From<std::io::Error> for KeptError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.kind())
    }
}

/// One setting of a light.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct One {
    before: InputSetting,
    /// What was set here since.
    ours: Vec<InputSetting>,
    /// Another value it was seen to have since: something else set that, and the person is told so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    elsewhere: Option<InputSetting>,
}

impl One {
    fn add(&mut self, ours: InputSetting) {
        if self.ours.len() >= MOST_OURS {
            self.ours.remove(0);
        }
        self.ours.push(ours);
    }

    /// Whether `now` is what it had before or what was set here. A brightness counts with what a device rounds.
    fn knows(&self, now: &InputSetting) -> bool {
        let same = |a: &InputSetting| match (a, now) {
            (InputSetting::Brightness(_, a), InputSetting::Brightness(_, b)) => {
                a.abs_diff(*b) <= ROUNDED && (*a == 0) == (*b == 0)
            }
            _ => a == now,
        };
        same(&self.before) || self.ours.iter().any(same)
    }
}

/// The lights of one device in one of its stored profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Device {
    id: DeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<u8>,
    model: String,
    read_at: Timestamp,
    lights: Vec<One>,
}

/// What every device had before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept(Vec<Device>);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    format: String,
    version: u32,
    devices: Vec<Device>,
}

const fn is_light(setting: &InputSetting) -> bool {
    matches!(
        setting,
        InputSetting::Light(..) | InputSetting::Brightness(..) | InputSetting::KeyLight(_)
    )
}

impl Kept {
    /// What `dir` has; nothing when there is no file yet.
    ///
    /// # Errors
    /// [`KeptError`]; the file is left as it is.
    pub fn load(dir: &Path) -> Result<Self, KeptError> {
        crate::ui_guard::may_block("one_colour::load");
        let file = match File::open(dir.join(FILE)) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        let raw: Raw = serde_json::from_slice(&bytes).map_err(|_| KeptError::NotOurs)?;
        let lights = raw.devices.iter().flat_map(|d| &d.lights);
        let mut settings = lights.flat_map(|l| {
            std::iter::once(&l.before)
                .chain(&l.ours)
                .chain(&l.elsewhere)
        });
        if raw.format != FORMAT || raw.version != VERSION || !settings.all(is_light) {
            return Err(KeptError::NotOurs);
        }
        Ok(Self(raw.devices))
    }

    /// Writes it to `dir`: whole to a new file, then over the old one. Without anything in it, the file goes.
    ///
    /// # Errors
    /// [`KeptError::Io`].
    pub fn save(&self, dir: &Path) -> Result<(), KeptError> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        crate::ui_guard::may_block("one_colour::save");
        let path = dir.join(FILE);
        if self.0.is_empty() {
            return match fs::remove_file(path) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
                Ok(()) | Err(_) => Ok(()),
            };
        }
        fs::create_dir_all(dir)?;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!("{FILE}.{}.{number}.tmp", std::process::id()));
        let written = self
            .write_new(&temp)
            .and_then(|()| fs::rename(&temp, &path));
        written.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        Ok(())
    }

    fn write_new(&self, path: &Path) -> std::io::Result<()> {
        let raw = Raw {
            format: FORMAT.to_owned(),
            version: VERSION,
            devices: self.0.clone(),
        };
        let text = serde_json::to_string_pretty(&raw).map_err(std::io::Error::other)?;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    }

    /// Whether there is nothing to put back.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The devices there is something of, each once, with the name of its model.
    #[must_use]
    pub fn devices(&self) -> Vec<(DeviceId, &str)> {
        let mut all: Vec<(DeviceId, &str)> = Vec::new();
        for device in &self.0 {
            if !all.iter().any(|(id, _)| *id == device.id) {
                all.push((device.id, &device.model));
            }
        }
        all
    }

    /// When what is kept was read: the first and the last of it.
    #[must_use]
    pub fn read_at(&self) -> Option<(Timestamp, Timestamp)> {
        let all = || self.0.iter().map(|d| d.read_at);
        all().min().zip(all().max())
    }

    fn of(&self, id: DeviceId, profile: Option<u8>) -> Option<&Device> {
        self.0.iter().find(|d| d.id == id && d.profile == profile)
    }

    /// What `field` of the device was before, in this profile.
    pub(super) fn before(
        &self,
        id: DeviceId,
        profile: Option<u8>,
        field: InputField,
    ) -> Option<InputSetting> {
        let all = self.all_before(id, profile);
        all.into_iter().find(|s| s.field() == field)
    }

    /// Everything that is kept of the device in this profile.
    pub(super) fn all_before(&self, id: DeviceId, profile: Option<u8>) -> Vec<InputSetting> {
        let lights = self.of(id, profile).map_or(&[][..], |d| &d.lights);
        lights.iter().map(|l| l.before.clone()).collect()
    }

    /// Notes what a device has now, before `changes` are sent. What was kept earlier stays: a second colour does not
    /// become what there is to go back to.
    pub(super) fn note(
        &mut self,
        (id, profile, model): (DeviceId, Option<u8>, &str),
        read_at: Timestamp,
        changes: &[(Change, Option<InputSetting>)],
    ) {
        let ours = |d: &Device| d.id == id && d.profile == profile;
        let mut device = match self.0.iter().position(ours) {
            Some(at) => self.0.remove(at),
            None => Device {
                id,
                profile,
                model: model.to_owned(),
                read_at,
                lights: Vec::new(),
            },
        };
        for (change, now) in changes {
            let field = change.becomes.field();
            if let Some(light) = device.lights.iter_mut().find(|l| l.before.field() == field) {
                if let Some(now) = now.as_ref().filter(|n| !light.knows(n)) {
                    light.elsewhere = Some(now.clone());
                }
                if !light.ours.contains(&change.becomes) {
                    light.add(change.becomes.clone());
                }
            } else if let Some(before) = &change.before {
                device.lights.push(One {
                    before: before.clone(),
                    ours: vec![change.becomes.clone()],
                    elsewhere: None,
                });
            }
        }
        if !device.lights.is_empty() {
            self.0.push(device);
        }
    }

    /// What something else set on the device since its lights were kept, given what it says `now` of a setting.
    pub(super) fn elsewhere(
        &self,
        id: DeviceId,
        profile: Option<u8>,
        now: &dyn Fn(InputField) -> Option<InputSetting>,
    ) -> Vec<InputSetting> {
        let lights = self.of(id, profile).map_or(&[][..], |d| &d.lights);
        let of = |l: &One| {
            let foreign = now(l.before.field()).filter(|n| !l.knows(n));
            foreign.or_else(|| l.elsewhere.clone())
        };
        lights.iter().filter_map(of).collect()
    }

    /// The device confirmed a change and says `now`. Whether that is news.
    pub(super) fn became(&mut self, id: DeviceId, profile: Option<u8>, now: &InputSetting) -> bool {
        let device = self
            .0
            .iter_mut()
            .find(|d| d.id == id && d.profile == profile);
        let light = device.and_then(|d| {
            d.lights
                .iter_mut()
                .find(|l| l.before.field() == now.field())
        });
        light.is_some_and(|l| {
            let new = !l.ours.contains(now);
            if new {
                l.add(now.clone());
            }
            new
        })
    }

    /// The device has `field` again.
    pub(super) fn is_back(&mut self, id: DeviceId, profile: Option<u8>, field: InputField) {
        for device in &mut self.0 {
            if device.id == id && device.profile == profile {
                device.lights.retain(|l| l.before.field() != field);
            }
        }
        self.0.retain(|d| !d.lights.is_empty());
    }
}
