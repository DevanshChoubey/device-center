//! `dcx shortcut next-mode|mute|connect`: what the app's global shortcuts do (feature 8, gap
//! G122), for a desktop that offers apps no global shortcuts, where a person binds these commands
//! in its own keyboard settings.
//!
//! The decision is the app's own (`dc_api::desktop::press`): the target is the headphones this
//! computer plays to, read from the system's default output; Connect, when sound goes nowhere
//! known, uses the headphones the running app connected last (its answer over the local
//! connection). With no app running there are none: `dcx` cannot know the app's kept choice.
//!
//! A change counts only once the device, the sound system or the OS confirms it (rule A5);
//! nothing is retried. The command never asks anything: none of the three is sensitive (rule A4),
//! and a key binding has no terminal. Exit codes: 0 changed and confirmed, 1 nothing changed,
//! 3 not confirmed.

use std::sync::Arc;

use dc_api::control::Client;
use dc_api::desktop::DesktopError;
use dc_api::desktop::mic::{MicReading, Microphones};
use dc_api::desktop::output::{Output, Outputs};
use dc_api::desktop::press::{self, Decision, Facts, Mic, Nothing};
use dc_api::desktop::shortcuts::Action;
use dc_api::{
    ApiError, DeviceSnapshot, LinkChange, ListeningMode, Setting, WriteOutcome, is_audio,
};
use dc_core::DeviceId;

use crate::app::{App, Devices};
use crate::{
    Failure, LIST_LIMIT, NOT_CONFIRMED, SETTLE_LIMIT, api_error, render, select, setting_up,
};

/// In a build that can replay fixtures, keeps this computer's sound system out of reach, as if it
/// had none (tests: nothing is read from or changed on the real one).
#[cfg(feature = "replay")]
pub(crate) const NO_SYSTEM_SOUND_ENV: &str = "DC_TEST_NO_SYSTEM_SOUND";

/// What `dcx shortcut connect` says when the running app is from before `dcx shortcut`.
const OLDER_APP: &str = "The running Device Center is older than this dcx and cannot answer \
                         this. Update it, or quit it and try again. Nothing changed.";

/// Exit code: nothing changed.
const NOTHING: u8 = 1;

/// This computer's sound system: what it plays to, and the headset microphones.
pub(crate) struct Sound {
    pub(crate) outputs: Option<Box<dyn Outputs>>,
    pub(crate) mics: Option<Box<dyn Microphones>>,
}

impl Sound {
    /// No sound system: a replay, which is never this computer's.
    pub(crate) fn none() -> Self {
        Self {
            outputs: None,
            mics: None,
        }
    }

    /// This system's sound system, naming devices by the ids `key` gives (the app's, rule D7).
    /// Nothing is asked of the system here.
    pub(crate) fn of_this_system(key: [u8; 32]) -> Self {
        Self {
            outputs: dc_api::desktop::output::for_this_system(dc_api::desktop::mic_ids(key)),
            mics: dc_api::desktop::mic::for_one_command(dc_api::desktop::mic_ids(key)),
        }
    }
}

