//! Pausing and resuming the media players of this computer, for "pause when an earbud comes out".
//!
//! - Linux: MPRIS players on the session bus (`org.mpris.MediaPlayer2.*`).
//! - Windows: the system media sessions (`GlobalSystemMediaTransportControlsSessionManager`).
//! - macOS: none. The system offers no public way for an app to pause other apps' players, and
//!   the app uses no private framework and fakes no media keys, so the part is "not on this
//!   system" there.
//!
//! A player is named by a [`PlayerToken`] the backend makes up: never its bus name or app id,
//! which can say what is playing, so a token can be logged and debug-printed. A pause is read
//! back: a player counts as paused only once it says it is.
//!
//! Whether someone used a paused player since is decided by [`Touched`], from what the players
//! report, on every system the same way. A player that cannot be watched is never resumed.

use std::collections::BTreeSet;

use crate::DesktopError;

#[cfg(windows)]
mod media_session;
#[cfg(target_os = "linux")]
mod mpris;

#[cfg(windows)]
pub use media_session::MediaSessions;
#[cfg(target_os = "linux")]
pub use mpris::Mpris;

/// A player, as the backend numbers it. The same player keeps its token while it runs; a player
/// that quits and starts again is a new one, so it is not resumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerToken(u64);

impl PlayerToken {
    /// The token with this number.
    #[must_use]
    pub fn from_number(number: u64) -> Self {
        Self(number)
    }

    /// The token's number.
    #[must_use]
    pub fn number(self) -> u64 {
        self.0
    }
}

/// What a player says it is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayStatus {
    /// Playing.
    Playing,
    /// Paused.
    Paused,
    /// Stopped.
    Stopped,
    /// Anything else (opening, changing, closed, a value we do not know).
    Other,
}

/// How a pause went.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PauseReport {
    /// The players that were playing and now say they are paused.
    pub paused: Vec<PlayerToken>,
    /// How many players were playing and did not say they paused in time (or refused).
    pub still_playing: usize,
}

/// How a resume went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResumeReport {
    /// How many players play again.
    pub resumed: usize,
    /// How many were not played: gone, no longer paused, or they refused.
    pub skipped: usize,
}

/// Something a player reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observation {
    /// It says it is doing this now.
    Status(PlayerToken, PlayStatus),
    /// It quit.
    Gone(PlayerToken),
}

/// What the players reported since the last look.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Observations {
    /// Oldest first.
    pub seen: Vec<Observation>,
    /// Some reports were lost (a queue was full): anything may have happened.
    pub lost: bool,
}

/// The players of this computer. Blocking, with bounded waits: call it from the desktop thread.
pub trait Players: Send {
    /// Whether players can be paused here at all.
    ///
    /// # Errors
    /// Why not, such as no session bus or no media session service.
    fn probe(&self) -> Result<(), DesktopError>;

    /// Pauses every player that is playing and reads each one back.
    ///
    /// # Errors
    /// When the players could not be listed at all.
    fn pause_playing(&mut self) -> Result<PauseReport, DesktopError>;

    /// Plays `players` again, each only if it still says it is paused.
    ///
    /// # Errors
    /// When the players could not be reached at all.
    fn resume(&mut self, players: &[PlayerToken]) -> Result<ResumeReport, DesktopError>;

    /// What the players reported since the last call. Never blocks.
    fn observe(&mut self) -> Observations;
}

/// The players a pause is waiting on, and whether anyone used them since (what decides a resume).
///
/// After a confirmed pause a player's own "paused" (the echo of that pause) changes nothing; any
/// other status, or the player quitting, means someone used it, so it is not resumed. When
/// reports were lost, every player is taken as used: resuming music someone paused themselves is
/// worse than not resuming it.
#[derive(Debug, Default)]
pub struct Touched {
    watched: BTreeSet<PlayerToken>,
}

impl Touched {
    /// Starts watching players that were just paused (and read back as paused).
    pub fn paused(&mut self, players: &[PlayerToken]) {
        self.watched.extend(players.iter().copied());
    }

    /// Stops watching players that were resumed or given up.
    pub fn forget(&mut self, players: &[PlayerToken]) {
        for player in players {
            self.watched.remove(player);
        }
    }

    /// Whether any player is watched (so the desktop thread looks for reports).
    #[must_use]
    pub fn watching(&self) -> bool {
        !self.watched.is_empty()
    }

    /// Whether `player` is watched: paused for the app, and not used since.
    #[must_use]
    pub fn is_watched(&self, player: PlayerToken) -> bool {
        self.watched.contains(&player)
    }

    /// The watched players these reports show were used, oldest first. They are no longer
    /// watched.
    pub fn observe(&mut self, observations: &Observations) -> Vec<PlayerToken> {
        if observations.lost {
            return std::mem::take(&mut self.watched).into_iter().collect();
        }
        let mut used = Vec::new();
        for observation in &observations.seen {
            let player = match *observation {
                Observation::Status(_, PlayStatus::Paused) => continue,
                Observation::Status(
                    player,
                    PlayStatus::Playing | PlayStatus::Stopped | PlayStatus::Other,
                )
                | Observation::Gone(player) => player,
            };
            if self.watched.remove(&player) {
                used.push(player);
            }
        }
        used
    }
}

/// This system's players backend, or `None` where there is none (macOS). Connecting may take a
/// moment: call it on the desktop thread. Never call it from a test: it reaches the real players
/// of the machine.
#[cfg(target_os = "linux")]
#[must_use]
pub fn for_this_system() -> Option<Box<dyn Players>> {
    Some(match Mpris::connect() {
        Ok(players) => Box::new(players),
        Err(error) => Box::new(Unavailable(error)),
    })
}

/// This system's players backend (see the Linux one).
#[cfg(windows)]
#[must_use]
pub fn for_this_system() -> Option<Box<dyn Players>> {
    Some(Box::new(MediaSessions::new()))
}

/// macOS: no public way to pause other apps' players (see the module).
#[cfg(not(any(target_os = "linux", windows)))]
#[must_use]
pub fn for_this_system() -> Option<Box<dyn Players>> {
    None
}

/// Players that cannot be reached (no session bus): every call says why.
#[cfg(target_os = "linux")]
struct Unavailable(DesktopError);

#[cfg(target_os = "linux")]
impl Players for Unavailable {
    fn probe(&self) -> Result<(), DesktopError> {
        Err(self.0.clone())
    }

    fn pause_playing(&mut self) -> Result<PauseReport, DesktopError> {
        Err(self.0.clone())
    }

    fn resume(&mut self, _: &[PlayerToken]) -> Result<ResumeReport, DesktopError> {
        Err(self.0.clone())
    }

    fn observe(&mut self) -> Observations {
        Observations::default()
    }
}

/// Polls `status` until it is not `Playing`, at most `tries` times `every` apart: a player takes a
/// moment to report a pause. Returns the last status read, `None` when it could not be read.
#[cfg(any(target_os = "linux", windows))]
fn read_back(
    tries: u32,
    every: std::time::Duration,
    mut status: impl FnMut() -> Option<PlayStatus>,
) -> Option<PlayStatus> {
    let mut last = None;
    for attempt in 0..tries {
        if attempt > 0 {
            std::thread::sleep(every);
        }
        last = status();
        match last {
            Some(PlayStatus::Paused | PlayStatus::Stopped | PlayStatus::Other) => return last,
            Some(PlayStatus::Playing) | None => {}
        }
    }
    last
}

#[cfg(test)]
mod tests;
