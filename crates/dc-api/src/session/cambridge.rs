// Derived from BudsLink cambridgeBuds/cambridgeBudsSocket.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Cambridge Audio session. This is a stub until the init and read paths land: it ends at once
//! and every reading says the device did not reply.

use dc_core::{Clock, LinkState, ReadError};
use dc_protocol::cambridge::models::CambridgeModel;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};

use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::DeviceSnapshot;
use crate::cambridge_snapshot::cambridge_unreadable;

/// Runs the session over `link` until it ends.
pub(crate) async fn run_cambridge(
    link: Link,
    model: &'static CambridgeModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let now = clock.now();
    state.send_modify(|s| {
        s.link = LinkState::Connected { since: now };
        cambridge_unreadable(s, model, &ReadError::NoReply);
    });
    drop((link, commands));
    SessionEnd { initialised: false }
}
