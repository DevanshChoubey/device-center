//! The mice and keyboards on USB, as the app holds them.
//!
//! `dc_api::input_devices` finds, reads and changes them on a thread of its own; this type keeps the last
//! list it gave, one change in flight per device, and how the last one ended. The settings of the device
//! whose page is open are read when it opens, when the device is back, and once a minute. Nothing here
//! waits: `InputHub::tick` looks at what is there. A change shows as made only when the device's reading
//! says so (rule A5).

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use dc_api::input_devices::{self, InputDevices, InputSetting, InputSnapshot, InputState};
use dc_api::{ApiError, Repaint, WriteOutcome};
use dc_core::{Clock, DeviceId, Reading, WriteState};

use crate::view::input::Ask;

/// How often the settings are read again while their page is open: the device's own buttons change them too.
const READ_AGAIN: Duration = Duration::from_mins(1);

/// The answer to a request, once there is one. It is asked every frame and never waits.
pub type Answer<T> = Box<dyn Fn() -> Option<Result<T, ApiError>> + Send>;

/// What the app needs of the service: [`InputDevices`], or a fake one in a test.
pub trait InputService: Send {
    /// What is known about every device.
    fn snapshots(&self) -> Vec<InputSnapshot>;
    /// Reads the settings of a device.
    fn read(&self, id: DeviceId) -> Answer<()>;
    /// Changes a setting of a device.
    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome>;
}

impl InputService for InputDevices {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.snapshots()
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        let ticket = self.read_settings(id);
        Box::new(move || ticket.poll())
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        let ticket = InputDevices::set(self, id, setting);
        Box::new(move || ticket.poll())
    }
}

/// The device whose page is open, and the reading of its settings.
struct Open {
    id: DeviceId,
    /// It answered when it was last looked at.
    on: bool,
    reading: Option<Answer<()>>,
    /// When its settings were last asked for.
    asked: Option<Instant>,
}

/// The mice and keyboards of this computer and the changes asked for here.
#[derive(Default)]
pub struct InputHub {
    starting: Option<Receiver<InputDevices>>,
    service: Option<Box<dyn InputService>>,
    list: Vec<InputSnapshot>,
    open: Option<Open>,
    /// How the last reading of each device's settings ended.
    read: BTreeMap<DeviceId, Result<(), ApiError>>,
    asked: BTreeMap<DeviceId, (InputSetting, Answer<WriteOutcome>)>,
    ended: BTreeMap<DeviceId, (InputSetting, Result<WriteOutcome, ApiError>)>,
}

impl InputHub {
    /// Starts looking for them on a thread of its own, which also reads the id key (`key`). Without a
    /// key, or on a system where they are not supported yet, there are none.
    #[must_use]
    pub fn start(
        key: impl FnOnce() -> Option<[u8; 32]> + Send + 'static,
        clock: Clock,
        repaint: Repaint,
    ) -> Self {
        let (tx, starting) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("dc-input-devices".to_owned())
            .spawn(move || {
                let Some(key) = key() else { return };
                match InputDevices::start(key, clock, repaint.clone()) {
                    Ok(devices) => {
                        // The app is gone when this fails; dropping them closes every device.
                        let _ = tx.send(devices);
                        repaint();
                    }
                    Err(ApiError::NotSupported { .. }) => {}
                    Err(error) => tracing::warn!(%error, "the mice and keyboards are not read"),
                }
            });
        if let Err(error) = thread {
            tracing::warn!(%error, "the mice and keyboards are not read");
        }
        Self {
            starting: Some(starting),
            ..Self::default()
        }
    }

