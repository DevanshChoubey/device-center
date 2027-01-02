//! Connects and disconnects asked for from the app, and how the last one of each device ended.
//!
//! A request goes to the manager ([`DeviceManager::connect`], [`DeviceManager::disconnect`]); the
//! answer arrives later on a ticket, which [`LinkRequests::poll`] reads without blocking. The
//! operating system confirms the change (rule A5): the device's snapshot follows the OS, and a
//! request only colours how a link that has not changed yet is drawn (design/mock/index.html
//! `fView`, `fBanner`). One request per device at a time.
//!
//! What a failure leaves on screen ends when the device's link changes to connected, or, for a
//! disconnect that failed, a device Windows will not connect or disconnect (not an audio device)
//! and Bluetooth refused by the privacy settings, when its link changes at all. "Bluetooth is off" and "no adapter" also
//! end when the user opens the Bluetooth settings from them (gap G111: the mock gives that state
//! no other way back to Connect). "You disconnected it" ends when the device connects again.

use std::collections::BTreeMap;

use dc_api::{AUDIO_ONLY, ApiError, DeviceManager, LinkChange, Ticket};
use dc_core::DeviceId;

/// How a device's connect or disconnect stands, as the pages draw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkRequest {
    /// A connect is waiting for the OS (`connect-wait`).
    Connecting,
    /// A disconnect is waiting for the OS (`disconnect-wait`).
    Disconnecting,
    /// The last connect did not connect the device (`connect-failed`).
    ConnectFailed,
    /// The last connect or disconnect was refused because Bluetooth is off (`connect-btoff`).
    BluetoothOff,
    /// The last connect or disconnect was refused because there is no adapter (gap G111).
    NoAdapter,
    /// The last connect or disconnect was refused because the Bluetooth service of this computer does not run
    /// (`connect-noservice`).
    ServiceGone,
    /// This system cannot connect devices (`connect-os`).
    NotOnSystem,
    /// Windows connects and disconnects only audio devices for apps, and this is not one
    /// (`connect-os-audio`, `disconnect-os-audio`; gap G119).
    AudioOnly,
    /// The system's privacy settings do not let Device Center use Bluetooth (`connect-denied`,
    /// `disconnect-denied`; gap G119).
    NotAllowed,
    /// The last disconnect did not disconnect the device (`disconnect-failed`).
    DisconnectFailed,
    /// The user disconnected the device from here and it has not connected since
    /// (`disconnected`).
    Disconnected,
}

impl LinkRequest {
    /// Whether the request is still waiting for its answer.
    pub fn waiting(self) -> bool {
        match self {
            LinkRequest::Connecting | LinkRequest::Disconnecting => true,
            LinkRequest::ConnectFailed
            | LinkRequest::BluetoothOff
            | LinkRequest::NoAdapter
            | LinkRequest::ServiceGone
            | LinkRequest::NotOnSystem
            | LinkRequest::AudioOnly
            | LinkRequest::NotAllowed
            | LinkRequest::DisconnectFailed
            | LinkRequest::Disconnected => false,
        }
    }
}

