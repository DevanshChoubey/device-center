//! Global shortcuts through the desktop's `GlobalShortcuts` portal (Linux).
//!
//! `org.freedesktop.portal.GlobalShortcuts` (xdg-desktop-portal 1.17 and later; read at
//! <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html>,
//! 2026-12-06): `CreateSession`, then `ListShortcuts` for what the desktop kept, and
//! `BindShortcuts` when the user asks to choose keys. The desktop shows its own window, picks the
//! final keys and may change them; its words for them (`trigger_description`) are shown as they
//! are. `Activated` reports a press, again and again while the key is held, and `Deactivated` that it
//! was let go. Each call answers through a `Request` object's `Response`
//! signal: 0 is success, 1 the user closed the window, anything else a failure. When a session is
//! opened and bound is [`Keeper`]'s.
//!
//! What the person changes later on the desktop's own page comes as `ShortcutsChanged`. Version 2 of the interface opens that
//! page (`ConfigureShortcuts`). GNOME does so only for an app whose id has a dot in it: its answer for ours is "Invalid
//! `app_id`", which the portal keeps to itself (observed: gnome-control-center 51.0, 2026-12-25). So outside Flatpak, GNOME's
//! Settings are asked for the app's page.
//!
//! A desktop with no portal, or a portal without this interface, answers
//! [`ShortcutError::NotOffered`]. An app outside Flatpak is told apart between starts only if
//! the portal's host registry (`org.freedesktop.host.portal.Registry`, xdg-desktop-portal 1.19)
//! takes its id; when it does not, the desktop may forget the keys when the app quits
//! ([`Bound::may_forget`]).
//!
//! Everything blocking runs on this backend's own threads: one for the calls (a `BindShortcuts`
//! waits for the user), one for the `Activated` signals.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::keeper::{Keeper, Outcome, Sessions};
use super::{
    Action, Bound, Keys, ShortcutBackend, ShortcutError, ShortcutEvent, ShortcutRequest,
    ShortcutSink, Style, Trigger,
};
use crate::DesktopError;
use crate::sandbox::{FLATPAK_INFO, in_flatpak};

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
const REQUEST: &str = "org.freedesktop.portal.Request";
const SESSION: &str = "org.freedesktop.portal.Session";
const REGISTRY: &str = "org.freedesktop.host.portal.Registry";
/// The app's id: its desktop file's name (packaging/linux/device-center.desktop).
const APP_ID: &str = "device-center";
/// GNOME's Settings, as an application on the session bus.
const GNOME_SETTINGS: &str = "org.gnome.Settings";
const GNOME_SETTINGS_PATH: &str = "/org/gnome/Settings";
/// A call (not the user's choice in the desktop's window) that hangs gives up after this.
const TIMEOUT: Duration = Duration::from_secs(5);
/// A key that is held is reported again after at most this long. After a longer rest it was let go, although nobody said so.
const REPEATS_WITHIN: Duration = Duration::from_millis(2_500);
/// How many requests may wait for the portal thread.
const REQUESTS: usize = 8;

/// The portal's shortcuts. Nothing is asked of the desktop until [`ShortcutBackend::start`].
#[derive(Default)]
pub struct Portal {
    requests: Option<SyncSender<ShortcutRequest>>,
    stopping: Arc<AtomicBool>,
}

impl Portal {
    /// No connection yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl ShortcutBackend for Portal {
    fn start(&mut self, sink: ShortcutSink) {
        let (tx, rx) = sync_channel(REQUESTS);
        let stopping = Arc::clone(&self.stopping);
        let ready = Arc::clone(&sink);
        let spawned = std::thread::Builder::new()
            .name("dc-shortcuts".to_owned())
            .spawn(move || run(&sink, &rx, &stopping));
        match spawned {
            Ok(_) => self.requests = Some(tx),
            Err(error) => {
                ready(ShortcutEvent::Ready(Err(DesktopError::Io(
                    error.kind().to_string(),
                )
                .into())));
            }
        }
    }

