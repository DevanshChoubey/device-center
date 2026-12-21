//! Stops earbuds that ring (find my earbuds) before the app drops their link itself.
//!
//! The session sends a stop when it closes, but a disconnect or an unpair asked for here goes to the
//! OS, which takes the link from under it. So the session is asked to stop them first.

use std::time::Duration;

use dc_core::DeviceId;
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::{Shared, session_of};
use crate::galaxy_snapshot::FindSound;
use crate::oppo::FindAction;
use crate::session::SessionCommand;
use crate::{DeviceSnapshot, GalaxySetting, Setting};

/// How long a disconnect waits for the earbuds to say they stopped (as a closing session does).
const WAIT: Duration = Duration::from_secs(1);

fn sound_of(s: &DeviceSnapshot) -> FindSound {
    s.galaxy.as_ref().map(|g| g.find).unwrap_or_default()
}

/// Sends one stop if the device may ring and none was sent, and waits up to [`WAIT`] for the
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
    let sound = sound_of(&state.borrow());
    match sound {
        FindSound::Quiet | FindSound::StopNotConfirmed { .. } => return,
        FindSound::Stopping { .. } => {}
        FindSound::Sent { .. } | FindSound::LinkEnded { .. } => {
            // The answer is read from the snapshot.
            let (reply, _) = oneshot::channel();
            let stop = Setting::Galaxy(GalaxySetting::Find(FindAction::Stop));
            if sender.try_send(SessionCommand::Set(stop, reply)).is_err() {
                return;
            }
        }
    }
    let settled = state.wait_for(|s| match sound_of(s) {
        FindSound::Quiet | FindSound::StopNotConfirmed { .. } => true,
        FindSound::Sent { .. } | FindSound::Stopping { .. } | FindSound::LinkEnded { .. } => false,
    });
    let _ = timeout(WAIT, settled).await;
}