/// Does what the app's shortcut `action` does. The lines to print once the change is confirmed;
/// a [`Failure`] when nothing changed or nothing was confirmed.
pub(crate) fn press(app: &App, action: Action, sound: &mut Sound) -> Result<Vec<String>, Failure> {
    let output = sound
        .outputs
        .as_mut()
        .map_or(Err(DesktopError::NotOnThisSystem), |o| o.read());
    let devices = devices_now(app, &output);
    app.still_there()?;
    let last = match action {
        Action::Connect => last_connected(app)?,
        Action::NextMode | Action::Mute | Action::Scene1 | Action::Scene2 | Action::Scene3 => None,
    };
    let mics = match action {
        Action::Mute => sound.mics.as_mut().map(|m| m.read()),
        Action::NextMode | Action::Connect | Action::Scene1 | Action::Scene2 | Action::Scene3 => {
            None
        }
    };
    let mic = |id: DeviceId| match &mics {
        Some(Ok(reading)) => reading.headsets.get(&id).map(|h| Mic {
            muted: h.muted,
            ready: true,
        }),
        Some(Err(_)) | None => None,
    };
    let write_pending = |id: DeviceId| {
        devices
            .iter()
            .any(|d| d.id == id && select::write_pending(d))
    };
    let facts = Facts {
        devices: &devices,
        write_pending: &write_pending,
        // Only the app knows of its own connect requests; one waiting shows as connecting.
        link_waiting: &|_| false,
        mic: &mic,
    };
    let decision = press::decide(action, &output, last, &facts);
    let named = |id: DeviceId| {
        devices
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| Failure::new(1, "The device is no longer paired; check `dcx list`."))
    };
    match decision {
        Decision::Write(id, setting) => mode(app, &named(id)?, setting),
        Decision::Mute(id, muted) => mute(&named(id)?, muted, sound),
        // Read just now, so never "not read yet".
        Decision::ReadMic(id) => Err(nothing(Nothing::MicNotChanged(id), &devices)),
        Decision::Link(id, connect) => link(app, &named(id)?, connect),
        Decision::Busy(id) => Err(Failure::new(
            NOTHING,
            format!(
                "{}: a change already waits for its answer. Nothing changed.",
                render::name(&named(id)?)
            ),
        )),
        Decision::Nothing(why) => Err(nothing(why, &devices)),
    }
}

/// The devices to decide over. The running app's are current, as its own key sees them. A
/// manager of this run alone has just started: the headphones sound plays to are waited for until
/// their readings are in (the decision is made from confirmed state only), or, when sound plays
/// to none of them, the links being set up.
fn devices_now(app: &App, output: &Result<Output, DesktopError>) -> Vec<DeviceSnapshot> {
    match &app.manager {
        Devices::Running(_) => app.devices(),
        Devices::Own(_) => {
            let target = match output {
                Ok(Output::Bluetooth(id)) => Some(*id),
                Ok(Output::NotBluetooth | Output::NoDefault) | Err(_) => None,
            };
            let listed = |d: &[DeviceSnapshot]| target.filter(|id| d.iter().any(|s| s.id == *id));
            if listed(&app.devices()).is_some() {
                let (devices, _) = app.wait_for(SETTLE_LIMIT, |d| {
                    d.iter()
                        .filter(|s| Some(s.id) == target)
                        .all(select::settled)
                });
                devices
            } else {
                let (devices, _) = app.wait_for(LIST_LIMIT, |d| {
                    d.iter()
                        .filter(|s| is_audio(s))
                        .all(|s| !setting_up(s.link))
                });
                devices
            }
        }
    }
}

/// The headphones the running app's Connect key uses; none without an app.
fn last_connected(app: &App) -> Result<Option<DeviceId>, Failure> {
    match &app.manager {
        // A manager of this run alone: the app's kept choice is not known here.
        Devices::Own(_) => Ok(None),
        Devices::Running(client) => client
            .last_connected()
            .wait()
            .map_err(|e| unanswered(client, &e)),
    }
}

/// Why the running app gave no answer. An app built before `LastConnected` drops the connection
/// on it, as one that quits does: an app that still answers a new connection then is the older
/// one.
fn unanswered(client: &Client, e: &ApiError) -> Failure {
    // The answer is dropped (`Shutdown`) as the connection ends, a moment before the client
    // marks itself closed.
    let message = if client.closed() || matches!(e, ApiError::Shutdown) {
        if matches!(Client::find(Arc::new(|| {})), Ok(Some(_))) {
            OLDER_APP.to_owned()
        } else {
            "Device Center was closed. Try again. Nothing changed.".to_owned()
        }
    } else {
        format!("Device Center did not say which headphones it used last ({e}). Nothing changed.")
    };
    Failure::new(NOTHING, message)
}

fn nothing(why: Nothing, devices: &[DeviceSnapshot]) -> Failure {
    let name = |id: DeviceId| {
        devices
            .iter()
            .find(|d| d.id == id)
            .map_or_else(|| format!("device {}", id.short()), render::name)
    };
    let message = match why {
        Nothing::NoHeadphones => "No headphones connected. Nothing changed.".to_owned(),
        Nothing::Unclear => "Not sure which headphones: sound does not play to headphones Device \
                             Center knows. Nothing changed."
            .to_owned(),
        Nothing::NoLast => "No headphones to connect. Connect your headphones once in Device \
                            Center, and this command connects them next time while Device Center \
                            is running. Nothing changed."
            .to_owned(),
        Nothing::ModeNotChanged(id) => format!(
            "{}: listening mode not changed. Its listening mode is not known or cannot be changed \
             here. Nothing changed.",
            name(id)
        ),
        Nothing::MicNotChanged(id) => format!(
            "{}: microphone not changed. The sound system does not list its microphone, or did \
             not answer. Nothing changed.",
            name(id)
        ),
    };
    Failure::new(NOTHING, message)
}

