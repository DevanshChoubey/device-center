//! The system media sessions of Windows (`GlobalSystemMediaTransportControlsSessionManager`,
//! Windows 10 1809 and later), through the safe WinRT projections of the `windows` crate.
//!
//! A session is named by its app's id, which never leaves this file. What a paused session reports
//! comes from its `PlaybackInfoChanged` event. Every wait is bounded: an operation that does not
//! complete in time is taken as failed.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::Duration;

use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    PlaybackInfoChangedEventArgs,
};
use windows_future::IAsyncOperation;

use super::{
    Observation, Observations, PauseReport, PlayStatus, PlayerToken, Players, ResumeReport,
    read_back,
};
use crate::DesktopError;

/// An operation that does not complete in this time is taken as failed.
const TIMEOUT: Duration = Duration::from_secs(2);
/// A pause is read back this many times, this far apart.
const READ_BACK_TRIES: u32 = 10;
const READ_BACK_EVERY: Duration = Duration::from_millis(100);
/// Reports that may wait for the desktop thread; more are lost (and counted as such).
const QUEUE: usize = 64;

/// The media sessions of this user. Blocking, with bounded waits.
pub struct MediaSessions {
    /// App id to token, for the sessions seen so far.
    tokens: BTreeMap<String, PlayerToken>,
    next: u64,
    /// The sessions paused, with their event registration.
    watched: BTreeMap<PlayerToken, (Session, i64)>,
    reports: Receiver<Observation>,
    sender: SyncSender<Observation>,
    lost: Arc<AtomicBool>,
}

impl Default for MediaSessions {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaSessions {
    /// The sessions, reached on each call (nothing is asked of the system here).
    #[must_use]
    pub fn new() -> Self {
        let (sender, reports) = sync_channel(QUEUE);
        Self {
            tokens: BTreeMap::new(),
            next: 0,
            watched: BTreeMap::new(),
            reports,
            sender,
            lost: Arc::new(AtomicBool::new(false)),
        }
    }

    fn token(&mut self, app: &str) -> PlayerToken {
        if let Some(token) = self.tokens.get(app) {
            return *token;
        }
        self.next = self.next.saturating_add(1);
        let token = PlayerToken(self.next);
        self.tokens.insert(app.to_owned(), token);
        token
    }

    /// Watches `session` as `token`: each change of its playback is reported.
    fn watch(&mut self, token: PlayerToken, session: Session) {
        let sender = self.sender.clone();
        let lost = Arc::clone(&self.lost);
        let handler =
            TypedEventHandler::<Session, PlaybackInfoChangedEventArgs>::new(move |session, _| {
                let status = session
                    .as_ref()
                    .and_then(status_now)
                    .unwrap_or(PlayStatus::Other);
                match sender.try_send(Observation::Status(token, status)) {
                    Ok(()) | Err(TrySendError::Disconnected(_)) => {}
                    Err(TrySendError::Full(_)) => lost.store(true, Ordering::Relaxed),
                }
                Ok(())
            });
        match session.PlaybackInfoChanged(&handler) {
            Ok(registration) => {
                self.watched.insert(token, (session, registration));
            }
            // Not watched: it may have been used, so it is taken as used.
            Err(_) => self.lost.store(true, Ordering::Relaxed),
        }
    }

    fn unwatch(&mut self, token: PlayerToken) {
        if let Some((session, registration)) = self.watched.remove(&token) {
            // A failure leaves a handler whose reports are ignored: the token is not watched.
            let _ignored = session.RemovePlaybackInfoChanged(registration);
        }
    }
}

impl Players for MediaSessions {
    fn probe(&self) -> Result<(), DesktopError> {
        manager().map(drop)
    }

