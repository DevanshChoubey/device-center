//! MPRIS players on the session bus (Linux).
//!
//! A player is reached by its unique bus name (`:1.42`), so a player that quits and starts again
//! is a new one. What players report is read from `PropertiesChanged` of their `PlaybackStatus`,
//! and a player quitting from `NameOwnerChanged`, on a watcher started at the first pause. Bus
//! names never leave this file: not in logs, not in errors.

use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::Duration;

use zbus::OwnedVariant;
use zbus::message::Type;

use super::{
    Observation, Observations, PauseReport, PlayStatus, PlayerToken, Players, ResumeReport,
    read_back,
};
use crate::DesktopError;
use crate::bus::{Connection, Signals, Which};

/// The well-known names of MPRIS players start with this.
const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
/// A call to a player that hangs gives up after this.
const TIMEOUT: Duration = Duration::from_secs(2);
/// A pause is read back this many times, this far apart, before the player is taken as still
/// playing.
const READ_BACK_TRIES: u32 = 10;
const READ_BACK_EVERY: Duration = Duration::from_millis(100);
/// Reports that may wait for the desktop thread; more are lost (and counted as such).
const QUEUE: NonZeroUsize = NonZeroUsize::new(64).unwrap();

/// The players of the session bus. Blocking, with every call bounded by `TIMEOUT` (2 s).
pub struct Mpris {
    bus: Connection,
    /// Unique bus name to token, for the players seen so far.
    tokens: BTreeMap<String, PlayerToken>,
    next: u64,
    watch: Option<Watch>,
}

/// A raw report from the watcher: a unique bus name and its status (`None`: it quit).
struct Raw {
    name: String,
    status: Option<PlayStatus>,
}

struct Watch {
    reports: Receiver<Raw>,
    lost: Arc<AtomicBool>,
}

impl Mpris {
    /// Connects to the session bus.
    ///
    /// # Errors
    /// [`DesktopError::NoBus`] when there is none.
    pub fn connect() -> Result<Self, DesktopError> {
        Ok(Self {
            bus: session()?,
            tokens: BTreeMap::new(),
            next: 0,
            watch: None,
        })
    }

    /// Connects again after the bus went away. The players of before are forgotten: on another bus their names are others'.
    fn renew(
        &mut self,
        open: impl FnOnce() -> Result<Connection, DesktopError>,
    ) -> Result<(), DesktopError> {
        if self.bus.has_ended() {
            self.bus = open()?;
            self.tokens.clear();
            self.watch = None;
        }
        Ok(())
    }

    fn token(&mut self, name: &str) -> PlayerToken {
        if let Some(token) = self.tokens.get(name) {
            return *token;
        }
        self.next = self.next.saturating_add(1);
        let token = PlayerToken(self.next);
        self.tokens.insert(name.to_owned(), token);
        token
    }

    fn name_of(&self, token: PlayerToken) -> Option<&str> {
        self.tokens
            .iter()
            .find(|(_, t)| **t == token)
            .map(|(name, _)| name.as_str())
    }

    /// The unique names of the players on the bus, each once.
    fn players(&self) -> Result<Vec<String>, DesktopError> {
        let names: Vec<String> = self
            .bus
            .call(DBUS, DBUS_PATH, (DBUS, "ListNames"), &())
            .and_then(|reply| reply.body().deserialize())
            .map_err(|_| DesktopError::Refused("the players could not be listed".to_owned()))?;
        let mut owners: Vec<String> = names
            .iter()
            .filter(|n| n.starts_with(PREFIX))
            .filter_map(|n| {
                self.bus
                    .call(DBUS, DBUS_PATH, (DBUS, "GetNameOwner"), n)
                    .and_then(|reply| reply.body().deserialize::<String>())
                    .ok()
            })
            .collect();
        owners.sort();
        owners.dedup();
        Ok(owners)
    }

    fn status(&self, name: &str) -> Option<PlayStatus> {
        self.bus
            .call(name, PATH, (PROPERTIES, "Get"), &(PLAYER, "PlaybackStatus"))
            .and_then(|reply| reply.body().deserialize::<OwnedVariant>())
            .ok()
            .and_then(|value| String::try_from(value).ok())
            .map(|s| status_of(&s))
    }

    fn call(&self, name: &str, method: &str) -> bool {
        self.bus.call(name, PATH, (PLAYER, method), &()).is_ok()
    }

    /// Starts the watcher, once. A watcher that does not start leaves the players unwatched: the
    /// next look reports reports as lost, so nothing is resumed.
    fn watch(&mut self) {
        if self.watch.is_some() {
            return;
        }
        let (tx, reports) = sync_channel(QUEUE.get());
        let lost = Arc::new(AtomicBool::new(false));
        if start_watcher(&tx, &lost).is_err() {
            lost.store(true, Ordering::Relaxed);
            tracing::warn!("the players could not be watched; nothing paused will be resumed");
        }
        self.watch = Some(Watch { reports, lost });
    }
}

