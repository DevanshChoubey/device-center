//! What the portals of a Linux desktop have in common (`xdg-desktop-portal`): one connection that names this app, sessions,
//! and requests that the desktop answers through a `Response` signal, some only after the person decided in its window.
//!
//! Read at <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html>, 2026-12-06, and in
//! `flatpak/xdg-desktop-portal` 1.21.1, `data/org.freedesktop.portal.RemoteDesktop.xml`, 2026-12-25.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::DesktopError;

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const REQUEST: &str = "org.freedesktop.portal.Request";
const SESSION: &str = "org.freedesktop.portal.Session";
const REGISTRY: &str = "org.freedesktop.host.portal.Registry";
/// The app's id: its desktop file's name (packaging/linux/device-center.desktop).
pub(crate) const APP_ID: &str = "device-center";
/// A call (not the person's choice in the desktop's window) that hangs gives up after this.
const TIMEOUT: Duration = Duration::from_secs(5);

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
    /// Something else.
    Desktop(DesktopError),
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

    /// Makes a call through `call`, given the request's options, and waits for its answer. The signal is listened for before
    /// the call, on the path the token names, so it cannot be missed.
    pub(crate) fn request(
        &self,
        what: &str,
        call: impl FnOnce(Options<'static>) -> zbus::Result<()>,
    ) -> Result<Results, Fault> {
        let token = token();
        let name = self.bus.unique_name();
        let sender = name
            .map(|n| n.trim_start_matches(':').replace('.', "_"))
            .ok_or_else(|| Fault::Desktop(DesktopError::NoBus("no name on the bus".to_owned())))?;
        let responses = self
            .at(format!("{PATH}/request/{sender}/{token}"), REQUEST)?
            .receive_signal("Response")
            .map_err(|e| fault_of(&e))?;
        call(Options::from([("handle_token", Value::from(token))])).map_err(|e| fault_of(&e))?;
        let refused = |why: String| Fault::Desktop(DesktopError::Refused(format!("{what}: {why}")));
        let message = responses
            .into_iter()
            .next()
            .ok_or_else(|| refused("no answer".to_owned()))?;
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
}
