//! The gaming headsets with a USB dongle, as the app holds them (gap G152).
//!
//! `dc_api::headsets` finds, reads and changes them on a thread of its own; this type keeps the last
//! list it gave, one change in flight per headset, and how the last one ended. Nothing here waits:
//! `HeadsetHub::tick` looks at what is there. A change shows as made only when the headset's reading
//! says so (rule A5).

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use dc_api::headsets::{HeadsetSetting, HeadsetSnapshot, HeadsetState, Headsets};
use dc_api::{ApiError, Repaint, Ticket, WriteOutcome};
use dc_core::{Clock, DeviceId};

use crate::view::headset::Ask;

/// How a change ended.
type Answer = Result<WriteOutcome, ApiError>;

/// The headsets of this computer and the changes asked for here.
#[derive(Default)]
pub struct HeadsetHub {
    starting: Option<Receiver<Headsets>>,
    service: Option<Headsets>,
    list: Vec<HeadsetSnapshot>,
    asked: BTreeMap<DeviceId, (HeadsetSetting, Ticket<WriteOutcome>)>,
    ended: BTreeMap<DeviceId, (HeadsetSetting, Answer)>,
}

impl HeadsetHub {
    /// Starts looking for headsets on a thread of its own, which also reads the id key (`key`).
    /// Without a key, or on a system where they are not supported yet, there are none.
    #[must_use]
    pub fn start(
        key: impl FnOnce() -> Option<[u8; 32]> + Send + 'static,
        clock: Clock,
        repaint: Repaint,
    ) -> Self {
        let (tx, starting) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("dc-headsets".to_owned())
            .spawn(move || {
                let Some(key) = key() else { return };
                match Headsets::start(key, clock, repaint.clone()) {
                    Ok(headsets) => {
                        // The app is gone when this fails; dropping them closes every dongle.
                        let _ = tx.send(headsets);
                        repaint();
                    }
                    Err(ApiError::NotSupported { .. }) => {}
                    Err(error) => tracing::warn!(%error, "the headsets with a dongle are not read"),
                }
            });
        if let Err(error) = thread {
            tracing::warn!(%error, "the headsets with a dongle are not read");
        }
        Self {
            starting: Some(starting),
            ..Self::default()
        }
    }

    /// The hub on a service that runs already (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn on(service: Headsets) -> Self {
        Self {
            service: Some(service),
            ..Self::default()
        }
    }

    /// The hub with this list and nothing behind it (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn showing(list: Vec<HeadsetSnapshot>) -> Self {
        Self {
            list,
            ..Self::default()
        }
    }

    /// The headsets as of the last tick.
    #[must_use]
    pub fn list(&self) -> &[HeadsetSnapshot] {
        &self.list
    }

    /// The headset with this id.
    #[must_use]
    pub fn get(&self, id: DeviceId) -> Option<&HeadsetSnapshot> {
        self.list.iter().find(|s| s.peripheral.id == id)
    }

    /// What was last asked of the headset here.
    #[must_use]
    pub fn ask(&self, id: DeviceId) -> Ask<'_> {
        if let Some((setting, _)) = self.asked.get(&id) {
            return Ask::Waiting(*setting);
        }
        self.ended
            .get(&id)
            .map_or(Ask::Nothing, |(setting, answer)| {
                Ask::Ended(*setting, answer)
            })
    }

    /// Whether a change waits for a headset: its page turns a spinner then.
    #[must_use]
    pub fn waiting(&self) -> bool {
        !self.asked.is_empty() || self.list.iter().any(HeadsetSnapshot::waits)
    }

    /// The page of a device was opened. One that is asked seldom is asked again.
    pub(crate) fn opened(&self, id: DeviceId) {
        if let (Some(service), true) = (&self.service, self.get(id).is_some()) {
            service.look(&id);
        }
    }

    /// Asks for a change. One at a time: nothing is sent while another waits.
    pub(crate) fn request(&mut self, id: DeviceId, setting: HeadsetSetting) {
        if self.asked.contains_key(&id) {
            return;
        }
        match &self.service {
            Some(service) => {
                self.ended.remove(&id);
                self.asked.insert(id, (setting, service.set(&id, setting)));
            }
            None => {
                self.ended
                    .insert(id, (setting, Err(ApiError::NotConnected)));
            }
        }
    }

    /// Takes in what happened since the last call; whether there is anything new to draw.
    pub(crate) fn tick(&mut self) -> bool {
        match self.starting.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Ok(service)) => {
                self.service = Some(service);
                self.starting = None;
            }
            Some(Err(TryRecvError::Disconnected)) => self.starting = None,
        }
        let answered: Vec<(DeviceId, HeadsetSetting, Answer)> = self
            .asked
            .iter()
            .filter_map(|(id, (setting, ticket))| Some((*id, *setting, ticket.poll()?)))
            .collect();
        let mut changed = !answered.is_empty();
        for (id, setting, answer) in answered {
            self.asked.remove(&id);
            self.ended.insert(id, (setting, answer));
        }
        // After the answers: a reading an answer came with is in this list then.
        if let Some(service) = &self.service {
            let list = service.snapshots();
            if list != self.list {
                self.list = list;
                changed = true;
            }
        }
        // How a change ended belongs to the time the headset was on.
        let list = &self.list;
        self.ended.retain(|id, _| {
            list.iter()
                .any(|s| s.peripheral.id == *id && s.state == HeadsetState::On)
        });
        changed
    }
}
