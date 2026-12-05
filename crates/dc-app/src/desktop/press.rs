//! What a shortcut press does (feature 8; design/mock/index.html `TOASTS`, gap G122): the target
//! and the change, from confirmed state only, and the notification that says how it ended.
//!
//! - The target is the headphones this computer plays to: the system's default output, when it is
//!   a Bluetooth device the app lists as headphones or earbuds. Connect, when sound goes nowhere
//!   it knows, uses the ones last connected through the app (kept as an id; one no longer listed
//!   is unclear).
//! - Next listening mode asks for the mode after the confirmed one; mute asks for the other of the
//!   confirmed mute; Connect disconnects headphones that are connected and connects ones that
//!   are not. The device or the system confirms (rule A5).
//! - No headphones connected, or a target that is not clear: nothing is changed and a
//!   notification says so.

use dc_api::desktop::DesktopError;
use dc_api::desktop::notify::Notice;
use dc_api::desktop::output::Output;
use dc_api::desktop::shortcuts::Action;
use dc_api::{DeviceSnapshot, ListeningMode, NcAsmSetting, Setting};
use dc_core::DeviceId;

use super::menu::{Facts, can_connect, is_audio, is_pending, is_up, listening};
use crate::link_requests::LinkRequest;
use crate::view::device::{can_write, display_name};
use crate::view::labels::mode_label;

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
    Busy,
    /// Nothing is changed; the notification says why.
    Nothing(Notice),
}

/// Decides what `action` does, given what the system plays to (`output`), the headphones last
/// connected through the app (`last`) and the devices as they are now.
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
                return Decision::Nothing(no_headphones());
            }
            let Some(device) = playing else {
                return Decision::Nothing(unclear());
            };
            if action == Action::NextMode {
                next_mode(device, facts)
            } else {
                mute(device, facts)
            }
        }
        Action::Connect => connect(playing, last, facts),
    }
}

/// The headphones Connect uses: the device last connected through the app this run (`recorded`)
/// when it is headphones or earbuds, otherwise the one kept from before (`kept`).
pub fn last_headphones(
    recorded: Option<DeviceId>,
    kept: Option<DeviceId>,
    devices: &[DeviceSnapshot],
) -> Option<DeviceId> {
    recorded
        .filter(|id| devices.iter().any(|d| d.id == *id && is_audio(d)))
        .or(kept)
}

fn next_mode(d: &DeviceSnapshot, facts: &Facts<'_>) -> Decision {
    let Some(state) = listening(d) else {
        return Decision::Nothing(mode_not_changed(d));
    };
    if is_pending(state) || (facts.write_pending)(d.id) {
        return Decision::Busy;
    }
    if !can_write(d, &d.listening) {
        return Decision::Nothing(mode_not_changed(d));
    }
    let confirmed = *state.shown();
    let modes = &d.listening_modes;
    let next = modes
        .iter()
        .position(|m| *m == confirmed.mode)
        .and_then(|i| modes.get(i.saturating_add(1)).or_else(|| modes.first()))
        .copied()
        .filter(|m| *m != confirmed.mode);
    match next {
        Some(mode) => Decision::Write(d.id, Setting::Listening(NcAsmSetting { mode, ..confirmed })),
        None => Decision::Nothing(mode_not_changed(d)),
    }
}

fn mute(d: &DeviceSnapshot, facts: &Facts<'_>) -> Decision {
    match (facts.mic)(d.id) {
        None => Decision::Nothing(mic_not_changed(d)),
        Some(mic) if !mic.enabled => Decision::ReadMic(d.id),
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
        return Decision::Nothing(no_last());
    };
    if (facts.link_request)(device.id).is_some_and(LinkRequest::waiting) {
        return Decision::Busy;
    }
    if is_up(device) {
        Decision::Link(device.id, false)
    } else if can_connect(device, facts) {
        Decision::Link(device.id, true)
    } else {
        // Connecting or reconnecting by itself: the system is at it already.
        Decision::Busy
    }
}

fn notice(summary: String, body: &str) -> Notice {
    Notice {
        summary,
        body: body.to_owned(),
    }
}

// derived-doc: design/mock/index.html `TOASTS` (`nodev`, approved 2026-12-05; the rest proposed in
// G122, the toasts approved in principle by the coordinator 2026-12-06).

/// `keys-nodev`.
pub fn no_headphones() -> Notice {
    notice(
        "No headphones connected".to_owned(),
        "The shortcut changed nothing.",
    )
}

/// `keys-unclear`.
pub fn unclear() -> Notice {
    notice(
        "Not sure which headphones".to_owned(),
        "Sound does not play to headphones Device Center knows. The shortcut changed nothing.",
    )
}

/// `keys-nolast`.
pub fn no_last() -> Notice {
    notice(
        "No headphones to connect".to_owned(),
        "Connect your headphones once, and the shortcut connects them next time. Nothing changed.",
    )
}

/// `keys-nomode`: the mode is not known, or not one the app can change.
pub fn mode_not_changed(d: &DeviceSnapshot) -> Notice {
    notice(
        format!("{}: listening mode not changed", display_name(d)),
        "Its listening mode is not known or cannot be changed here.",
    )
}

/// `keys-nomic`: the sound system does not list its microphone, or did not answer.
pub fn mic_not_changed(d: &DeviceSnapshot) -> Notice {
    notice(
        format!("{}: microphone not changed", display_name(d)),
        "The sound system does not list its microphone, or did not answer.",
    )
}

/// `keys-done`: the headphones confirmed `mode`.
pub fn mode_done(d: &DeviceSnapshot, mode: ListeningMode) -> Notice {
    notice(
        format!("{}: {}", display_name(d), mode_label(mode)),
        "Confirmed by the headphones.",
    )
}

/// `keys-failed`: the change was not confirmed; `still` is the confirmed mode, if known.
pub fn mode_failed(d: &DeviceSnapshot, still: Option<ListeningMode>) -> Notice {
    let body = still.map_or_else(
        || "Its listening mode is not known now.".to_owned(),
        |m| format!("Still on {}.", mode_label(m)),
    );
    notice(
        format!("{} did not confirm the change", display_name(d)),
        &body,
    )
}

/// `keys-muted`: the sound system read the change back.
pub fn mute_done(d: &DeviceSnapshot, muted: bool) -> Notice {
    notice(
        format!(
            "{}: microphone {}",
            display_name(d),
            if muted { "muted" } else { "on" }
        ),
        "Confirmed by the sound system.",
    )
}

/// `keys-mutefail`: the sound system did not read the change back.
pub fn mute_failed(d: &DeviceSnapshot, asked_mute: bool) -> Notice {
    notice(
        "The sound system did not confirm the change".to_owned(),
        &format!(
            "The microphone of {} is still {}.",
            display_name(d),
            if asked_mute { "on" } else { "muted" }
        ),
    )
}

/// `keys-connected`: the OS reported the change.
pub fn link_done(d: &DeviceSnapshot, connected: bool) -> Notice {
    notice(
        format!(
            "{} {}",
            display_name(d),
            if connected {
                "connected"
            } else {
                "disconnected"
            }
        ),
        "Confirmed by the system.",
    )
}

/// `keys-connectfail`: the OS did not report the change.
pub fn link_failed(d: &DeviceSnapshot, connect: bool) -> Notice {
    notice(
        format!(
            "{} did not {}",
            display_name(d),
            if connect { "connect" } else { "disconnect" }
        ),
        "The system did not confirm it. Nothing changed.",
    )
}

#[cfg(test)]
mod tests;
