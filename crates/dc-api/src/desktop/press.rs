//! What a shortcut press does (feature 8; design/mock/index.html `TOASTS`, gap G122), for every
//! front end: the app's global shortcuts and `dcx shortcut`. The target and the change, from
//! confirmed state only; each front end words the outcome itself.
//!
//! - The target is the headphones this computer plays to: the system's default output, when it is
//!   a Bluetooth device listed as headphones or earbuds. Connect, when sound goes nowhere known,
//!   uses the ones last connected through the app ([`last_headphones`](crate::last_headphones)).
//! - Next listening mode asks for the mode after the confirmed one; mute asks for the other of the
//!   confirmed mute; Connect disconnects headphones that are connected and connects ones that
//!   are not. The device or the system confirms (rule A5).
//! - No headphones connected, or a target that is not clear: nothing is changed, and
//!   [`Decision::Nothing`] says why.

use dc_core::{DeviceId, Freshness, LinkState, Reading, WriteState};

use super::DesktopError;
use super::output::Output;
use super::shortcuts::Action;
use crate::{DeviceSnapshot, NcAsmSetting, Setting, Silence, is_audio};

/// The headset microphone of a device, as the sound system read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mic {
    /// The sound system reads it muted.
    pub muted: bool,
    /// It is read and no change of it waits; otherwise it is read again first.
    pub ready: bool,
}

/// What a press is decided over.
pub struct Facts<'a> {
    /// The devices as they are now.
    pub devices: &'a [DeviceSnapshot],
    /// Whether a change of the device waits for its answer.
    pub write_pending: &'a dyn Fn(DeviceId) -> bool,
    /// Whether a connect or disconnect of the device waits for its answer.
    pub link_waiting: &'a dyn Fn(DeviceId) -> bool,
    /// The device's headset microphone, when the sound system lists one.
    pub mic: &'a dyn Fn(DeviceId) -> Option<Mic>,
}

/// Why a press changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nothing {
    /// No headphones are connected (`keys-nodev`).
    NoHeadphones,
    /// Sound does not play to headphones that are listed (`keys-unclear`).
    Unclear,
    /// Connect has no headphones to connect (`keys-nolast`).
    NoLast,
    /// The device's listening mode is not known or cannot be changed (`keys-nomode`).
    ModeNotChanged(DeviceId),
    /// The sound system does not list the device's microphone, or did not answer (`keys-nomic`).
    MicNotChanged(DeviceId),
}

/// What to do about a press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Ask the device for this change.
    Write(DeviceId, Setting),
    /// Ask the sound system to mute (`true`) or unmute the device's microphone.
    Mute(DeviceId, bool),
    /// The microphone of the device is not read yet: read it, then decide again.
    ReadMic(DeviceId),
    /// Ask the OS to connect (`true`) or disconnect the device.
    Link(DeviceId, bool),
    /// A change of the device already waits; this press adds nothing.
    Busy(DeviceId),
    /// Nothing is changed, for this reason.
    Nothing(Nothing),
}

/// Decides what `action` does, given what the system plays to (`output`), the headphones last
/// connected through the app (`last`, from [`last_headphones`](crate::last_headphones)) and the
/// devices as they are now.
#[must_use]
pub fn decide(
    action: Action,
    output: &Result<Output, DesktopError>,
    last: Option<DeviceId>,
    facts: &Facts<'_>,
) -> Decision {
    let playing = match output {
        Ok(Output::Bluetooth(id)) => facts
            .devices
            .iter()
            .find(|d| d.id == *id && is_audio(d) && is_up(d)),
        Ok(Output::NotBluetooth | Output::NoDefault) | Err(_) => None,
    };
    match action {
        Action::NextMode | Action::Mute => {
            if !facts.devices.iter().any(|d| is_audio(d) && is_up(d)) {
                return Decision::Nothing(Nothing::NoHeadphones);
            }
            let Some(device) = playing else {
                return Decision::Nothing(Nothing::Unclear);
            };
            if action == Action::NextMode {
                next_mode(device, facts)
            } else {
                mute(device, facts)
            }
        }
        Action::Connect => connect(playing, last, facts),
        // A scene is not about the headphones in use; the app puts it on itself (`crate::scenes`).
        Action::Scene1 | Action::Scene2 | Action::Scene3 => Decision::Nothing(Nothing::Unclear),
    }
}

