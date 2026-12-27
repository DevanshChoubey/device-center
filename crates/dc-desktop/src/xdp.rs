//! What the portals of a Linux desktop have in common (`xdg-desktop-portal`): one connection that names this app, sessions,
//! and requests that the desktop answers through a `Response` signal, some only after the person decided in its window.
//!
//! Read at <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html>, 2026-12-06, and in
//! `flatpak/xdg-desktop-portal` 1.21.1, `data/org.freedesktop.portal.RemoteDesktop.xml`, 2026-12-25.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use zbus::export::futures_core::Stream;
use zbus::{OwnedObjectPath, OwnedVariant, Variant};

use crate::DesktopError;
use crate::bus::{Connection, Proxy, Which, error_name};
use crate::typing::Stop;

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const REQUEST: &str = "org.freedesktop.portal.Request";
const SESSION: &str = "org.freedesktop.portal.Session";
const REGISTRY: &str = "org.freedesktop.host.portal.Registry";
/// The app's id: its desktop file's name (packaging/linux/device-center.desktop).
pub(crate) const APP_ID: &str = "device-center";
/// A call (not the person's choice in the desktop's window) that hangs gives up after this.
const TIMEOUT: Duration = Duration::from_secs(5);
/// How often a wait that can end looks for the answer.
const LOOK: Duration = Duration::from_millis(5);

/// The options and results of a portal call.
pub(crate) type Options<'a> = HashMap<&'a str, Variant<'a>>;
pub(crate) type Results = HashMap<String, OwnedVariant>;

/// Why a portal did not do it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fault {
    /// There is no portal, or it does not have this.
    NotOffered,
    /// The portal only serves apps that are installed: it found no desktop file of this one.
    NotInstalled,
    /// The person closed the desktop's window, or said no.
    Dismissed,
    /// Nobody answered in time, or nobody waits for it any more.
    GaveUp,
    /// Something else.
    Desktop(DesktopError),
}

/// How long to wait for what the person does in the desktop's window.
pub(crate) enum Patience {
    /// As long as they take: they were told to look at it.
    Endless,
    /// Until this time, or until it is to stop: nobody expects the window.
    Until(Instant, Stop),
}

impl Patience {
    pub(crate) fn until(end: Instant, stop: Stop) -> Self {
        Self::Until(end, stop)
    }

    /// The next of `items`; `None` when no more will come.
    fn next<S: Stream>(&self, mut items: Pin<&mut S>) -> Result<Option<S::Item>, Fault> {
        let next = |context: &mut Context<'_>| items.as_mut().poll_next(context);
        let (end, stop) = match self {
            Self::Endless => return Ok(zbus::block_on(std::future::poll_fn(next))),
            Self::Until(end, stop) => (*end, stop),
        };
        let mut next = next;
        loop {
            // The connection has a thread of its own, so what comes is there at the next look.
            if let Poll::Ready(item) = next(&mut Context::from_waker(Waker::noop())) {
                return Ok(item);
            }
            if stop.is_asked() || Instant::now() >= end {
                return Err(Fault::GaveUp);
            }
            std::thread::sleep(LOOK);
        }
    }
}

/// A connection to the portals.
pub(crate) struct Portals {
    bus: Connection,
    /// Whether the portal took the app's id. It can tell the app again after a restart only then.
    pub(crate) registered: bool,
}

impl Portals {
    /// Connects, and tells the portal which app this is, before any other call.
    pub(crate) fn connect() -> Result<Self, Fault> {
        let bus = Connection::open(Which::Session, Some(TIMEOUT))
            .map_err(|e| Fault::Desktop(DesktopError::NoBus(e.to_string())))?;
        let registered = bus
            .call(
                DESTINATION,
                PATH,
                (REGISTRY, "Register"),
                &(APP_ID, Options::new()),
            )
            .is_ok();
        Ok(Self { bus, registered })
    }

    /// The portal `interface`.
    pub(crate) fn portal(&self, interface: &'static str) -> Result<Proxy, Fault> {
        self.at(PATH.to_owned(), interface)
    }

    fn at(&self, path: String, interface: &'static str) -> Result<Proxy, Fault> {
        Proxy::new(&self.bus, DESTINATION, path, interface).map_err(|e| fault_of(&e))
    }

    /// Which version of `interface` there is.
    pub(crate) fn version(&self, interface: &'static str) -> Result<u32, Fault> {
        let version = self.portal(interface)?.number("version");
        version.map_err(|_| Fault::NotOffered)
    }