    fn ask(&mut self, request: ShortcutRequest) {
        let sent = self
            .requests
            .as_ref()
            .is_some_and(|r| r.try_send(request).is_ok());
        if !sent {
            tracing::warn!("a shortcut request was dropped: the portal thread is not taking them");
        }
    }

    fn stop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        self.requests = None;
    }
}

/// The portal thread: connects, reports what is bound, then answers requests until the app
/// stops asking.
fn run(sink: &ShortcutSink, requests: &Receiver<ShortcutRequest>, stopping: &Arc<AtomicBool>) {
    let mut session = match Session::open() {
        Ok(session) => session,
        Err(error) => {
            sink(ShortcutEvent::Ready(Err(error)));
            // Every request is answered, so nothing waits for an answer that never comes.
            for request in requests {
                sink(ShortcutEvent::Answer {
                    request: request.request(),
                    result: Err(ShortcutError::NotOffered),
                });
            }
            return;
        }
    };
    sink(ShortcutEvent::Ready(session.list()));
    session.listen(Arc::clone(sink), Arc::clone(stopping));
    let mut keeper = Keeper::new(session);
    for request in requests {
        let number = request.request();
        let Outcome { result, left } = match request {
            ShortcutRequest::Choose { .. } => keeper.choose(),
            ShortcutRequest::Restore { actions, .. } => keeper.restore(&actions),
            // The desktop chooses the keys here; the app does not record any.
            ShortcutRequest::Set { .. } => Outcome {
                result: Err(DesktopError::NotOnThisSystem.into()),
                left: None,
            },
        };
        if let Err(error) = &result {
            tracing::debug!(%error, "the desktop did not set the shortcuts");
        }
        sink(ShortcutEvent::Answer {
            request: number,
            result,
        });
        if let Some(bound) = left {
            sink(ShortcutEvent::Changed(bound));
        }
    }
    keeper.sessions.close();
}

/// The session that counts now, also for the thread that hears its signals.
type Current = Arc<Mutex<OwnedObjectPath>>;

/// One portal session.
struct Session {
    bus: Connection,
    handle: Current,
    may_forget: bool,
}

impl Session {
    fn open() -> Result<Self, ShortcutError> {
        let bus = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.method_timeout(TIMEOUT).build())
            .map_err(|e| DesktopError::NoBus(e.to_string()))?;
        // Before any other call: it names the app for every later one, if the portal has it.
        let registered = bus
            .call_method(
                Some(DESTINATION),
                PATH,
                Some(REGISTRY),
                "Register",
                &(APP_ID, HashMap::<&str, Value<'_>>::new()),
            )
            .is_ok();
        let shortcuts = proxy(&bus, PATH, SHORTCUTS)?;
        if shortcuts.get_property::<u32>("version").is_err() {
            return Err(ShortcutError::NotOffered);
        }
        let handle = Arc::new(Mutex::new(create(&bus)?));
        Ok(Self {
            bus,
            handle,
            may_forget: !registered,
        })
    }

    fn handle(&self) -> OwnedObjectPath {
        let handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        handle.clone()
    }