impl Players for Mpris {
    fn probe(&self) -> Result<(), DesktopError> {
        let again = self.bus.has_ended().then(session).transpose()?;
        let bus = again.as_ref().unwrap_or(&self.bus);
        bus.call(DBUS, DBUS_PATH, (DBUS, "GetId"), &())
            .map(drop)
            .map_err(|_| DesktopError::NoService)
    }

    fn pause_playing(&mut self) -> Result<PauseReport, DesktopError> {
        self.renew(session)?;
        // Watch before pausing, so a use right after the pause is not missed.
        self.watch();
        let mut report = PauseReport::default();
        for name in self.players()? {
            if self.status(&name) != Some(PlayStatus::Playing) {
                continue;
            }
            let asked = self.call(&name, "Pause");
            let after = read_back(READ_BACK_TRIES, READ_BACK_EVERY, || self.status(&name));
            match (asked, after) {
                (true, Some(PlayStatus::Paused)) => {
                    let token = self.token(&name);
                    report.paused.push(token);
                }
                // Stopped or changed: no longer playing, but not paused either, so not resumed.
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
        self.renew(session)?;
        let mut report = ResumeReport::default();
        for token in players {
            let played = self.name_of(*token).map(str::to_owned).is_some_and(|name| {
                self.status(&name) == Some(PlayStatus::Paused) && self.call(&name, "Play")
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
        let Some(watch) = &self.watch else {
            return Observations::default();
        };
        let mut raw = Vec::new();
        let mut lost = watch.lost.swap(false, Ordering::Relaxed);
        loop {
            match watch.reports.try_recv() {
                Ok(report) => raw.push(report),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    lost = true;
                    break;
                }
            }
        }
        let seen = raw
            .into_iter()
            .filter_map(|r| {
                let token = *self.tokens.get(&r.name)?;
                Some(match r.status {
                    Some(status) => Observation::Status(token, status),
                    None => Observation::Gone(token),
                })
            })
            .collect();
        Observations { seen, lost }
    }
}

fn session() -> Result<Connection, DesktopError> {
    Connection::open(Which::Session, Some(TIMEOUT)).map_err(|e| DesktopError::NoBus(e.to_string()))
}

/// Starts the two watcher threads, each on its own connection: player statuses, and clients
/// leaving the bus.
fn start_watcher(tx: &SyncSender<Raw>, lost: &Arc<AtomicBool>) -> Result<(), DesktopError> {
    let refused = |_| DesktopError::Refused("the players could not be watched".to_owned());
    let changes = zbus::MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(PROPERTIES)
        .member("PropertiesChanged")
        .path(PATH)
        .arg(0, PLAYER)
        .build()
        .map_err(refused)?;
    let leaving = zbus::MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(DBUS)
        .interface(DBUS)
        .member("NameOwnerChanged")
        .build()
        .map_err(refused)?;
    let bus = session()?;
    let changes = bus.matching(changes, QUEUE).map_err(refused)?;
    let leaving = bus.matching(leaving, QUEUE).map_err(refused)?;
    spawn(changes, tx.clone(), Arc::clone(lost), status_report)?;
    spawn(leaving, tx.clone(), Arc::clone(lost), leaving_report)?;
    Ok(())
}

/// Forwards what `read` makes of each message. A full queue marks reports as lost.
fn spawn(
    messages: Signals<zbus::MessageStream>,
    tx: SyncSender<Raw>,
    lost: Arc<AtomicBool>,
    read: fn(&zbus::Message) -> Option<Raw>,
) -> Result<(), DesktopError> {
    std::thread::Builder::new()
        .name("dc-players".to_owned())
        .spawn(move || {
            for message in messages {
                let Ok(message) = message else {
                    lost.store(true, Ordering::Relaxed);
                    continue;
                };
                let Some(report) = read(&message) else {
                    continue;
                };
                match tx.try_send(report) {
                    Ok(()) => {}
                    Err(TrySendError::Full(_)) => lost.store(true, Ordering::Relaxed),
                    Err(TrySendError::Disconnected(_)) => return,
                }
            }
            // The bus went away: nothing more can be watched.
            lost.store(true, Ordering::Relaxed);
        })
        .map(drop)
        .map_err(|e| DesktopError::Io(e.kind().to_string()))
}

/// A `PropertiesChanged` of a player: its new status, if the status changed.
fn status_report(message: &zbus::Message) -> Option<Raw> {
    let name = message.header().sender()?.to_string();
    let (_, changed, invalidated): (String, HashMap<String, OwnedVariant>, Vec<String>) =
        message.body().deserialize().ok()?;
    let status = status_change(changed.get("PlaybackStatus"), &invalidated)?;
    Some(Raw {
        name,
        status: Some(status),
    })
}

/// The status a `PropertiesChanged` reports: the new value, or [`PlayStatus::Other`] when it was
/// only invalidated (we cannot tell what it is now). `None` when the status is not in it.
fn status_change(changed: Option<&OwnedVariant>, invalidated: &[String]) -> Option<PlayStatus> {
    match changed {
        Some(value) => Some(
            value
                .try_clone()
                .ok()
                .and_then(|v| String::try_from(v).ok())
                .map_or(PlayStatus::Other, |s| status_of(&s)),
        ),
        None => invalidated
            .iter()
            .any(|p| p == "PlaybackStatus")
            .then_some(PlayStatus::Other),
    }
}

/// A `NameOwnerChanged` of a unique name losing its owner: that client left the bus.
fn leaving_report(message: &zbus::Message) -> Option<Raw> {
    let (name, _old, new): (String, String, String) = message.body().deserialize().ok()?;
    left_bus(&name, &new).then_some(Raw { name, status: None })
}

/// Whether `NameOwnerChanged(name, _, new_owner)` says a client left the bus.
fn left_bus(name: &str, new_owner: &str) -> bool {
    name.starts_with(':') && new_owner.is_empty()
}

/// MPRIS `PlaybackStatus` (`Playing`, `Paused`, `Stopped`).
fn status_of(value: &str) -> PlayStatus {
    match value {
        "Playing" => PlayStatus::Playing,
        "Paused" => PlayStatus::Paused,
        "Stopped" => PlayStatus::Stopped,
        _ => PlayStatus::Other,
    }
}

#[cfg(test)]
mod tests {
    use zbus::Str;

    use super::*;

    #[test]
    fn after_the_bus_went_away_no_player_of_before_is_known() {
        let (bus, other) = Connection::pair();
        let mut players = Mpris {
            bus,
            tokens: BTreeMap::new(),
            next: 0,
            watch: None,
        };
        let token = players.token(":1.42");
        players.renew(|| panic!("the bus is there")).unwrap();
        assert_eq!(players.name_of(token), Some(":1.42"));
        other.close();
        players.bus.wait_for_end();
        let (again, _other) = Connection::pair();
        players.renew(move || Ok(again)).unwrap();
        assert!(!players.bus.has_ended());
        assert_eq!(players.name_of(token), None);
        assert!(players.watch.is_none());
        // The same name on the new bus is another player.
        assert_ne!(players.token(":1.42"), token);
    }

    // derived-doc: MPRIS D-Bus Interface Specification v2.2, org.mpris.MediaPlayer2.Player,
    // PlaybackStatus ("Playing", "Paused", "Stopped"),
    // https://specifications.freedesktop.org/mpris-spec/2.2/Player_Interface.html, read
    // 2026-12-05.
    #[test]
    fn the_three_statuses_of_the_spec_and_anything_else() {
        assert_eq!(status_of("Playing"), PlayStatus::Playing);
        assert_eq!(status_of("Paused"), PlayStatus::Paused);
        assert_eq!(status_of("Stopped"), PlayStatus::Stopped);
        assert_eq!(status_of("playing"), PlayStatus::Other);
        assert_eq!(status_of(""), PlayStatus::Other);
    }

    fn text(s: &str) -> OwnedVariant {
        OwnedVariant::from(Str::from(s.to_owned()))
    }

    #[test]
    fn a_change_reports_the_new_status_or_other_when_only_invalidated() {
        assert_eq!(
            status_change(Some(&text("Paused")), &[]),
            Some(PlayStatus::Paused)
        );
        assert_eq!(
            status_change(None, &["PlaybackStatus".to_owned()]),
            Some(PlayStatus::Other)
        );
        // Another property changed (the track, the volume): no report.
        assert_eq!(status_change(None, &["Metadata".to_owned()]), None);
        // A status that is not text is not a status we know.
        assert_eq!(
            status_change(Some(&OwnedVariant::from(4_u32)), &[]),
            Some(PlayStatus::Other)
        );
    }

    // derived-doc: D-Bus Specification, org.freedesktop.DBus.NameOwnerChanged (an empty new owner
    // means the name has no owner now), https://dbus.freedesktop.org/doc/dbus-specification.html,
    // read 2026-12-05.
    #[test]
    fn a_unique_name_with_no_new_owner_left_the_bus() {
        assert!(left_bus(":1.42", ""));
        assert!(!left_bus(":1.42", ":1.42"));
        // A well-known name moving or going is not a client leaving.
        assert!(!left_bus("org.mpris.MediaPlayer2.music", ""));
    }
}