/// What the answer to a connect (`connect`) or disconnect leaves on screen; `None` for nothing.
pub fn outcome(connect: bool, answer: &Result<LinkChange, ApiError>) -> Option<LinkRequest> {
    let error = match answer {
        // The snapshot shows the device connected; nothing else to say.
        Ok(LinkChange::Changed | LinkChange::Already) if connect => return None,
        Ok(LinkChange::Changed) => return Some(LinkRequest::Disconnected),
        // It was not connected: nothing was done here, so nothing to say.
        Ok(LinkChange::Already) => return None,
        Err(error) => error,
    };
    let failed = if connect {
        LinkRequest::ConnectFailed
    } else {
        LinkRequest::DisconnectFailed
    };
    match error {
        ApiError::BluetoothOff => Some(LinkRequest::BluetoothOff),
        ApiError::NoBluetoothAdapter => Some(LinkRequest::NoAdapter),
        ApiError::BluetoothServiceGone => Some(LinkRequest::ServiceGone),
        ApiError::PermissionDenied => Some(LinkRequest::NotAllowed),
        ApiError::NotSupported { reason } if *reason == AUDIO_ONLY => Some(LinkRequest::AudioOnly),
        ApiError::NotSupported { .. } if connect => Some(LinkRequest::NotOnSystem),
        // The app is closing: nothing is drawn any more.
        ApiError::Shutdown => None,
        // Every other answer means the device did not change; which one is not shown.
        ApiError::NotSupported { .. }
        | ApiError::DeviceUnknown
        | ApiError::NotConnected
        | ApiError::FeatureNotOnModel { .. }
        | ApiError::WritePending
        | ApiError::InvalidValue { .. }
        | ApiError::Refused { .. }
        | ApiError::TimerNotOurs { .. }
        | ApiError::ChangedMore { .. }
        | ApiError::SentInPart
        | ApiError::ControlChannelBusy
        | ApiError::HeldBySystem
        | ApiError::ConnectionRefused
        | ApiError::Transport(_)
        | ApiError::StateUnknown { .. }
        | ApiError::ConnectFailed
        | ApiError::LinkNotConfirmed { .. }
        | ApiError::TooManyRequests
        | ApiError::IdKey(_)
        | ApiError::CorsairCoolingDown { .. }
        | ApiError::CorsairWakeUnavailable
        | ApiError::Startup(_) => Some(failed),
    }
}

/// The connects and disconnects of every device.
#[derive(Default)]
pub struct LinkRequests {
    /// The request waiting for its answer, with whether it is a connect.
    outstanding: BTreeMap<DeviceId, (bool, Ticket<LinkChange>)>,
    /// How the last answered request ended, while it still applies.
    ended: BTreeMap<DeviceId, LinkRequest>,
    /// The Bluetooth service of the computer did not run when it was last looked at.
    service_gone: bool,
}

impl LinkRequests {
    /// No request and nothing ended.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the manager to connect (`connect`) or disconnect `id`. Refused here, with nothing
    /// sent, while the device has a request waiting (the answer is `false`). Otherwise how the
    /// last one ended is dropped and the request is sent.
    pub fn request(&mut self, manager: &DeviceManager, id: DeviceId, connect: bool) -> bool {
        if self.outstanding.contains_key(&id) {
            return false;
        }
        self.ended.remove(&id);
        let ticket = if connect {
            manager.connect(&id)
        } else {
            manager.disconnect(&id)
        };
        self.outstanding.insert(id, (connect, ticket));
        true
    }

    /// The devices whose request was answered since the last call. Never blocks.
    pub fn poll(&mut self) -> Vec<DeviceId> {
        let answered: Vec<(DeviceId, bool, Result<LinkChange, ApiError>)> = self
            .outstanding
            .iter()
            .filter_map(|(id, (connect, ticket))| ticket.poll().map(|a| (*id, *connect, a)))
            .collect();
        let mut ids = Vec::new();
        for (id, connect, answer) in answered {
            self.outstanding.remove(&id);
            if let Some(ended) = outcome(connect, &answer) {
                self.ended.insert(id, ended);
            }
            ids.push(id);
        }
        ids
    }

    /// The device's link changed: to connected (`connected`) everything ended is dropped;
    /// otherwise only what may say "it is still connected" is: a failed disconnect, a device
    /// Windows will not disconnect, and Bluetooth not allowed.
    pub fn link_changed(&mut self, id: DeviceId, connected: bool) {
        if connected
            || matches!(
                self.ended.get(&id),
                Some(
                    LinkRequest::DisconnectFailed
                        | LinkRequest::AudioOnly
                        | LinkRequest::NotAllowed
                )
            )
        {
            self.ended.remove(&id);
        }
    }

    /// The user opened the Bluetooth settings: "Bluetooth is off" and "no adapter" give way to
    /// Connect again (gap G111).
    pub fn settings_opened(&mut self) {
        self.ended
            .retain(|_, r| !matches!(r, LinkRequest::BluetoothOff | LinkRequest::NoAdapter));
    }

    /// Whether the Bluetooth service of the computer does not run now. When it runs again, nothing says any more that it does
    /// not (rule A1). Returns whether that changed.
    pub fn service_is_gone(&mut self, gone: bool) -> bool {
        let changed = std::mem::replace(&mut self.service_gone, gone) != gone;
        if changed && !gone {
            self.ended.retain(|_, r| *r != LinkRequest::ServiceGone);
        }
        changed
    }