    fn bound(&self, results: &HashMap<String, OwnedValue>) -> Bound {
        let listed = results
            .get("shortcuts")
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| Listed::try_from(v).ok())
            .unwrap_or_default();
        bound_from(&described(listed), self.may_forget)
    }

    /// Reports each press of one of this session's shortcuts, on a thread of its own.
    fn listen(&self, sink: ShortcutSink, stopping: Arc<AtomicBool>) {
        let signals = proxy(&self.bus, PATH, SHORTCUTS).map(|p| p.receive_all_signals());
        let Ok(Ok(signals)) = signals else {
            tracing::warn!("shortcut presses cannot be heard");
            return;
        };
        let current = Arc::clone(&self.handle);
        let may_forget = self.may_forget;
        let spawned = std::thread::Builder::new()
            .name("dc-shortcut-presses".to_owned())
            .spawn(move || {
                let mut held = Held::default();
                for message in signals {
                    if stopping.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Some(action) = pressed(&message, &current, &mut held) {
                        sink(ShortcutEvent::Pressed(action));
                    }
                    if let Some(listed) = changed(&message, &current) {
                        sink(ShortcutEvent::Changed(bound_from(&listed, may_forget)));
                    }
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(error = %error.kind(), "shortcut presses cannot be heard");
        }
    }

    fn close(&self) {
        if let Ok(session) = proxy(&self.bus, self.handle().as_str(), SESSION)
            && let Err(error) = session.call_method("Close", &())
        {
            tracing::debug!(%error, "the shortcut session was not closed");
        }
    }
}

/// The shortcuts that are held down.
#[derive(Default)]
struct Held(BTreeMap<Action, Instant>);

impl Held {
    /// Whether this report is a new press, and not one that the desktop repeats.
    fn pressed(&mut self, action: Action, now: Instant) -> bool {
        let before = self.0.insert(action, now);
        before.is_none_or(|then| now.saturating_duration_since(then) > REPEATS_WITHIN)
    }

    fn released(&mut self, action: Action) {
        self.0.remove(&action);
    }
}

/// The shortcut that was pressed, when `message` says so of the session that counts.
fn pressed(message: &zbus::Message, current: &Current, held: &mut Held) -> Option<Action> {
    type Press = (OwnedObjectPath, String, u64, HashMap<String, OwnedValue>);
    let header = message.header();
    let down = match header.member()?.as_str() {
        "Activated" => true,
        "Deactivated" => false,
        _ => return None,
    };
    let body = message.body();
    let (session, id, _, _) = body.deserialize::<Press>().ok()?;
    let ours = *current.lock().unwrap_or_else(PoisonError::into_inner) == session;
    let action = Action::from_id(&id).filter(|_| ours)?;
    if down {
        return held.pressed(action, Instant::now()).then_some(action);
    }
    held.released(action);
    None
}

/// What is bound now, when `message` says that it changed in the session that counts.
fn changed(message: &zbus::Message, current: &Current) -> Option<Vec<(String, Option<String>)>> {
    let header = message.header();
    if header.member()?.as_str() != "ShortcutsChanged" {
        return None;
    }
    let body = message.body();
    let (session, listed) = body.deserialize::<(OwnedObjectPath, Listed)>().ok()?;
    let ours = *current.lock().unwrap_or_else(PoisonError::into_inner) == session;
    ours.then(|| described(listed))
}

/// Whether this is GNOME (or Ubuntu's), from the names in `XDG_CURRENT_DESKTOP`, with a colon between them.
fn is_gnome(desktop: &str) -> bool {
    desktop.split(':').any(|d| d.eq_ignore_ascii_case("GNOME"))
}

impl Sessions for Session {
    fn renew(&mut self) -> Result<(), ShortcutError> {
        self.close();
        let new = create(&self.bus)?;
        *self.handle.lock().unwrap_or_else(PoisonError::into_inner) = new;
        Ok(())
    }

    fn list(&mut self) -> Result<Bound, ShortcutError> {
        let shortcuts = proxy(&self.bus, PATH, SHORTCUTS)?;
        let handle = self.handle();
        let results = request(&self.bus, "ListShortcuts", |token| {
            let options = HashMap::from([("handle_token", Value::from(token.to_owned()))]);
            shortcuts
                .call_method("ListShortcuts", &(&handle, options))
                .map(drop)
        })?;
        Ok(self.bound(&results))
    }

    fn bind(&mut self, actions: &[Action]) -> Result<Bound, ShortcutError> {
        let shortcuts = proxy(&self.bus, PATH, SHORTCUTS)?;
        let handle = self.handle();
        let wanted: Vec<(&str, HashMap<&str, Value<'_>>)> = actions
            .iter()
            .map(|a| {
                (
                    a.id(),
                    HashMap::from([
                        ("description", Value::from(a.title())),
                        (
                            "preferred_trigger",
                            Value::from(preferred_trigger(a.suggested())),
                        ),
                    ]),
                )
            })
            .collect();
        let results = request(&self.bus, "BindShortcuts", |token| {
            let options = HashMap::from([("handle_token", Value::from(token.to_owned()))]);
            shortcuts
                .call_method("BindShortcuts", &(&handle, &wanted, "", options))
                .map(drop)
        })?;
        Ok(self.bound(&results))
    }

    fn open_page(&mut self) -> bool {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let sandboxed = in_flatpak(Path::new(FLATPAK_INFO));
        let opened = if is_gnome(&desktop) && !sandboxed {
            self.open_gnome_settings()
        } else {
            self.open_portal_page()
        };
        opened.unwrap_or_else(|error| {
            tracing::debug!(%error, "the desktop did not open its page of shortcuts");
            false
        })
    }
}

impl Session {
    /// The portal's own way, from version 2 on.
    fn open_portal_page(&self) -> Result<bool, ShortcutError> {
        let shortcuts = proxy(&self.bus, PATH, SHORTCUTS)?;
        if shortcuts.get_property::<u32>("version").unwrap_or(1) < 2 {
            return Ok(false);
        }
        let options = HashMap::<&str, Value<'_>>::new();
        shortcuts
            .call_method("ConfigureShortcuts", &(&self.handle(), "", options))
            .map_err(|e| error_of(&e))?;
        Ok(true)
    }

    /// The app's page in GNOME's Settings.
    // observed: gnome-control-center 51.0 (Ubuntu 26.10), 2026-12-25: its action `launch-panel` with ("applications", [id]) opens
    // the page that has "Global Shortcuts".
    fn open_gnome_settings(&self) -> Result<bool, ShortcutError> {
        let page = ("applications", vec![Value::from(APP_ID)]);
        let options = HashMap::<&str, Value<'_>>::new();
        self.bus
            .call_method(
                Some(GNOME_SETTINGS),
                GNOME_SETTINGS_PATH,
                Some("org.freedesktop.Application"),
                "ActivateAction",
                &("launch-panel", vec![Value::from(page)], options),
            )
            .map_err(|e| error_of(&e))?;
        Ok(true)
    }
}

/// Makes a session at the portal.
fn create(bus: &Connection) -> Result<OwnedObjectPath, ShortcutError> {
    let shortcuts = proxy(bus, PATH, SHORTCUTS)?;
    let options = HashMap::from([(
        "session_handle_token",
        Value::from(token().as_str().to_owned()),
    )]);
    let results = request(bus, "CreateSession", |token| {
        let mut options = options.clone();
        options.insert("handle_token", Value::from(token.to_owned()));
        shortcuts
            .call_method("CreateSession", &(options,))
            .map(drop)
    })?;
    results
        .get("session_handle")
        .and_then(session_handle)
        .ok_or_else(|| DesktopError::Refused("no session from the portal".to_owned()).into())
}

fn proxy<'a>(
    bus: &Connection,
    path: &'a str,
    interface: &'a str,
) -> Result<Proxy<'a>, ShortcutError> {
    Proxy::new(bus, DESTINATION, path, interface).map_err(|e| error_of(&e))
}