/// Whether the device's link is connected.
#[must_use]
pub fn is_up(d: &DeviceSnapshot) -> bool {
    match d.link {
        LinkState::Connected { .. } => true,
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => false,
    }
}

/// Whether the device is connected and answers.
#[must_use]
pub fn answering(d: &DeviceSnapshot) -> bool {
    is_up(d)
        && match d.silence {
            Silence::Answering => true,
            Silence::Silent { .. } => false,
        }
}

/// Whether a change of the listening mode waits for the device's answer.
#[must_use]
pub fn is_pending(state: &WriteState<NcAsmSetting>) -> bool {
    match state {
        WriteState::Pending { .. } => true,
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => false,
    }
}

/// The device's listening state, when it is current on a link that answers.
#[must_use]
pub fn listening(d: &DeviceSnapshot) -> Option<&WriteState<NcAsmSetting>> {
    if d.listening_modes.is_empty() || !answering(d) {
        return None;
    }
    match &d.listening {
        Reading::Value { value, freshness } if is_fresh(*freshness) => Some(value),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

fn is_fresh(freshness: Freshness) -> bool {
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => true,
        Freshness::Stale { .. } => false,
    }
}

/// Whether the device's listening mode can be changed now: its link is connected and the reading
/// is a value that is not stale.
fn can_change(d: &DeviceSnapshot) -> bool {
    is_up(d)
        && match &d.listening {
            Reading::Value { freshness, .. } => is_fresh(*freshness),
            Reading::Unsupported { .. } | Reading::Error(_) => false,
        }
}

/// Connect can be asked for a device that is not connected and not being connected.
fn can_connect(d: &DeviceSnapshot, facts: &Facts<'_>) -> bool {
    let idle = match d.link {
        LinkState::NotConnected { .. } | LinkState::Lost { .. } => true,
        LinkState::Connected { .. } | LinkState::Connecting | LinkState::Reconnecting { .. } => {
            false
        }
    };
    idle && !(facts.link_waiting)(d.id)
}

fn next_mode(d: &DeviceSnapshot, facts: &Facts<'_>) -> Decision {
    let Some(state) = listening(d) else {
        return Decision::Nothing(Nothing::ModeNotChanged(d.id));
    };
    if is_pending(state) || (facts.write_pending)(d.id) {
        return Decision::Busy(d.id);
    }
    if !can_change(d) {
        return Decision::Nothing(Nothing::ModeNotChanged(d.id));
    }
    let confirmed = *state.shown();
    let modes = d.listening_modes;
    let next = modes
        .iter()
        .position(|m| *m == confirmed.mode)
        .and_then(|i| modes.get(i.saturating_add(1)).or_else(|| modes.first()))
        .copied()
        .filter(|m| *m != confirmed.mode);
    match next {
        Some(mode) => Decision::Write(d.id, Setting::Listening(NcAsmSetting { mode, ..confirmed })),
        None => Decision::Nothing(Nothing::ModeNotChanged(d.id)),
    }
}

fn mute(d: &DeviceSnapshot, facts: &Facts<'_>) -> Decision {
    match (facts.mic)(d.id) {
        None => Decision::Nothing(Nothing::MicNotChanged(d.id)),
        Some(mic) if !mic.ready => Decision::ReadMic(d.id),
        Some(mic) => Decision::Mute(d.id, !mic.muted),
    }
}

fn connect(
    playing: Option<&DeviceSnapshot>,
    last: Option<DeviceId>,
    facts: &Facts<'_>,
) -> Decision {
    let target = playing.or_else(|| {
        let last = last?;
        facts.devices.iter().find(|d| d.id == last && is_audio(d))
    });
    let Some(device) = target else {
        return Decision::Nothing(Nothing::NoLast);
    };
    if (facts.link_waiting)(device.id) {
        return Decision::Busy(device.id);
    }
    if is_up(device) {
        Decision::Link(device.id, false)
    } else if can_connect(device, facts) {
        Decision::Link(device.id, true)
    } else {
        // Connecting or reconnecting by itself: the system is at it already.
        Decision::Busy(device.id)
    }
}

#[cfg(test)]
mod tests;