    fn pause_playing(&mut self) -> Result<PauseReport, DesktopError> {
        let mut report = PauseReport::default();
        for session in sessions(&manager()?)? {
            if status_now(&session) != Some(PlayStatus::Playing) {
                continue;
            }
            let Ok(app) = session.SourceAppUserModelId().map(|s| s.to_string_lossy()) else {
                report.still_playing = report.still_playing.saturating_add(1);
                continue;
            };
            let asked = session
                .TryPauseAsync()
                .ok()
                .and_then(|op| wait(&op))
                .unwrap_or(false);
            let after = read_back(READ_BACK_TRIES, READ_BACK_EVERY, || status_now(&session));
            match (asked, after) {
                (true, Some(PlayStatus::Paused)) => {
                    let token = self.token(&app);
                    self.watch(token, session);
                    report.paused.push(token);
                }
                (true, Some(PlayStatus::Stopped | PlayStatus::Other)) => {}
                (false, _) | (true, Some(PlayStatus::Playing) | None) => {
                    report.still_playing = report.still_playing.saturating_add(1);
                }
            }
        }
        tracing::debug!(
            paused = report.paused.len(),
            still_playing = report.still_playing,
            "players paused"
        );
        Ok(report)
    }

    fn resume(&mut self, players: &[PlayerToken]) -> Result<ResumeReport, DesktopError> {
        let mut report = ResumeReport::default();
        for token in players {
            let session = self.watched.get(token).map(|(s, _)| s.clone());
            self.unwatch(*token);
            let played = session.is_some_and(|session| {
                status_now(&session) == Some(PlayStatus::Paused)
                    && session
                        .TryPlayAsync()
                        .ok()
                        .and_then(|op| wait(&op))
                        .unwrap_or(false)
            });
            if played {
                report.resumed = report.resumed.saturating_add(1);
            } else {
                report.skipped = report.skipped.saturating_add(1);
            }
        }
        Ok(report)
    }

    fn observe(&mut self) -> Observations {
        let mut seen = Vec::new();
        let mut lost = self.lost.swap(false, Ordering::Relaxed);
        loop {
            match self.reports.try_recv() {
                Ok(observation) => seen.push(observation),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    lost = true;
                    break;
                }
            }
        }
        // A session that was used is not watched any longer.
        for observation in &seen {
            match *observation {
                Observation::Status(_, PlayStatus::Paused) => {}
                Observation::Status(
                    token,
                    PlayStatus::Playing | PlayStatus::Stopped | PlayStatus::Other,
                )
                | Observation::Gone(token) => self.unwatch(token),
            }
        }
        Observations { seen, lost }
    }
}

/// The session manager, or why there is none (an app the system does not let in is an error, not
/// "nothing playing").
fn manager() -> Result<Manager, DesktopError> {
    Manager::RequestAsync()
        .ok()
        .and_then(|op| wait(&op))
        .ok_or_else(|| DesktopError::Refused("the media sessions could not be reached".to_owned()))
}

fn sessions(manager: &Manager) -> Result<Vec<Session>, DesktopError> {
    manager
        .GetSessions()
        .map(|list| list.into_iter().collect())
        .map_err(|_| DesktopError::Refused("the media sessions could not be listed".to_owned()))
}

/// What `session` says it is doing now; `None` when it cannot be read.
fn status_now(session: &Session) -> Option<PlayStatus> {
    session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .ok()
        .map(status_of)
}

/// Waits at most [`TIMEOUT`] for `op`. `None` when it failed or did not complete in time.
fn wait<T>(op: &IAsyncOperation<T>) -> Option<T>
where
    T: windows_core::RuntimeType + Send + 'static,
{
    let (tx, rx) = sync_channel(1);
    op.when(move |result| {
        let _ignored = tx.try_send(result.ok());
    })
    .ok()?;
    rx.recv_timeout(TIMEOUT).ok().flatten()
}

/// `GlobalSystemMediaTransportControlsSessionPlaybackStatus`.
fn status_of(status: Status) -> PlayStatus {
    match status {
        Status::Playing => PlayStatus::Playing,
        Status::Paused => PlayStatus::Paused,
        Status::Stopped => PlayStatus::Stopped,
        _ => PlayStatus::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: GlobalSystemMediaTransportControlsSessionPlaybackStatus (Closed 0, Opened 1,
    // Changing 2, Stopped 3, Playing 4, Paused 5),
    // https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionplaybackstatus,
    // read 2026-12-05.
    #[test]
    fn the_session_statuses() {
        assert_eq!(status_of(Status(4)), PlayStatus::Playing);
        assert_eq!(status_of(Status(5)), PlayStatus::Paused);
        assert_eq!(status_of(Status(3)), PlayStatus::Stopped);
        for other in [0, 1, 2, 9] {
            assert_eq!(status_of(Status(other)), PlayStatus::Other);
        }
    }
}