fn error_of(error: &zbus::Error) -> ShortcutError {
    if let zbus::Error::MethodError(name, _, _) = error
        && matches!(
            name.as_str(),
            "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
                | "org.freedesktop.DBus.Error.UnknownInterface"
                | "org.freedesktop.DBus.Error.UnknownMethod"
        )
    {
        return ShortcutError::NotOffered;
    }
    DesktopError::Refused(error.to_string()).into()
}

/// A fresh token for a request or session path.
fn token() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "dc{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// Makes a portal call through `call`, given the request's token, and waits for its `Response`.
/// The signal is listened for before the call, on the path the token names, so it cannot be
/// missed.
fn request(
    bus: &Connection,
    what: &str,
    call: impl FnOnce(&str) -> zbus::Result<()>,
) -> Result<HashMap<String, OwnedValue>, ShortcutError> {
    let token = token();
    let sender = bus
        .unique_name()
        .map(|n| n.trim_start_matches(':').replace('.', "_"))
        .ok_or_else(|| DesktopError::NoBus("no name on the session bus".to_owned()))?;
    let path = format!("{PATH}/request/{sender}/{token}");
    let responses = proxy(bus, &path, REQUEST)?
        .receive_signal("Response")
        .map_err(|e| error_of(&e))?;
    call(&token).map_err(|e| error_of(&e))?;
    let message = responses
        .into_iter()
        .next()
        .ok_or_else(|| DesktopError::Refused(format!("{what}: no answer")))?;
    let (code, results) = message
        .body()
        .deserialize::<(u32, HashMap<String, OwnedValue>)>()
        .map_err(|e| DesktopError::Refused(format!("{what}: {e}")))?;
    answer(what, code).map(|()| results)
}