    /// Makes a call through `call`, given the request's options, and waits for its answer, as long as the person takes.
    pub(crate) fn request(
        &self,
        what: &str,
        call: impl FnOnce(Options<'static>) -> zbus::Result<()>,
    ) -> Result<Results, Fault> {
        self.request_for(&Patience::Endless, what, call)
    }

    /// The same, with this `patience`. The signal is listened for before the call, on the path the token names, so it cannot be
    /// missed. When it gives up, the desktop is told, and closes its window.
    pub(crate) fn request_for(
        &self,
        patience: &Patience,
        what: &str,
        call: impl FnOnce(Options<'static>) -> zbus::Result<()>,
    ) -> Result<Results, Fault> {
        let token = token();
        let name = self.bus.unique_name();
        let sender = name
            .map(|n| n.trim_start_matches(':').replace('.', "_"))
            .ok_or_else(|| Fault::Desktop(DesktopError::NoBus("no name on the bus".to_owned())))?;
        let request = self.at(format!("{PATH}/request/{sender}/{token}"), REQUEST)?;
        let mut responses = request.signal("Response").map_err(|e| fault_of(&e))?;
        call(Options::from([("handle_token", Variant::from(token))])).map_err(|e| fault_of(&e))?;
        let refused = |why: String| Fault::Desktop(DesktopError::Refused(format!("{what}: {why}")));
        let answered = patience.next(responses.stream()).inspect_err(|_| {
            // The answer to this does not matter: the connection ends soon.
            let _closed = request.call_method("Close", &());
        })?;
        let message = answered.ok_or_else(|| refused("no answer".to_owned()))?;
        let (code, results) = message
            .body()
            .deserialize::<(u32, Results)>()
            .map_err(|e| refused(e.to_string()))?;
        answer(what, code).map(|()| results)
    }

    /// A new session of the portal `interface`.
    pub(crate) fn session(
        &self,
        interface: &'static str,
        patience: &Patience,
    ) -> Result<OwnedObjectPath, Fault> {
        let portal = self.portal(interface)?;
        let results = self.request_for(patience, "CreateSession", |mut options| {
            options.insert("session_handle_token", Variant::from(token()));
            portal.call_method("CreateSession", &(options,)).map(drop)
        })?;
        let handle = results.get("session_handle").and_then(session_handle);
        let none = || DesktopError::Refused("no session from the portal".to_owned());
        handle.ok_or_else(|| Fault::Desktop(none()))
    }

    /// Ends the connection when the portal ends: all it kept for this app is gone then, and it does not say so.
    pub(crate) fn end_with_the_portal(&self) -> zbus::Result<()> {
        self.bus.end_with(DESTINATION)
    }

    /// The connection, for a call to another program of the desktop.
    pub(crate) fn bus(&self) -> &Connection {
        &self.bus
    }

    /// Ends a session: what it was given is given back.
    pub(crate) fn close(&self, session: &OwnedObjectPath) {
        let closed = self.at(session.to_string(), SESSION).map(|s| {
            let answer = s.call_method("Close", &());
            answer.map(drop)
        });
        if !matches!(closed, Ok(Ok(()))) {
            tracing::debug!("a portal session was not closed; it ends with the connection");
        }
    }
}

/// What an error of a portal call means.
pub(crate) fn fault_of(error: &zbus::Error) -> Fault {
    if let Some(name) = error_name(error) {
        match name.as_str() {
            "org.freedesktop.DBus.Error.ServiceUnknown"
            | "org.freedesktop.DBus.Error.NameHasNoOwner"
            | "org.freedesktop.DBus.Error.UnknownInterface"
            | "org.freedesktop.DBus.Error.UnknownMethod" => return Fault::NotOffered,
            // observed: xdg-desktop-portal 1.21.1 (Ubuntu 26.10), 2026-12-25: "An app id is required".
            "org.freedesktop.portal.Error.NotAllowed" => return Fault::NotInstalled,
            _ => {}
        }
    }
    Fault::Desktop(DesktopError::Refused(error.to_string()))
}

/// A fresh token for a request or session path.
fn token() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("dc{}_{next}", std::process::id())
}

/// The meaning of a `Response` code.
fn answer(what: &str, code: u32) -> Result<(), Fault> {
    match code {
        0 => Ok(()),
        1 => Err(Fault::Dismissed),
        other => Err(Fault::Desktop(DesktopError::Refused(format!(
            "{what} ended with code {other}"
        )))),
    }
}

/// `session_handle` is a string in the specification and an object path in some portals.
fn session_handle(value: &OwnedVariant) -> Option<OwnedObjectPath> {
    let value = value.try_clone().ok()?;
    if let Ok(path) = OwnedObjectPath::try_from(value.try_clone().ok()?) {
        return Some(path);
    }
    OwnedObjectPath::try_from(String::try_from(value).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use std::pin::pin;

    use super::*;

    // derived-doc: the portal's `Request::Response` codes (0 success, 1 user cancelled, 2 other),
    // https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html, read 2026-12-06.
    #[test]
    fn response_codes_mean_done_closed_or_failed() {
        assert_eq!(answer("x", 0), Ok(()));
        assert_eq!(answer("x", 1), Err(Fault::Dismissed));
        assert!(matches!(
            answer("x", 2),
            Err(Fault::Desktop(DesktopError::Refused(_)))
        ));
    }

    /// A desktop that answers at the look with this number, counted from 1, and wakes nobody. At the third look the person
    /// stops it, when there is a stop here.
    struct Answers {
        at: usize,
        looks: usize,
        stop: Option<Stop>,
    }

    impl Stream for Answers {
        type Item = u8;

        fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<u8>> {
            self.looks = self.looks.saturating_add(1);
            assert!(self.looks < 100, "it goes on although it is to end");
            if self.looks == 3
                && let Some(stop) = &self.stop
            {
                stop.stop();
            }
            if self.looks == self.at {
                Poll::Ready(Some(7))
            } else {
                Poll::Pending
            }
        }
    }

    // No real time decides here: the ends are an hour away, or past.
    #[test]
    fn a_wait_for_the_desktops_window_ends_with_an_answer_a_stop_or_the_limit() {
        let answers = |at, stop| Answers { at, looks: 0, stop };
        let now = Instant::now();
        let far = now.checked_add(Duration::from_hours(1)).unwrap();
        let patience = Patience::until(far, Stop::default());
        assert_eq!(patience.next(pin!(answers(5, None))), Ok(Some(7)));
        let stop = Stop::default();
        let patience = Patience::until(far, stop.clone());
        let stopped = patience.next(pin!(answers(1_000, Some(stop))));
        assert_eq!(stopped, Err(Fault::GaveUp));
        let patience = Patience::until(now, Stop::default());
        assert_eq!(
            patience.next(pin!(answers(1_000, None))),
            Err(Fault::GaveUp)
        );
    }
}
