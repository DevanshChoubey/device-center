//! The gaming headsets with a USB dongle, as the app holds them (gap G152).
//!
//! `dc_api::headsets` finds, reads and changes them on a thread of its own; this type keeps the last
//! list it gave, one change in flight per headset, and how the last one ended. Nothing here waits:
//! `HeadsetHub::tick` looks at what is there. A change shows as made only when the headset's reading
//! says so (rule A5).

mod trials;
mod virtuoso;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use dc_api::headsets::{
    HeadsetSent, HeadsetSetting, HeadsetSnapshot, HeadsetState, HeadsetUnread, Headsets,
};
use dc_api::{ApiError, Repaint, Ticket, WriteOutcome};
use dc_core::{Clock, DeviceId};

pub use trials::HeadsetTrials;
use virtuoso::VirtuosoHub;
pub use virtuoso::VirtuosoIntent;

use crate::view::headset::{Ask, SendState};
use crate::view::input::trial::TrialIntent;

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
    sending: BTreeMap<DeviceId, (HeadsetUnread, Ticket<HeadsetSent>)>,
    not_sent: BTreeMap<DeviceId, (HeadsetUnread, ApiError)>,
    /// The headset whose dialog "Keep what the headset has now?" is open.
    keeping: Option<DeviceId>,
    /// "Try it".
    pub trials: HeadsetTrials,
    pub(crate) virtuoso: VirtuosoHub,
}

/// What a click asks of a headset that never says what it is set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendIntent {
    /// Send this once.
    Send(HeadsetUnread),
    /// Open the dialog that asks before it keeps what it has.
    AskKeep,
    /// The dialog was confirmed.
    Keep,
}

impl HeadsetHub {
    /// Starts looking for headsets on a thread of its own, which also reads the id key (`key`).
    /// Trials are kept in `dir`. Without a key, or on a system where they are not supported yet, there are none.
    #[must_use]
    pub fn start(
        key: impl FnOnce() -> Option<[u8; 32]> + Send + 'static,
        dir: Option<PathBuf>,
        clock: Clock,
        repaint: Repaint,
    ) -> Self {
        let (tx, starting) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("dc-headsets".to_owned())
            .spawn(move || {
                let Some(key) = key() else { return };
                match Headsets::start_with_virtuoso(key, clock, repaint.clone(), dir.as_deref()) {
                    Ok(headsets) => {
                        if let Some(dir) = dir {
                            headsets.keep_trials_in(&dir);
                        }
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
        !self.asked.is_empty()
            || !self.sending.is_empty()
            || self.virtuoso.waiting()
            || self.list.iter().any(HeadsetSnapshot::waits)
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
                let ticket = if let HeadsetSetting::Extra(what, value) = setting
                    && what.game_buds_button()
                {
                    let Some(shown) = self.get(id) else {
                        self.ended
                            .insert(id, (setting, Err(ApiError::NotConnected)));
                        return;
                    };
                    service.set_button(shown, what, value)
                } else {
                    service.set(&id, setting)
                };
                self.asked.insert(id, (setting, ticket));
            }
            None => {
                self.ended
                    .insert(id, (setting, Err(ApiError::NotConnected)));
            }
        }
    }

    /// What was sent to this headset here, or could not be.
    #[must_use]
    pub fn send_state(&self, id: DeviceId) -> SendState<'_> {
        SendState {
            waits: self.sending.get(&id).map(|s| s.0),
            failed: self.not_sent.get(&id).map(|(what, why)| (*what, why)),
            last: self.get(id).and_then(|s| s.last_sent),
        }
    }

    /// The headset of the open dialog, while it can keep what it has.
    #[must_use]
    pub fn keep_dialog(&self) -> Option<&HeadsetSnapshot> {
        let s = self.get(self.keeping?)?;
        (s.can_keep && s.state == HeadsetState::On).then_some(s)
    }

    /// Closes the dialog. Nothing is sent.
    pub(crate) fn cancel(&mut self) {
        self.keeping = None;
        self.virtuoso.cancel();
    }

    pub(crate) fn send(&mut self, id: DeviceId, step: SendIntent) {
        match step {
            SendIntent::Send(what) => self.send_now(id, what),
            SendIntent::AskKeep => self.keeping = Some(id),
            SendIntent::Keep => {
                if self.keep_dialog().is_some() {
                    self.send_now(id, HeadsetUnread::Keep);
                }
                self.keeping = None;
            }
        }
    }

    fn send_now(&mut self, id: DeviceId, what: HeadsetUnread) {
        if self.sending.contains_key(&id) {
            return;
        }
        self.not_sent.remove(&id);
        if let Some(service) = &self.service {
            let ticket = service.send_unread(&id, what);
            self.sending.insert(id, (what, ticket));
        } else {
            self.not_sent.insert(id, (what, ApiError::NotConnected));
        }
    }

    /// Does a step of "Try it".
    pub(crate) fn apply_trial(&mut self, intent: TrialIntent) {
        self.trials.apply(self.service.as_ref(), intent);
    }

    /// Applies a Virtuoso XT settings or recovery action on the background service.
    pub(crate) fn apply_virtuoso(&mut self, intent: VirtuosoIntent) {
        if let Some(service) = self.service.as_ref() {
            self.virtuoso.apply(service, intent);
        }
    }

    /// Takes the answers about what was sent; whether there were any.
    fn take_sent(&mut self) -> bool {
        let before = self.sending.len();
        let not_sent = &mut self.not_sent;
        self.sending.retain(|id, (what, ticket)| {
            let Some(end) = ticket.poll() else {
                return true;
            };
            if let Err(error) = end {
                not_sent.insert(*id, (*what, error));
            }
            false
        });
        let closes = self.keeping.is_some() && self.keep_dialog().is_none();
        if closes {
            self.keeping = None;
        }
        closes || self.sending.len() != before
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
        let mut changed = !answered.is_empty() | self.take_sent();
        changed |= self.trials.poll(self.service.as_ref());
        for (id, setting, answer) in answered {
            self.asked.remove(&id);
            self.ended.insert(id, (setting, answer));
        }
        // After the answers: a reading an answer came with is in this list then.
        if let Some(service) = &self.service {
            let list = service.snapshots();
            changed |= list != self.list;
            // An identical GameBuds read still replaces the proof used for the next button change.
            self.list = list;
            changed |= self.virtuoso.poll(service, &self.list);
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
