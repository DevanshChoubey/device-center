// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsSocket.js,
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds session. Task 7 fills this in; until then a session ends at once.

use dc_core::Clock;
use dc_protocol::pixel::models::PixelModel;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};

use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::DeviceSnapshot;

/// Drives one Pixel Buds device over `link` until the link closes.
pub(crate) async fn run_pixel(
    _link: Link,
    _model: &'static PixelModel,
    _clock: Clock,
    _state: watch::Sender<DeviceSnapshot>,
    _commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    SessionEnd { initialised: false }
}