    /// Keeps the requests of the listed devices only.
    pub fn retain(&mut self, listed: &[DeviceId]) {
        self.outstanding.retain(|id, _| listed.contains(id));
        self.ended.retain(|id, _| listed.contains(id));
    }

    /// How the device's request stands: waiting, or how the last one ended.
    pub fn of(&self, id: DeviceId) -> Option<LinkRequest> {
        if let Some((connect, _)) = self.outstanding.get(&id) {
            return Some(if *connect {
                LinkRequest::Connecting
            } else {
                LinkRequest::Disconnecting
            });
        }
        self.ended.get(&id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connect_that_worked_leaves_nothing_and_a_disconnect_says_so() {
        assert_eq!(outcome(true, &Ok(LinkChange::Changed)), None);
        assert_eq!(outcome(true, &Ok(LinkChange::Already)), None);
        assert_eq!(
            outcome(false, &Ok(LinkChange::Changed)),
            Some(LinkRequest::Disconnected)
        );
        assert_eq!(outcome(false, &Ok(LinkChange::Already)), None);
    }

    #[test]
    fn refusals_say_why_only_where_the_mock_has_a_state_for_it() {
        let not_here = ApiError::NotSupported { reason: "no" };
        // The reason Windows' transport gives (dc-transport `winrt::map_error`, G119).
        let audio_only = ApiError::NotSupported {
            reason: "Windows lets apps connect only Bluetooth audio devices",
        };
        for (connect, error, shown) in [
            (true, ApiError::ConnectFailed, LinkRequest::ConnectFailed),
            (
                true,
                ApiError::LinkNotConfirmed { connected: true },
                LinkRequest::ConnectFailed,
            ),
            (true, ApiError::BluetoothOff, LinkRequest::BluetoothOff),
            (false, ApiError::BluetoothOff, LinkRequest::BluetoothOff),
            (true, ApiError::NoBluetoothAdapter, LinkRequest::NoAdapter),
            (
                true,
                ApiError::BluetoothServiceGone,
                LinkRequest::ServiceGone,
            ),
            (
                false,
                ApiError::BluetoothServiceGone,
                LinkRequest::ServiceGone,
            ),
            (true, not_here.clone(), LinkRequest::NotOnSystem),
            (false, not_here, LinkRequest::DisconnectFailed),
            (true, audio_only.clone(), LinkRequest::AudioOnly),
            (false, audio_only, LinkRequest::AudioOnly),
            (true, ApiError::PermissionDenied, LinkRequest::NotAllowed),
            (false, ApiError::PermissionDenied, LinkRequest::NotAllowed),
            (
                false,
                ApiError::Transport("x".to_owned()),
                LinkRequest::DisconnectFailed,
            ),
        ] {
            assert_eq!(outcome(connect, &Err(error)), Some(shown));
        }
        assert_eq!(outcome(true, &Err(ApiError::Shutdown)), None);
    }

    #[test]
    fn what_ended_gives_way_when_the_link_or_the_settings_change() {
        let id = DeviceId::from_bytes([1; 16]);
        let mut r = LinkRequests::new();
        for (ended, connected, kept) in [
            (LinkRequest::DisconnectFailed, false, false),
            (LinkRequest::Disconnected, false, true),
            (LinkRequest::ConnectFailed, false, true),
            (LinkRequest::Disconnected, true, false),
            (LinkRequest::ConnectFailed, true, false),
            (LinkRequest::AudioOnly, false, false),
            (LinkRequest::NotAllowed, false, false),
            (LinkRequest::AudioOnly, true, false),
        ] {
            r.ended.insert(id, ended);
            r.link_changed(id, connected);
            assert_eq!(r.of(id).is_some(), kept, "{ended:?} {connected}");
        }
        r.ended.insert(id, LinkRequest::BluetoothOff);
        r.settings_opened();
        assert_eq!(r.of(id), None);
        r.ended.insert(id, LinkRequest::NotOnSystem);
        r.settings_opened();
        assert_eq!(r.of(id), Some(LinkRequest::NotOnSystem));
    }
}