/// Asks the headphones for the next listening mode and waits for them to confirm it.
fn mode(app: &App, s: &DeviceSnapshot, setting: Setting) -> Result<Vec<String>, Failure> {
    let answer = app.manager.set(&s.id, setting).wait();
    let still = app
        .device(s.id)
        .as_ref()
        .and_then(press::listening)
        .map(|state| state.shown().mode);
    mode_outcome(s, answer, still)
}

/// How a change of the listening mode ended: confirmed, with the mode the headphones report now
/// (`still`), or not.
fn mode_outcome(
    s: &DeviceSnapshot,
    answer: Result<WriteOutcome, ApiError>,
    still: Option<ListeningMode>,
) -> Result<Vec<String>, Failure> {
    match (answer, still) {
        (Ok(WriteOutcome::Confirmed), Some(mode)) => Ok(vec![format!(
            "{}: {}. Confirmed by the headphones.",
            render::name(s),
            render::mode(mode)
        )]),
        (
            Ok(WriteOutcome::Confirmed | WriteOutcome::NotStored | WriteOutcome::NotConfirmed),
            still,
        ) => Err(mode_failed(s, still)),
        (Err(e), _) => Err(Failure::new(1, api_error(s, &e))),
    }
}

fn mode_failed(s: &DeviceSnapshot, still: Option<ListeningMode>) -> Failure {
    let still = still.map_or_else(
        || "Its listening mode is not known now.".to_owned(),
        |m| format!("Still on {}.", render::mode(m)),
    );
    Failure::new(
        NOT_CONFIRMED,
        format!("{} did not confirm the change. {still}", render::name(s)),
    )
}

/// Asks the sound system to mute or unmute the headset and checks that it reads back.
fn mute(s: &DeviceSnapshot, muted: bool, sound: &mut Sound) -> Result<Vec<String>, Failure> {
    let reads_back = |r: &MicReading| r.headsets.get(&s.id).is_some_and(|h| h.muted == muted);
    let confirmed = sound
        .mics
        .as_mut()
        .map(|m| m.set_mute(s.id, muted))
        .is_some_and(|r| r.as_ref().is_ok_and(reads_back));
    let name = render::name(s);
    if confirmed {
        let state = if muted { "muted" } else { "on" };
        Ok(vec![format!(
            "{name}: microphone {state}. Confirmed by the sound system."
        )])
    } else {
        let still = if muted { "on" } else { "muted" };
        Err(Failure::new(
            NOT_CONFIRMED,
            format!(
                "The sound system did not confirm the change. The microphone of {name} is still \
                 {still}."
            ),
        ))
    }
}

/// Asks the OS to connect or disconnect the headphones and waits for it to report the change.
fn link(app: &App, s: &DeviceSnapshot, connect: bool) -> Result<Vec<String>, Failure> {
    let (ticket, done, doing) = if connect {
        (app.manager.connect(&s.id), "connected", "connect")
    } else {
        (app.manager.disconnect(&s.id), "disconnected", "disconnect")
    };
    let name = render::name(s);
    match ticket.wait() {
        Ok(LinkChange::Changed) => Ok(vec![format!("{name} {done}. Confirmed by the system.")]),
        Ok(LinkChange::Already) => Err(Failure::new(
            NOTHING,
            format!("{name} was already {done}. Nothing changed."),
        )),
        Err(ApiError::LinkNotConfirmed { .. }) => Err(Failure::new(
            NOT_CONFIRMED,
            format!("{name} did not {doing}. The system did not confirm it. Nothing changed."),
        )),
        Err(e) => Err(Failure::new(1, api_error(s, &e))),
    }
}

#[cfg(test)]
mod tests;
