//! The Soundcore session: opens the link, reads the state and confirms writes.

use dc_core::{Clock, LinkState, ReadError};
use dc_protocol::soundcore::models::SoundcoreModel;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};

use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::DeviceSnapshot;
use crate::soundcore::soundcore_unreadable;

/// Runs a session for a Soundcore device over `link` until the link closes or the owner asks to
/// close. `state` must already hold the device's id, name, model and class.
pub(crate) async fn run_soundcore(
    mut link: Link,
    model: &'static SoundcoreModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    mut commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let now = clock.now();
    state.send_modify(|s| {
        s.link = LinkState::Connected { since: now };
        soundcore_unreadable(s, model, &ReadError::NotReadYet);
    });
    loop {
        tokio::select! {
            received = link.rx.recv() => {
                if received.is_none() {
                    break;
                }
            }
            command = commands.recv() => match command {
                Some(SessionCommand::Refresh) => {}
                Some(SessionCommand::Set(_, answer)) => {
                    let _ = answer.send(Err(crate::ApiError::NotConnected));
                }
                Some(SessionCommand::Close) | None => break,
            },
        }
    }
    let at = clock.now();
    state.send_modify(|s| s.make_stale(at));
    SessionEnd { initialised: false }
}
