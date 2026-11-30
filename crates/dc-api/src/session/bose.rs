//! The Bose session. Task 8 fills it in; until then the link is held open and every reading
//! says it has not been read yet, so nothing is ever shown that the device did not report.

use dc_core::{Clock, LinkState, ReadError};
use dc_protocol::bose::models::BoseModel;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};

use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::DeviceSnapshot;
use crate::bose_snapshot::bose_unreadable;

/// Runs a Bose session over `link` until it ends.
pub(crate) async fn run_bose(
    link: Link,
    model: &'static BoseModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    mut commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let now = clock.now();
    state.send_modify(|s| {
        s.link = LinkState::Connected { since: now };
        bose_unreadable(s, model, &ReadError::NotReadYet);
    });
    let mut rx = link.rx;
    loop {
        tokio::select! {
            chunk = rx.recv() => {
                if chunk.is_none() {
                    break;
                }
            }
            command = commands.recv() => match command {
                Some(SessionCommand::Set(_, reply)) => {
                    let _ = reply.send(Err(crate::ApiError::StateUnknown { feature: "settings" }));
                }
                Some(SessionCommand::Refresh) => {}
                Some(SessionCommand::Close) | None => break,
            },
        }
    }
    SessionEnd { initialised: false }
}
