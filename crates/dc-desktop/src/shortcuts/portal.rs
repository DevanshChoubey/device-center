//! Global shortcuts through the desktop's `GlobalShortcuts` portal (Linux).
//!
//! `org.freedesktop.portal.GlobalShortcuts` (xdg-desktop-portal 1.17 and later; read at
//! <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html>,
//! 2026-12-06): `CreateSession`, then `ListShortcuts` for what the desktop kept, and
//! `BindShortcuts` when the user asks to choose keys. The desktop shows its own window, picks the
//! final keys and may change them; its words for them (`trigger_description`) are shown as they
//! are. `Activated` reports a press, again and again while the key is held, and `Deactivated` that it was let go.
//! When a session is opened and what is bound in it is [`Keeper`]'s.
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
//! ([`Bound::may_forget`]), and a newer one gives none ([`ShortcutError::NotInstalled`]).
//!
//! Everything blocking runs on this backend's own threads: one for the calls (a `BindShortcuts`
//! waits for the user), one for the signals.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use zbus::{OwnedObjectPath, OwnedVariant, Variant};

use super::keeper::{Keeper, Outcome, Sessions, Wanted};
use super::{
    Action, ActionKey, Bound, Keys, ShortcutBackend, ShortcutError, ShortcutEvent, ShortcutRequest,
    ShortcutSink, Style, Trigger, names,
};
use crate::DesktopError;
use crate::bus::Proxy;
use crate::sandbox::{FLATPAK_INFO, in_flatpak};
use crate::typing::Layout;
use crate::xdp::{APP_ID, Fault, Options, Patience, Portals, Results, fault_of};

/// GNOME's Settings, as an application on the session bus.
const GNOME_SETTINGS: &str = "org.gnome.Settings";
const GNOME_SETTINGS_PATH: &str = "/org/gnome/Settings";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
/// Said of the shortcuts while nothing is heard any more.
const BUS_ENDED: &str = "the connection to the desktop ended; Device Center tries to connect again";
/// How long to wait before each try to connect again.
const AGAIN: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 5 });
/// How many requests may wait for the portal thread.
const REQUESTS: usize = 8;
/// A key that is held is reported again after at most this long. After a longer rest it was let go, although nobody said so.
const HELD: Duration = Duration::from_millis(2_500);

impl From<Fault> for ShortcutError {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::NotOffered => Self::NotOffered,
            Fault::NotInstalled => Self::NotInstalled,
            Fault::Dismissed | Fault::GaveUp => Self::Dismissed,
            Fault::Desktop(error) => Self::Desktop(error),
        }
    }
}

/// The portal's shortcuts. Nothing is asked of the desktop until [`ShortcutBackend::start`].
#[derive(Default)]
pub struct Portal {
    /// The only one that is kept: the thread ends when it goes.
    requests: Option<Arc<SyncSender<Inbox>>>,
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
        let tx = Arc::new(tx);
        let tell = Arc::downgrade(&tx);
        let stopping = Arc::clone(&self.stopping);
        let ready = Arc::clone(&sink);
        let spawned = std::thread::Builder::new()
            .name("dc-shortcuts".to_owned())
            .spawn(move || run::<Session>(&sink, &rx, &tell, &stopping));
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
            .is_some_and(|r| r.try_send(Inbox::Asked(request)).is_ok());
        if !sent {
            tracing::warn!("a shortcut request was dropped: the portal thread is not taking them");
        }
    }

    fn stop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        self.requests = None;
    }
}

/// What the portal thread is told.
enum Inbox {
    /// The app asks for something.
    Asked(ShortcutRequest),
    /// The session ended, not by the app.
    Ended,
}

/// Tells the portal thread that its session ended. It does not keep the thread waiting for more after the app stopped asking.
type Tell = Weak<SyncSender<Inbox>>;

/// A session, as the portal thread uses it.
trait Live: Sessions + Sized {
    fn open() -> Result<Self, ShortcutError>;

