//! Systems without a watch on the app's place: looks every 30 s, or when woken.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;

const LOOK_AGAIN: Duration = Duration::from_secs(30);

/// Ends a wait. Any number of calls before the next wait count as one.
#[derive(Clone)]
pub(super) struct Wake(SyncSender<()>);

impl Wake {
    pub(super) fn wake(&self) {
        // Full: it is woken already.
        let _ = self.0.try_send(());
    }
}

pub(super) struct Watch(Receiver<()>);

#[expect(
    clippy::unnecessary_wraps,
    clippy::unused_self,
    reason = "the shape of the Linux watch"
)]
impl Watch {
    pub(super) fn new(_base: Option<PathBuf>) -> io::Result<(Wake, Self)> {
        let (wake, woken) = sync_channel(1);
        Ok((Wake(wake), Self(woken)))
    }

    pub(super) fn arm(&self) {}

    pub(super) fn wait(&mut self, limit: Option<Duration>) {
        let _ = self
            .0
            .recv_timeout(limit.unwrap_or(LOOK_AGAIN).min(LOOK_AGAIN));
    }
}
