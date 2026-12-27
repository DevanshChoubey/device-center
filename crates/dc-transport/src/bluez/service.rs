//! Whether the Bluetooth service is there at all.
//!
//! `bluer` hears of objects that come, go and change, and of nothing else (derived-doc: bluer 0.17.4 `src/session.rs`
//! `handle_connection`). A service that crashes says nothing of its objects, and a bus that ends says nothing at all: every device
//! would stay as it was last. So the name of the service is followed here, on a connection of its own, which also tells when the bus
//! itself is gone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bluer::Session;
use dbus::Message;
use dbus::channel::MatchingReceiver as _;
use dbus::message::MatchRule;
use dbus::nonblock::SyncConnection;
use dbus_tokio::connection;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::TransportError;

const BLUEZ: &str = "org.bluez";
/// The name of the service has another owner, or none.
const RULE: &str = "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',\
                    arg0='org.bluez'";

/// What the backend talks with, renewed when the bus went away; shared by clones.
#[derive(Clone)]
pub(super) struct Service {
    session: Arc<Mutex<Session>>,
    /// It was seen to go away, and is not back.
    gone: Arc<AtomicBool>,
}

impl Service {
    pub(super) fn new(session: Session) -> Self {
        Self {
            session: Arc::new(Mutex::new(session)),
            gone: Arc::default(),
        }
    }

    /// The session to ask the service with, which is not to be kept.
    ///
    /// # Errors
    /// [`TransportError::ServiceGone`] while it is known to be gone. Then it is asked nothing: a call would have the system start
    /// it again, though the person may have stopped it.
    pub(super) fn asked(&self) -> Result<Session, TransportError> {
        if self.is_gone() {
            return Err(TransportError::ServiceGone);
        }
        Ok(self.session())
    }

    /// The session to use now. Not to be kept.
    pub(super) fn session(&self) -> Session {
        let session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        session.clone()
    }

    fn renew(&self, new: Session) {
        *self.session.lock().unwrap_or_else(PoisonError::into_inner) = new;
    }

    /// Whether it went away.
    pub(super) fn is_gone(&self) -> bool {
        self.gone.load(Ordering::Acquire)
    }

    pub(super) fn is(&self, gone: bool) {
        self.gone.store(gone, Ordering::Release);
    }

    /// Connects to the bus again, trying `every` so often.
    pub(super) async fn connect_again(&self, every: Duration) {
        loop {
            if let Ok(new) = Session::new().await {
                self.renew(new);
                return;
            }
            tokio::time::sleep(every).await;
        }
    }
}

/// What became of the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Word {
    /// It ended.
    Gone,
    /// It started.
    There,
    /// The bus ended, and with it every connection to it.
    NoBus,
}

/// Follows the service, until it is dropped.
pub(super) struct Follower {
    /// Its connection closes with the last of these.
    _bus: Arc<SyncConnection>,
    ends: JoinHandle<connection::IOResourceError>,
    said: mpsc::UnboundedReceiver<Word>,
}

impl Drop for Follower {
    fn drop(&mut self) {
        self.ends.abort();
    }
}

impl Follower {
    /// `None` when the bus does not take it. Then all is as if the service never went away.
    pub(super) async fn start() -> Option<Self> {
        let connected = tokio::task::spawn_blocking(connection::new_system_sync);
        let (resource, bus) = connected.await.ok()?.ok()?;
        let ends = tokio::spawn(resource);
        let (tell, said) = mpsc::unbounded_channel();
        let rule = MatchRule::new_signal("org.freedesktop.DBus", "NameOwnerChanged");
        bus.start_receive(
            rule,
            Box::new(move |message, _| word(&message).is_none_or(|word| tell.send(word).is_ok())),
        );
        let this = Self {
            _bus: Arc::clone(&bus),
            ends,
            said,
        };
        bus.add_match_no_cb(RULE).await.ok()?;
        Some(this)
    }

    /// The next thing that happens to it.
    pub(super) async fn next(&mut self) -> Word {
        tokio::select! {
            biased;
            Some(word) = self.said.recv() => word,
            _ = &mut self.ends => Word::NoBus,
        }
    }
}

fn word(message: &Message) -> Option<Word> {
    let (name, _old, new) = message.read3::<&str, &str, &str>().ok()?;
    (name == BLUEZ).then_some(if new.is_empty() {
        Word::Gone
    } else {
        Word::There
    })
}
