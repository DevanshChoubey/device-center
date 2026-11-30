//! The OPPO-family session. Until the session reads the earbuds (the next task), a connected
//! device shows every reading as not read yet and refuses writes.

use dc_core::{Clock, ReadError};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};

use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::oppo::oppo_unreadable;
use crate::{ApiError, DeviceSnapshot};

/// Why a write is refused while no session reads the earbuds.
const NOT_READ: &str = "OPPO-family earbuds are not read by this build yet";

/// Drives one OPPO-family device over `link` until [`SessionCommand::Close`] arrives or every
/// command sender is dropped.
pub(crate) async fn run_oppo(
    link: Link,
    _clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    mut commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let _link = link;
    state.send_modify(|s| oppo_unreadable(s, &ReadError::NotReadYet));
    while let Some(command) = commands.recv().await {
        match command {
            SessionCommand::Set(_, answer) => {
                let _ = answer.send(Err(ApiError::NotSupported { reason: NOT_READ }));
            }
            SessionCommand::Refresh => {}
            SessionCommand::Close => break,
        }
    }
    SessionEnd { initialised: false }
}