    /// Passes on each press, on a thread of its own, and says once when the session ends, not by the app.
    fn listen(&self, sink: ShortcutSink, stopping: Arc<AtomicBool>, tell: Tell);

    fn close(&self);
}

/// The portal thread: connects, reports what is bound, then answers requests until the app
/// stops asking. A session that ended is opened again, and gets what the last one had.
fn run<S: Live>(
    sink: &ShortcutSink,
    inbox: &Receiver<Inbox>,
    tell: &Tell,
    stopping: &Arc<AtomicBool>,
) {
    let mut session = match S::open() {
        Ok(session) => session,
        Err(error) => {
            sink(ShortcutEvent::Ready(Err(error.clone())));
            // Every request is answered, so nothing waits for an answer that never comes.
            for told in inbox {
                refuse(sink, told, &error);
            }
            return;
        }
    };
    let listed = session.list();
    session.listen(Arc::clone(sink), Arc::clone(stopping), Weak::clone(tell));
    sink(ShortcutEvent::Ready(listed));
    let mut keeper = Keeper::new(session);
    for told in inbox {
        match told {
            Inbox::Asked(request) => serve(&mut keeper, sink, request),
            Inbox::Ended => {
                let Some(session) = open_again::<S>(sink, inbox) else {
                    return;
                };
                session.listen(Arc::clone(sink), Arc::clone(stopping), Weak::clone(tell));
                let Outcome { result, left } = keeper.go_on_with(session);
                let there = result.or_else(|error| left.ok_or(error));
                sink(ShortcutEvent::Ready(there.clone()));
                if let Ok(bound) = there {
                    // A key can be gone, or back.
                    sink(ShortcutEvent::Changed(bound));
                }
            }
        }
    }
    keeper.sessions.close();
}