/// The meaning of a `Response` code.
fn answer(what: &str, code: u32) -> Result<(), ShortcutError> {
    match code {
        0 => Ok(()),
        1 => Err(ShortcutError::Dismissed),
        other => Err(DesktopError::Refused(format!("{what} ended with code {other}")).into()),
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

/// Shortcuts with their properties, as the portal lists them.
type Listed = Vec<(String, HashMap<String, OwnedValue>)>;

/// The desktop's words for the keys of each.
fn described(listed: Listed) -> Vec<(String, Option<String>)> {
    let words = |props: &HashMap<String, OwnedValue>| {
        let words = props.get("trigger_description")?.try_clone().ok()?;
        String::try_from(words).ok()
    };
    let listed = listed.into_iter();
    listed.map(|(id, props)| (id, words(&props))).collect()
}

/// What the desktop listed, as shortcuts in force: its words for each action's keys. An id the
/// app does not know is left out; one listed with no words gets empty words (it is bound; the
/// desktop did not say to what).
fn bound_from(listed: &[(String, Option<String>)], may_forget: bool) -> Bound {
    Bound {
        style: Style::Desktop,
        triggers: listed
            .iter()
            .filter_map(|(id, text)| {
                Some((
                    Action::from_id(id)?,
                    Trigger::Desktop(text.clone().unwrap_or_default()),
                ))
            })
            .collect(),
        may_forget,
    }
}

/// The keys the app suggests, as the shortcuts specification writes them (`CTRL+ALT+n`).
fn preferred_trigger(keys: Keys) -> String {
    let mut out = Vec::new();
    for (on, name) in [
        (keys.mods.ctrl, "CTRL"),
        (keys.mods.alt, "ALT"),
        (keys.mods.shift, "SHIFT"),
        (keys.mods.logo, "LOGO"),
    ] {
        if on {
            out.push(name.to_owned());
        }
    }
    out.push(match keys.key {
        super::Key::Letter(c) => char::from(c.to_ascii_lowercase()).to_string(),
        super::Key::Digit(c) => char::from(c).to_string(),
        super::Key::Function(n) => format!("F{n}"),
    });
    out.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: the GlobalShortcuts portal's `Request::Response` codes (0 success, 1 user
    // cancelled, 2 other), https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html,
    // read 2026-12-06.
    #[test]
    fn response_codes_mean_set_closed_or_failed() {
        assert_eq!(answer("x", 0), Ok(()));
        assert_eq!(answer("x", 1), Err(ShortcutError::Dismissed));
        assert!(matches!(
            answer("x", 2),
            Err(ShortcutError::Desktop(DesktopError::Refused(_)))
        ));
    }

    // derived-doc: `ShortcutsChanged(o session_handle, a(sa{sv}) shortcuts)`, https://flatpak.github.io/xdg-desktop-portal/docs/
    // doc-org.freedesktop.portal.GlobalShortcuts.html; observed on GNOME 51 (Ubuntu 26.10), 2026-12-25, with these words, after
    // a key was taken away in its Settings.
    #[test]
    fn what_is_changed_on_the_desktops_page_is_heard() {
        let path = |p: &str| OwnedObjectPath::try_from(p).unwrap();
        let current: Current = Arc::new(Mutex::new(path("/session/new")));
        let says = |session: &str, member: &str| {
            let words = Value::from("Press <Control><Alt>m");
            let listed = vec![("mute", HashMap::from([("trigger_description", words)]))];
            zbus::Message::signal(PATH, SHORTCUTS, member)
                .unwrap()
                .build(&(path(session), listed))
                .unwrap()
        };
        let mute = ("mute".to_owned(), Some("Press <Control><Alt>m".to_owned()));
        let now = says("/session/new", "ShortcutsChanged");
        assert_eq!(changed(&now, &current), Some(vec![mute]));
        let before = says("/session/old", "ShortcutsChanged");
        assert_eq!(changed(&before, &current), None);
        assert_eq!(changed(&says("/session/new", "Activated"), &current), None);
    }

    #[test]
    fn ubuntu_is_gnome_and_plasma_is_not() {
        assert!(is_gnome("ubuntu:GNOME") && is_gnome("GNOME"));
        assert!(!is_gnome("KDE") && !is_gnome(""));
    }

    #[test]
    fn what_the_desktop_lists_is_shown_in_its_own_words() {
        let listed = [
            ("mute".to_owned(), Some("Press Ctrl+Alt+M".to_owned())),
            ("ring".to_owned(), Some("Ctrl+R".to_owned())),
            ("connect".to_owned(), None),
        ];
        let bound = bound_from(&listed, true);
        assert_eq!(bound.style, Style::Desktop);
        assert!(bound.may_forget);
        assert_eq!(
            bound.triggers.into_iter().collect::<Vec<_>>(),
            [
                (
                    Action::Mute,
                    Trigger::Desktop("Press Ctrl+Alt+M".to_owned())
                ),
                (Action::Connect, Trigger::Desktop(String::new())),
            ]
        );
        assert_eq!(bound_from(&[], false), Bound::none(Style::Desktop));
    }

    // derived-doc: the shortcuts specification's trigger format ("CTRL+a", modifiers CTRL, ALT,
    // SHIFT, NUM, LOGO), https://specifications.freedesktop.org/shortcuts-spec/latest/, read
    // 2026-12-06.
    #[test]
    fn the_suggested_keys_follow_the_shortcuts_specification() {
        assert_eq!(preferred_trigger(Action::Mute.suggested()), "CTRL+ALT+m");
        let keys = Keys::from_text("logo+shift+f12").unwrap();
        assert_eq!(preferred_trigger(keys), "SHIFT+LOGO+F12");
    }

    // observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: a key held for 1.5 s sent `Activated` 36 times, then `Deactivated` once.
    #[test]
    fn a_shortcut_that_is_held_counts_once() {
        let mut held = Held::default();
        let began = Instant::now();
        let at = |ms| began.checked_add(Duration::from_millis(ms)).unwrap();
        assert!(held.pressed(Action::Mute, at(0)));
        assert!((1..36).all(|n| !held.pressed(Action::Mute, at(500 + n * 28))));
        assert!(held.pressed(Action::Connect, at(1_400)));
        held.released(Action::Mute);
        assert!(held.pressed(Action::Mute, at(1_600)));
        // Nobody said that it was let go.
        assert!(held.pressed(Action::Mute, at(9_000)));
    }
}
