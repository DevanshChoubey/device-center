//! Stops earbuds that ring (find my earbuds) before the app drops their link itself.
//!
//! The session sends a stop when it closes, but a disconnect or an unpair asked for here goes to the
//! OS, which takes the link from under it. So the session is asked to stop them first.

use std::time::Duration;

use dc_core::DeviceId;
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::{Shared, session_of};
use crate::find_sound::FindSound;
use crate::oppo::{FindAction, OppoSetting};
use crate::session::SessionCommand;
use crate::{DeviceSnapshot, GalaxySetting, Setting};

/// How long a disconnect waits for the earbuds to say they stopped (as a closing session does).
const WAIT: Duration = Duration::from_secs(1);

/// What stops the sound of this device; `None` for a brand this app does not ring.
fn stop_of(s: &DeviceSnapshot) -> Option<Setting> {
    if s.galaxy.is_some() {
        return Some(Setting::Galaxy(GalaxySetting::Find(FindAction::Stop)));
    }
    s.oppo
        .as_ref()
        .map(|_| Setting::Oppo(OppoSetting::Find(FindAction::Stop)))
}

/// Sends one stop if the device may ring and none is on its way, and waits up to [`WAIT`] for the
/// earbuds to say they stopped. The disconnect goes on whatever comes of it.
pub(super) async fn stop(shared: &Shared, id: &DeviceId) {
    let (sender, mut state) = {
        let devices = shared.devices();
        let entry = devices.get(id);
        let Ok(sender) = session_of(entry) else {
            return;
        };
        let Some(entry) = entry else { return };
        (sender.clone(), entry.state.subscribe())
    };
    let (sound, hidden, stop) = {
        let s = state.borrow();
        (s.find_sound(), s.find_answers.hidden(), stop_of(&s))
    };
    let answered = async {
        match sound {
            FindSound::Quiet if hidden.is_none() => {}
            FindSound::Stopping { .. } => {
                let _ = state
                    .wait_for(|s| !matches!(s.find_sound(), FindSound::Stopping { .. }))
                    .await;
            }
            FindSound::Starting { .. }
            | FindSound::Accepted { .. }
            | FindSound::Sent { .. }
            // Given up, and this is the last chance: one more. `Quiet` here is a sound that is only
            // hidden, because both went back in the case.
            | FindSound::Quiet
            | FindSound::StopNotConfirmed { .. }
            | FindSound::LinkEnded { .. } => {
                let Some(stop) = stop else { return };
                let (reply, answer) = oneshot::channel();
                if sender.try_send(SessionCommand::Set(stop, reply)).is_ok() {
                    // Any answer ends the wait; the session has put it in the snapshot.
                    let _ = answer.await;
                }
            }
        }
    };
    let _ = timeout(WAIT, answered).await;
}