    /// The hub on a service that runs already (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn on(service: impl InputService + 'static) -> Self {
        Self {
            service: Some(Box::new(service)),
            ..Self::default()
        }
    }

    /// The devices as of the last tick, one by its cable and by its receiver twice.
    #[must_use]
    pub fn list(&self) -> &[InputSnapshot] {
        &self.list
    }

    /// The devices as of the last tick, each once: by the way that reaches it.
    #[must_use]
    pub fn each(&self) -> Vec<&InputSnapshot> {
        let once = input_devices::beside(&self.list, Vec::new());
        once.iter().filter_map(|p| self.get(p.id)).collect()
    }

    /// The device with this id.
    #[must_use]
    pub fn get(&self, id: DeviceId) -> Option<&InputSnapshot> {
        self.list.iter().find(|s| s.peripheral.id == id)
    }

    /// The entry that stands for `id` in [`Self::each`]: itself, or the same device by its other way.
    #[must_use]
    pub fn stand_in(&self, id: DeviceId) -> Option<DeviceId> {
        let wanted = self.get(id)?;
        let each = self.each();
        let same = |s: &&&InputSnapshot| {
            s.peripheral.name == wanted.peripheral.name && s.by_cable != wanted.by_cable
        };
        let own = each.iter().find(|s| s.peripheral.id == id);
        own.or_else(|| each.iter().find(same))
            .map(|s| s.peripheral.id)
    }

    /// How the last reading of its settings ended; `None` before the first.
    #[must_use]
    pub fn read_ended(&self, id: DeviceId) -> Option<&Result<(), ApiError>> {
        self.read.get(&id)
    }

    /// What was last asked of the device here.
    #[must_use]
    pub fn ask(&self, id: DeviceId) -> Ask<'_> {
        if let Some((setting, _)) = self.asked.get(&id) {
            return Ask::Waiting(setting);
        }
        self.ended
            .get(&id)
            .map_or(Ask::Nothing, |(setting, answer)| {
                Ask::Ended(setting, answer)
            })
    }

    /// Asks for a change. One at a time: nothing is sent while another waits.
    pub(crate) fn request(&mut self, id: DeviceId, setting: InputSetting) {
        if self.asked.contains_key(&id) {
            return;
        }
        match &self.service {
            Some(service) => {
                self.ended.remove(&id);
                let answer = service.set(id, setting.clone());
                self.asked.insert(id, (setting, answer));
            }
            None => {
                self.ended
                    .insert(id, (setting, Err(ApiError::NotConnected)));
            }
        }
    }

    /// Says whose page is open, so that its settings are read. When they are next due.
    pub(crate) fn show(&mut self, id: Option<DeviceId>, now: Instant) -> Option<Duration> {
        let device = id.and_then(|id| self.get(id));
        let Some((id, on)) = device.map(|s| (s.peripheral.id, s.state == InputState::On)) else {
            self.open = None;
            return None;
        };
        let service = self.service.as_ref()?;
        let open = match &mut self.open {
            Some(open) if open.id == id => open,
            other => other.insert(Open {
                id,
                on: false,
                reading: None,
                asked: None,
            }),
        };
        let back = on && !open.on;
        open.on = on;
        if !on || open.reading.is_some() || self.asked.contains_key(&id) {
            return None;
        }
        let since = open.asked.map(|at| now.saturating_duration_since(at));
        match since.and_then(|gone| READ_AGAIN.checked_sub(gone)) {
            Some(left) if !back && !left.is_zero() => Some(left),
            Some(_) | None => {
                open.asked = Some(now);
                open.reading = Some(service.read(id));
                None
            }
        }
    }

    /// Whether a change waits for a device: its page turns a spinner then.
    #[must_use]
    pub fn waiting(&self) -> bool {
        let pending =
            |r: &Reading<WriteState<_>>| matches!(r.value(), Some(WriteState::Pending { .. }));
        !self.asked.is_empty()
            || self
                .list
                .iter()
                .filter_map(|s| s.settings.as_ref())
                .any(|s| s.values.values().any(pending))
    }

    /// Takes in what happened since the last call; whether there is anything new to draw.
    pub(crate) fn tick(&mut self) -> bool {
        match self.starting.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Ok(service)) => {
                self.service = Some(Box::new(service));
                self.starting = None;
            }
            Some(Err(TryRecvError::Disconnected)) => self.starting = None,
        }
        let answered: Vec<_> = self
            .asked
            .iter()
            .filter_map(|(id, (_, answer))| Some((*id, answer()?)))
            .collect();
        let mut changed = !answered.is_empty();
        for (id, answer) in answered {
            if let Some((setting, _)) = self.asked.remove(&id) {
                self.ended.insert(id, (setting, answer));
            }
        }
        if let Some(open) = &mut self.open
            && let Some(answer) = open.reading.as_ref().and_then(|answer| answer())
        {
            open.reading = None;
            changed |= self.read.insert(open.id, answer.clone()) != Some(answer);
        }
        // After the answers: a reading an answer came with is in this list then.
        if let Some(service) = &self.service {
            let list = service.snapshots();
            if list != self.list {
                self.list = list;
                changed = true;
            }
        }
        // How a change ended belongs to the time the device was on.
        let list = &self.list;
        let on = |id: &DeviceId| {
            list.iter()
                .any(|s| s.peripheral.id == *id && s.state == InputState::On)
        };
        self.ended.retain(|id, _| on(id));
        changed
    }
}
