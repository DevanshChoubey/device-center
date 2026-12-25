//! What the portals of a Linux desktop have in common (`xdg-desktop-portal`): one connection that names this app, sessions,
//! and requests that the desktop answers through a `Response` signal, some only after the person decided in its window.
//!
//! Read at <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html>, 2026-12-06, and in
//! `flatpak/xdg-desktop-portal` 1.21.1, `data/org.freedesktop.portal.RemoteDesktop.xml`, 2026-12-25.

use std::collections::HashMap;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use zbus::export::futures_core::Stream;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::DesktopError;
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
pub(crate) type Options<'a> = HashMap<&'a str, Value<'a>>;
pub(crate) type Results = HashMap<String, OwnedValue>;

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
        let bus = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.method_timeout(TIMEOUT).build())
            .map_err(|e| Fault::Desktop(DesktopError::NoBus(e.to_string())))?;
        let registered = bus
            .call_method(
                Some(DESTINATION),
                PATH,
                Some(REGISTRY),
                "Register",
                &(APP_ID, Options::new()),
            )
            .is_ok();
        Ok(Self { bus, registered })
    }

    /// The portal `interface`.
    pub(crate) fn portal(&self, interface: &'static str) -> Result<Proxy<'static>, Fault> {
        self.at(PATH.to_owned(), interface)
    }

    fn at(&self, path: String, interface: &'static str) -> Result<Proxy<'static>, Fault> {
        Proxy::new(&self.bus, DESTINATION, path, interface).map_err(|e| fault_of(&e))
    }

    /// Which version of `interface` there is.
    pub(crate) fn version(&self, interface: &'static str) -> Result<u32, Fault> {
        let version = self.portal(interface)?.get_property::<u32>("version");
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
        let responses = request.inner().receive_signal("Response");
        let responses = zbus::block_on(responses).map_err(|e| fault_of(&e))?;
        call(Options::from([("handle_token", Value::from(token))])).map_err(|e| fault_of(&e))?;
        let refused = |why: String| Fault::Desktop(DesktopError::Refused(format!("{what}: {why}")));
        let answered = patience.next(pin!(responses)).inspect_err(|_| {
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
    pub(crate) fn session(&self, interface: &'static str) -> Result<OwnedObjectPath, Fault> {
        let portal = self.portal(interface)?;
        let results = self.request("CreateSession", |mut options| {
            options.insert("session_handle_token", Value::from(token()));
            portal.call_method("CreateSession", &(options,)).map(drop)
        })?;
        let handle = results.get("session_handle").and_then(session_handle);
        let none = || DesktopError::Refused("no session from the portal".to_owned());
        handle.ok_or_else(|| Fault::Desktop(none()))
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
    if let zbus::Error::MethodError(name, _, _) = error {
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
fn session_handle(value: &OwnedValue) -> Option<OwnedObjectPath> {
    let value = value.try_clone().ok()?;
    if let Ok(path) = OwnedObjectPath::try_from(value.try_clone().ok()?) {
        return Some(path);
    }
    OwnedObjectPath::try_from(String::try_from(value).ok()?).ok()
}

#[cfg(test)]
mod tests {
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

    /// A desktop that never answers.
    struct Silent;

    impl Stream for Silent {
        type Item = u8;

        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<u8>> {
            Poll::Pending
        }
    }

    #[test]
    fn a_wait_for_the_desktops_window_ends_with_a_stop_and_with_the_limit() {
        let far = Instant::now().checked_add(Duration::from_mins(1)).unwrap();
        let stop = Stop::default();
        let theirs = stop.clone();
        let began = Instant::now();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            theirs.stop();
        });
        let ended = Patience::until(far, stop).next(pin!(Silent));
        assert_eq!(ended, Err(Fault::GaveUp));
        stopper.join().unwrap();
        let soon = Instant::now().checked_add(Duration::from_millis(50));
        let patience = Patience::until(soon.unwrap(), Stop::default());
        assert_eq!(patience.next(pin!(Silent)), Err(Fault::GaveUp));
        assert!(began.elapsed() < Duration::from_secs(10));
    }

    /// It has its answer after a while and wakes nobody.
    struct Late(Instant);

    impl Stream for Late {
        type Item = u8;

        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<u8>> {
            if Instant::now() < self.0 {
                return Poll::Pending;
            }
            Poll::Ready(Some(7))
        }
    }

    #[test]
    fn an_answer_that_comes_is_seen_by_a_wait_that_can_end() {
        let after = |wait| Instant::now().checked_add(wait).unwrap();
        let patience = Patience::until(after(Duration::from_secs(10)), Stop::default());
        let late = Late(after(Duration::from_millis(50)));
        assert_eq!(patience.next(pin!(late)), Ok(Some(7)));
    }
}