/// Opens a session as soon as there can be one. `None` when the app stops asking before.
fn open_again<S: Live>(sink: &ShortcutSink, inbox: &Receiver<Inbox>) -> Option<S> {
    loop {
        // Not at once: a desktop that restarts needs a moment, and one that ends needs nothing any more.
        let next = Instant::now() + AGAIN;
        loop {
            match inbox.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(told) => refuse(sink, told, &ended()),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
        match S::open() {
            Ok(session) => return Some(session),
            Err(error) => tracing::debug!(%error, "the desktop's shortcuts are not back yet"),
        }
    }
}

fn ended() -> ShortcutError {
    DesktopError::NoBus(BUS_ENDED.to_owned()).into()
}

/// Answers a request with `error`.
fn refuse(sink: &ShortcutSink, told: Inbox, error: &ShortcutError) {
    match told {
        Inbox::Asked(request) => sink(ShortcutEvent::Answer {
            request: request.request(),
            result: Err(error.clone()),
        }),
        Inbox::Ended => {}
    }
}

fn serve<S: Sessions>(keeper: &mut Keeper<S>, sink: &ShortcutSink, request: ShortcutRequest) {
    let number = request.request();
    let Outcome { result, left } = match request {
        ShortcutRequest::Choose { .. } => keeper.choose(),
        ShortcutRequest::Actions { keys, .. } => keeper.actions(keys),
        ShortcutRequest::Restore { actions, keys, .. } => keeper.restore(actions, keys),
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

/// The session that counts now, for the thread that hears its signals.
type Current = Arc<Mutex<OwnedObjectPath>>;

fn is_current(current: &Current, session: &OwnedObjectPath) -> bool {
    *current.lock().unwrap_or_else(PoisonError::into_inner) == *session
}

/// The keyboard layout, as far as it was read.
enum Read {
    NotYet,
    /// The desktop did not hand it over.
    Unknown,
    Known(Box<Layout>),
}

impl Read {
    fn known(&self) -> Option<&Layout> {
        match self {
            Self::Known(layout) => Some(layout),
            Self::NotYet | Self::Unknown => None,
        }
    }
}

/// The portal session.
struct Session {
    portals: Portals,
    handle: Current,
    /// The keyboard layout, read when the first key of an action is asked for.
    layout: Read,
}

impl Live for Session {
    fn open() -> Result<Self, ShortcutError> {
        let portals = Portals::connect()?;
        portals.version(SHORTCUTS)?;
        let handle = portals.session(SHORTCUTS, &Patience::Endless)?;
        Ok(Self {
            portals,
            handle: Arc::new(Mutex::new(handle)),
            layout: Read::NotYet,
        })
    }

    /// Reports each press of one of this session's shortcuts, on a thread of its own. A portal that ends or restarts forgets the
    /// session and says nothing, so its name is followed too.
    fn listen(&self, sink: ShortcutSink, stopping: Arc<AtomicBool>, tell: Tell) {
        let Ok(signals) = self.portal().and_then(|p| {
            let all = p.signals();
            all.map_err(|e| ShortcutError::from(fault_of(&e)))
        }) else {
            tracing::warn!("shortcut presses cannot be heard");
            return;
        };
        if let Err(error) = self.portals.end_with_the_portal() {
            tracing::warn!(%error, "a portal that restarts will not be noticed");
        }
        let current = Arc::clone(&self.handle);
        let may_forget = !self.portals.registered;
        let spawned = std::thread::Builder::new()
            .name("dc-shortcut-presses".to_owned())
            .spawn(move || {
                if hear(signals, &sink, &stopping, &current, may_forget)
                    && let Some(portal_thread) = tell.upgrade()
                {
                    // It is gone with the app only.
                    let _told = portal_thread.send(Inbox::Ended);
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(error = %error.kind(), "shortcut presses cannot be heard");
        }
    }

    fn close(&self) {
        self.portals.close(&self.handle());
    }
}

impl Session {
    fn handle(&self) -> OwnedObjectPath {
        let handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        handle.clone()
    }

    fn portal(&self) -> Result<Proxy, ShortcutError> {
        Ok(self.portals.portal(SHORTCUTS)?)
    }

    fn bound(&self, results: &Results) -> Bound {
        let listed = results.get("shortcuts").and_then(|v| v.try_clone().ok());
        let listed = listed.and_then(|v| Listed::try_from(v).ok());
        bound_of(listed.unwrap_or_default(), !self.portals.registered)
    }
}

impl Sessions for Session {
    fn renew(&mut self) -> Result<(), ShortcutError> {
        self.close();
        let new = self.portals.session(SHORTCUTS, &Patience::Endless)?;
        *self.handle.lock().unwrap_or_else(PoisonError::into_inner) = new;
        Ok(())
    }

    fn list(&mut self) -> Result<Bound, ShortcutError> {
        let shortcuts = self.portal()?;
        let handle = self.handle();
        let results = self.portals.request("ListShortcuts", |options| {
            let args = (&handle, options);
            shortcuts.call_method("ListShortcuts", &args).map(drop)
        })?;
        Ok(self.bound(&results))
    }

    fn bind(&mut self, wanted: &[Wanted]) -> Result<Bound, ShortcutError> {
        let shortcuts = self.portal()?;
        let handle = self.handle();
        let wanted: Vec<(&str, Options<'_>)> = wanted
            .iter()
            .map(|w| {
                let about = Options::from([
                    ("description", Variant::from(w.title.as_str())),
                    ("preferred_trigger", Variant::from(w.trigger.as_str())),
                ]);
                (w.id.as_str(), about)
            })
            .collect();
        let results = self.portals.request("BindShortcuts", |options| {
            let args = (&handle, &wanted, "", options);
            shortcuts.call_method("BindShortcuts", &args).map(drop)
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

    fn trigger(&mut self, key: ActionKey) -> String {
        if matches!(self.layout, Read::NotYet) {
            self.layout = names::layout().map_or(Read::Unknown, |l| Read::Known(Box::new(l)));
        }
        names::trigger(key, self.layout.known())
    }
}

impl Session {
    /// The portal's own way, from version 2 on.
    fn open_portal_page(&self) -> Result<bool, ShortcutError> {
        let shortcuts = self.portal()?;
        if shortcuts.number("version").unwrap_or(1) < 2 {
            return Ok(false);
        }
        let options = Options::new();
        shortcuts
            .call_method("ConfigureShortcuts", &(&self.handle(), "", options))
            .map_err(|e| ShortcutError::from(fault_of(&e)))?;
        Ok(true)
    }

    /// The app's page in GNOME's Settings.
    // observed: gnome-control-center 51.0 (Ubuntu 26.10), 2026-12-25: its action `launch-panel` with ("applications", [id]) opens
    // the page that has "Global Shortcuts".
    fn open_gnome_settings(&self) -> Result<bool, ShortcutError> {
        let page = ("applications", vec![Variant::from(APP_ID)]);
        self.portals
            .bus()
            .call(
                GNOME_SETTINGS,
                GNOME_SETTINGS_PATH,
                ("org.freedesktop.Application", "ActivateAction"),
                &("launch-panel", vec![Variant::from(page)], Options::new()),
            )
            .map_err(|e| ShortcutError::from(fault_of(&e)))?;
        Ok(true)
    }
}

/// Whether this is GNOME (or Ubuntu's), from the names in `XDG_CURRENT_DESKTOP`, with a colon between them.
fn is_gnome(desktop: &str) -> bool {
    desktop.split(':').any(|d| d.eq_ignore_ascii_case("GNOME"))
}

/// The shortcuts that are held down.
#[derive(Default)]
struct Held(BTreeMap<String, Instant>);

impl Held {
    /// Whether this report is a new press, and not one that the desktop repeats.
    fn pressed(&mut self, id: &str, now: Instant) -> bool {
        let before = self.0.insert(id.to_owned(), now);
        before.is_none_or(|then| now.saturating_duration_since(then) > HELD)
    }

    fn released(&mut self, id: &str) {
        self.0.remove(id);
    }
}

/// Passes on what the `signals` say until they end. When it was not the app that ended them, it says so, and is `true`.
fn hear(
    signals: impl Iterator<Item = zbus::Message>,
    sink: &ShortcutSink,
    stopping: &AtomicBool,
    current: &Current,
    may_forget: bool,
) -> bool {
    let mut held = Held::default();
    for message in signals {
        if stopping.load(Ordering::Relaxed) {
            return false;
        }
        if let Some(event) = heard(&message, current, &mut held, may_forget) {
            sink(event);
        }
    }
    let by_itself = !stopping.load(Ordering::Relaxed);
    if by_itself {
        // They are not known to be in force any more: no press can be heard.
        sink(ShortcutEvent::Ready(Err(ended())));
    }
    by_itself
}

/// What a signal of the portal says, when it is of the session that counts.
fn heard(
    message: &zbus::Message,
    current: &Current,
    held: &mut Held,
    may_forget: bool,
) -> Option<ShortcutEvent> {
    type Press = (OwnedObjectPath, String, u64, HashMap<String, OwnedVariant>);
    let header = message.header();
    let body = message.body();
    match header.member()?.as_str() {
        "Activated" => {
            let (session, id, _, _) = body.deserialize::<Press>().ok()?;
            let new = is_current(current, &session) && held.pressed(&id, Instant::now());
            let action = Action::from_id(&id).map(ShortcutEvent::Pressed);
            let key = || ActionKey::from_text(&id).map(ShortcutEvent::ActionPressed);
            action.or_else(key).filter(|_| new)
        }
        "Deactivated" => {
            let (_, id, _, _) = body.deserialize::<Press>().ok()?;
            held.released(&id);
            None
        }
        "ShortcutsChanged" => {
            let (session, listed) = body.deserialize::<(OwnedObjectPath, Listed)>().ok()?;
            let bound = bound_of(listed, may_forget);
            is_current(current, &session).then_some(ShortcutEvent::Changed(bound))
        }
        _ => None,
    }
}

/// The shortcuts a portal lists: each an id and what is known of it.
type Listed = Vec<(String, HashMap<String, OwnedVariant>)>;

fn bound_of(listed: Listed, may_forget: bool) -> Bound {
    let described: Vec<(String, Option<String>)> = listed
        .into_iter()
        .map(|(id, props)| {
            let text = props
                .get("trigger_description")
                .and_then(|v| String::try_from(v.try_clone().ok()?).ok());
            (id, text)
        })
        .collect();
    bound_from(&described, may_forget)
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
        action_keys: listed
            .iter()
            .filter_map(|(id, text)| {
                let key = ActionKey::from_text(id)?;
                let words = text.as_deref().unwrap_or_default();
                names::still_means(key, words).then_some(key)
            })
            .collect(),
        may_forget,
    }
}

/// The keys the app suggests, as the shortcuts specification writes them (`CTRL+ALT+n`).
pub(super) fn preferred_trigger(keys: Keys) -> String {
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
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;

    // observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: the signal and its words, after a key was changed in its Settings. Its body is
    // (o, a(sa{sv})), <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html>.
    #[test]
    fn what_is_changed_on_the_desktops_page_is_heard() {
        let path = |p: &str| OwnedObjectPath::try_from(p).unwrap();
        let current: Current = Arc::new(Mutex::new(path("/session/new")));
        let hears = |session: &str| {
            let words =
                |text: &'static str| Options::from([("trigger_description", Variant::from(text))]);
            let listed = vec![
                ("f16", words("Press Launch7")),
                ("f19", words("Press <Control>g")),
            ];
            let message = zbus::Message::signal("/org/x", SHORTCUTS, "ShortcutsChanged")
                .build(&(path(session), listed))
                .unwrap();
            heard(&message, &current, &mut Held::default(), false)
        };
        let keys = |event| {
            let Some(ShortcutEvent::Changed(bound)) = event else {
                return Vec::new();
            };
            bound.action_keys.iter().map(|k| k.to_text()).collect()
        };
        assert_eq!(keys(hears("/session/new")), ["f16"]);
        assert_eq!(hears("/session/old"), None);
    }

    // Rule A1: without the bus no press arrives, so the shortcuts are not shown as in force any more.
    #[test]
    fn when_the_bus_goes_away_the_shortcuts_are_not_shown_as_set() {
        let said = Arc::new(Mutex::new(Vec::new()));
        let events = Arc::clone(&said);
        let sink: ShortcutSink = Arc::new(move |event| events.lock().unwrap().push(event));
        let session = OwnedObjectPath::try_from("/session").unwrap();
        let current: Current = Arc::new(Mutex::new(session));
        let ends = |stopping| {
            let stopping = AtomicBool::new(stopping);
            let told = hear(std::iter::empty(), &sink, &stopping, &current, false);
            assert_eq!(told, !stopping.load(Ordering::Relaxed));
            std::mem::take(&mut *said.lock().unwrap())
        };
        let gone = Err(super::ended());
        assert_eq!(ends(false), [ShortcutEvent::Ready(gone)]);
        // The app itself ended it.
        assert_eq!(ends(true), []);
    }

    thread_local! {
        /// Whether each try to open a session of the made-up desktop works, one after the other.
        static OPENS: RefCell<VecDeque<bool>> = const { RefCell::new(VecDeque::new()) };
    }

    /// A session of a made-up desktop that gives every key.
    struct Easy(Vec<String>);

    impl Easy {
        fn has(&self) -> Bound {
            let described: Vec<_> = self.0.iter().map(|id| (id.clone(), None)).collect();
            bound_from(&described, false)
        }
    }

    impl Sessions for Easy {
        fn renew(&mut self) -> Result<(), ShortcutError> {
            self.0.clear();
            Ok(())
        }

        fn list(&mut self) -> Result<Bound, ShortcutError> {
            Ok(self.has())
        }

        fn bind(&mut self, wanted: &[Wanted]) -> Result<Bound, ShortcutError> {
            self.0 = wanted.iter().map(|w| w.id.clone()).collect();
            Ok(self.has())
        }

        fn open_page(&mut self) -> bool {
            false
        }

        fn trigger(&mut self, _: ActionKey) -> String {
            String::new()
        }
    }

    impl Live for Easy {
        fn open() -> Result<Self, ShortcutError> {
            let opens = OPENS.with_borrow_mut(VecDeque::pop_front).unwrap_or(false);
            opens.then(|| Self(Vec::new())).ok_or_else(super::ended)
        }

        fn listen(&self, _: ShortcutSink, _: Arc<AtomicBool>, _: Tell) {}

        fn close(&self) {}
    }

    // The desktop, or its portal, starts anew. The person has to do nothing, and is asked for nothing that they did not choose.
    #[test]
    fn a_session_that_ended_is_opened_again_with_what_it_had() {
        let (says, said) = std::sync::mpsc::channel();
        let sink: ShortcutSink = Arc::new(move |event| drop(says.send(event)));
        let (tx, rx) = sync_channel(REQUESTS);
        let thread = std::thread::spawn(move || {
            // The first try after the end fails: the desktop needs a moment.
            OPENS.set(VecDeque::from([true, false, true]));
            run::<Easy>(&sink, &rx, &Weak::new(), &Arc::default());
        });
        let next = || said.recv_timeout(Duration::from_secs(20)).unwrap();
        let key = ActionKey::from_text("f16").unwrap();
        let has = |event: &ShortcutEvent| {
            let (ShortcutEvent::Ready(Ok(bound))
            | ShortcutEvent::Changed(bound)
            | ShortcutEvent::Answer {
                result: Ok(bound), ..
            }) = event
            else {
                panic!("{event:?}");
            };
            (
                bound.triggers.contains_key(&Action::Mute),
                bound.action_keys.contains(&key),
            )
        };
        assert_eq!(has(&next()), (false, false));
        tx.send(Inbox::Asked(ShortcutRequest::Restore {
            request: 7,
            actions: vec![Action::Mute],
            keys: vec![(key, "Copy".to_owned())],
        }))
        .unwrap();
        assert_eq!(has(&next()), (true, true));
        tx.send(Inbox::Ended).unwrap();
        let ready = next();
        assert!(matches!(ready, ShortcutEvent::Ready(_)), "{ready:?}");
        assert_eq!(has(&ready), (true, true));
        assert_eq!(has(&next()), (true, true));
        // The app ends while there is no session: the thread does too.
        tx.send(Inbox::Ended).unwrap();
        drop(tx);
        thread.join().unwrap();
        assert!(said.try_recv().is_err());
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
            (
                "shift+f16".to_owned(),
                Some("Press Shift+Launch7".to_owned()),
            ),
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
        let keys: Vec<_> = bound
            .action_keys
            .into_iter()
            .map(ActionKey::to_text)
            .collect();
        assert_eq!(keys, ["shift+f16"]);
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

    // observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: F14 held for 1.5 s sent `Activated` 36 times, then `Deactivated` once.
    #[test]
    fn a_key_that_is_held_counts_once() {
        let mut held = Held::default();
        let began = Instant::now();
        let at = |ms| began.checked_add(Duration::from_millis(ms)).unwrap();
        assert!(held.pressed("f14", at(0)));
        assert!((1..36).all(|n| !held.pressed("f14", at(500 + n * 28))));
        assert!(held.pressed("f16", at(1_400)));
        held.released("f14");
        assert!(held.pressed("f14", at(1_600)));
        // Nobody said that it was let go.
        assert!(held.pressed("f14", at(9_000)));
    }
}
