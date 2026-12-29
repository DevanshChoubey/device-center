//! Typing through the desktop's `RemoteDesktop` portal (Wayland; version 2, which can remember the person's leave).
//!
//! The desktop asks once, in its own window. What it gives back is a token for one more session, kept in a file; each
//! session gives a new one. A session is open only while an action plays: GNOME shows a sharing sign as long as it is.
//!
//! The keys go over the socket the portal hands out, in the EI protocol (`reis`): it tells the keyboard layout, which of the
//! layouts is in use and which keys are held, and the plain calls of the portal do not. GNOME leaves out a letter that the
//! layout lacks and gives no error, so the layout is read first.
//!
//! The pointer has a leave of its own, with a token of its own, so that a person who only wants to type gives no more than that. It is asked
//! together with the keyboard: only that says whether Ctrl or Shift is held, which would make another click of it.

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use dc_core::input_keys::KeyStroke;
use dc_core::pointer::{ClickButton, PointerStep, WheelWay};
use reis::PendingRequestResult;
use reis::ei::{self, button::ButtonState, keyboard::KeyState};
use reis::enumflags2::BitFlags;
use reis::event::{DeviceCapability, EiEvent, EiEventConverter};
use reis::handshake::EiHandshaker;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use zbus::{OwnedFd, OwnedObjectPath, Variant};

use super::layout::{Codes, Layout, MAX_LAYOUT, Now, codes_of};
use super::{Hands, Leave, TypeError, Use};
use crate::DesktopError;
use crate::xdp::{Fault, Options, Patience, Portals, fault_of};

const REMOTE: &str = "org.freedesktop.portal.RemoteDesktop";
/// The first version with a token to come back with.
const VERSION: u32 = 2;
/// Of the kinds of devices, the keyboard.
const KEYBOARD: u32 = 1;
/// And the pointer.
///
/// derived-doc: <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html>, `AvailableDeviceTypes`, read
/// 2026-12-29.
const POINTER: u32 = 2;
/// The buttons, as Linux numbers them.
///
/// derived-upstream: torvalds/linux v6.12, include/uapi/linux/input-event-codes.h: `BTN_LEFT`, `BTN_RIGHT`, `BTN_MIDDLE`.
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const MIDDLE: u32 = 0x112;
/// One step of the wheel (`ei_scroll.scroll_discrete`), to the right or down.
const NOTCH: i32 = 120;
/// The leave stays until the person takes it back.
const UNTIL_REVOKED: u32 = 2;
/// The files of the two leaves in the app's data folder.
const FILE: &str = "typing-leave";
const POINTER_FILE: &str = "pointer-leave";
/// The most a token has.
const MAX_TOKEN: usize = 4096;
/// How long the desktop may take to hand over a keyboard, and for one answer.
const READY: Duration = Duration::from_secs(5);
/// The time after the keyboard is there in which the desktop says what is held. It comes at once.
const SETTLE: Duration = Duration::from_millis(30);
/// Shift, Control, Alt (Mod1), the logo key (Mod4) and `AltGr` (Mod5) in the masks of a layout.
const HELD: u32 = 1 | 1 << 2 | 1 << 3 | 1 << 6 | 1 << 7;

const fn file(of: Use) -> &'static str {
    match of {
        Use::Keys => FILE,
        Use::Pointer => POINTER_FILE,
    }
}

const fn devices(of: Use) -> u32 {
    match of {
        Use::Keys => KEYBOARD,
        Use::Pointer => KEYBOARD | POINTER,
    }
}

impl From<Fault> for TypeError {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::NotOffered | Fault::NotInstalled => Self::NotOffered,
            Fault::Dismissed | Fault::GaveUp => Self::NotAllowed,
            Fault::Desktop(error) => Self::Desktop(error),
        }
    }
}

fn token(dir: &Path, of: Use) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(file(of))).ok()?;
    let token = text.trim();
    (!token.is_empty() && token.len() <= MAX_TOKEN).then(|| token.to_owned())
}

/// Keeps the token, or forgets the one that was used up.
fn keep(dir: &Path, of: Use, token: Option<&str>) {
    let path = dir.join(file(of));
    let kept = match token {
        None => std::fs::remove_file(&path),
        Some(token) => write(&path, token),
    };
    if let Err(error) = kept
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(kind = ?error.kind(), "the leave to type was not kept: the desktop will ask again");
    }
}

fn write(path: &Path, token: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    options.open(path)?.write_all(token.as_bytes())
}

/// Whether the desktop lets apps type, and whether the person has allowed it before.
pub(super) fn leave(dir: &Path, of: Use) -> Leave {
    let offered = Portals::connect().and_then(|p| p.version(REMOTE));
    match offered {
        Ok(version) if version >= VERSION && token(dir, of).is_some() => Leave::Given,
        Ok(version) if version >= VERSION => Leave::ToAsk,
        Ok(_) | Err(_) => Leave::NotOffered,
    }
}

/// Forgets the tokens, and with them the leaves.
pub(super) fn forget(dir: &Path) {
    keep(dir, Use::Keys, None);
    keep(dir, Use::Pointer, None);
}

/// Asks the person, in the desktop's window. It takes as long as they do.
pub(super) fn ask(dir: &Path, of: Use) -> Result<(), TypeError> {
    keep(dir, of, None);
    let session = Session::open(dir, of, &Patience::Endless)?;
    drop(session);
    // Without a token the person did not let the desktop remember it, and it would ask at every press.
    token(dir, of).map(|_| ()).ok_or(TypeError::NotAllowed)
}

/// A session in which this app may type.
struct Session {
    portals: Portals,
    handle: OwnedObjectPath,
}

impl Session {
    /// The session, and how long the desktop took to start it.
    fn open(dir: &Path, of: Use, patience: &Patience) -> Result<(Self, Duration), TypeError> {
        let portals = Portals::connect()?;
        if portals.version(REMOTE)? < VERSION {
            return Err(TypeError::NotOffered);
        }
        let handle = portals.session(REMOTE, patience)?;
        let session = Self { portals, handle };
        let remote = session.portals.portal(REMOTE)?;
        let used = token(dir, of);
        session
            .portals
            .request_for(patience, "SelectDevices", |mut options| {
                options.insert("types", Variant::from(devices(of)));
                options.insert("persist_mode", Variant::from(UNTIL_REVOKED));
                if let Some(token) = &used {
                    options.insert("restore_token", Variant::from(token.clone()));
                }
                let args = (&session.handle, options);
                remote.call_method("SelectDevices", &args).map(drop)
            })?;
        // A token is good for one session, also for one that is refused.
        let began = Instant::now();
        let started = session.portals.request_for(patience, "Start", |options| {
            let args = (&session.handle, "", options);
            remote.call_method("Start", &args).map(drop)
        });
        let took = began.elapsed();
        let results = started.inspect_err(|_| keep(dir, of, None))?;
        let new = results.get("restore_token");
        let new = new.and_then(|v| String::try_from(v.try_clone().ok()?).ok());
        keep(dir, of, new.as_deref());
        let given = results.get("devices");
        let given = given.and_then(|v| u32::try_from(v.try_clone().ok()?).ok());
        if given.unwrap_or(0) & devices(of) != devices(of) {
            keep(dir, of, None);
            return Err(TypeError::NotAllowed);
        }
        Ok((session, took))
    }

    fn socket(&self) -> Result<UnixStream, TypeError> {
        let args = (&self.handle, Options::new());
        let remote = self.portals.portal(REMOTE)?;
        let answer = remote.call_method("ConnectToEIS", &args);
        let answer = answer.map_err(|e| TypeError::from(fault_of(&e)))?;
        let fd: OwnedFd = answer.body().deserialize().map_err(|e| broken(&e))?;
        Ok(UnixStream::from(std::os::fd::OwnedFd::from(fd)))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.portals.close(&self.handle);
    }
}

fn broken(error: &dyn std::fmt::Display) -> TypeError {
    DesktopError::Refused(format!("the desktop's keyboard: {error}")).into()
}

/// Whether the desktop took so long to start a session that it must have shown its window: nothing else says that. A person
/// needs longer to click, and a computer that is slower than that only has to be asked again.
///
/// observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: with a leave, opening a session and typing three letters took 0.15 s.
fn was_asked(took: Duration) -> bool {
    took >= Duration::from_secs(1)
}

/// The keyboard the desktop lends.
pub(super) struct Lent {
    // Dropped in this order: the keyboard's connection, then the session.
    keyboard: Keyboard,
    _session: Session,
}

impl Lent {
    /// Opens a session with the leave the person gave before.
    /// A window of the desktop, which can come up now, is waited for as long as `patience` says.
    pub(super) fn take(dir: &Path, of: Use, patience: &Patience) -> Result<Self, TypeError> {
        if token(dir, of).is_none() {
            return Err(TypeError::NotAllowed);
        }
        let (session, took) = Session::open(dir, of, patience)?;
        if was_asked(took) {
            return Err(TypeError::Asked);
        }
        Ok(Self {
            keyboard: Keyboard::connect(session.socket()?, of)?,
            _session: session,
        })
    }
}

/// The other end of the socket.
struct Keyboard {
    context: ei::Context,
    events: EiEventConverter,
    device: reis::event::Device,
    keys: ei::Keyboard,
    layout: Layout,
    /// What moves and clicks the pointer; empty for typing.
    mouse: Vec<reis::event::Device>,
    now: Now,
    held: u32,
    began: Instant,
    gone: bool,
}

/// What has been seen of the keyboard while it is set up.
#[derive(Default)]
struct Seen {
    pointer: bool,
    device: Option<reis::event::Device>,
    resumed: bool,
    /// Those with something of a mouse, and the ones among them that can be used.
    others: Vec<reis::event::Device>,
    ready: Vec<reis::event::Device>,
    now: Now,
    held: u32,
}

impl Keyboard {
    fn connect(socket: UnixStream, of: Use) -> Result<Self, TypeError> {
        let until = Instant::now().checked_add(READY);
        let until = until.unwrap_or_else(Instant::now);
        let context = ei::Context::new(socket).map_err(|e| broken(&e))?;
        let mut events = greet(&context, until)?;
        let mut seen = Seen {
            pointer: of == Use::Pointer,
            ..Seen::default()
        };
        while !seen.is_enough() {
            pump(&context, &mut events, until)?;
            while let Some(event) = events.next_event() {
                seen.take(event)?;
            }
            context.flush().map_err(|e| broken(&e))?;
        }
        let device = seen.device.ok_or(TypeError::NotOffered)?;
        let keys = device.interface::<ei::Keyboard>();
        let layout = device.keymap().and_then(read_layout);
        let mut keyboard = Self {
            keys: keys.ok_or(TypeError::NotOffered)?,
            layout: layout.ok_or_else(|| broken(&"no keyboard layout"))?,
            context,
            events,
            device,
            mouse: seen.ready,
            now: seen.now,
            held: seen.held,
            began: Instant::now(),
            gone: false,
        };
        keyboard.look(SETTLE)?;
        let serial = keyboard.events.connection().serial();
        for device in std::iter::once(&keyboard.device).chain(&keyboard.mouse) {
            device.device().start_emulating(serial, 0);
        }
        keyboard.flush()?;
        Ok(keyboard)
    }

    fn flush(&self) -> Result<(), TypeError> {
        self.context.flush().map_err(|e| broken(&e))
    }

    /// Takes in what the desktop says within `wait`.
    fn look(&mut self, wait: Duration) -> Result<(), TypeError> {
        let until = Instant::now().checked_add(wait);
        let until = until.unwrap_or_else(Instant::now);
        while ready(&self.context, until)? {
            pump(&self.context, &mut self.events, until)?;
            while let Some(event) = self.events.next_event() {
                self.take(event)?;
            }
        }
        if self.gone {
            return Err(broken(&"it was taken back"));
        }
        Ok(())
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the many events of the protocol, an enum of another crate"
    )]
    fn take(&mut self, event: EiEvent) -> Result<(), TypeError> {
        match event {
            EiEvent::KeyboardModifiers(m) => {
                self.held = m.depressed;
                self.now = now_of(&m);
            }
            EiEvent::DevicePaused(d) if self.uses(&d.device) => self.gone = true,
            EiEvent::DeviceRemoved(d) if self.uses(&d.device) => self.gone = true,
            EiEvent::Disconnected(_) => return Err(broken(&"it was taken back")),
            // Other devices, and what only a listener gets.
            _ => {}
        }
        Ok(())
    }

    fn uses(&self, device: &reis::event::Device) -> bool {
        *device == self.device || self.mouse.contains(device)
    }

    fn send(&self, code: u16, state: KeyState) -> Result<(), TypeError> {
        self.keys.key(code.into(), state);
        self.frame(&self.device)
    }

    /// Says that what was sent to `device` belongs together.
    fn frame(&self, device: &reis::event::Device) -> Result<(), TypeError> {
        let time = u64::try_from(self.began.elapsed().as_micros()).unwrap_or(u64::MAX);
        let serial = self.events.connection().serial();
        device.device().frame(serial, time);
        self.flush()
    }

    /// Has the first part of the mouse that can do it do something.
    fn with<T: ei::Interface>(&self, does: impl FnOnce(&T)) -> Result<(), TypeError> {
        let mut parts = self.mouse.iter();
        let part = parts.find_map(|d| Some((d, d.interface::<T>()?)));
        let (device, interface) = part.ok_or(TypeError::NotOffered)?;
        does(&interface);
        self.frame(device)
    }

    fn click(&self, button: ClickButton, state: ButtonState) -> Result<(), TypeError> {
        let code = match button {
            ClickButton::Left => LEFT,
            ClickButton::Middle => MIDDLE,
            ClickButton::Right => RIGHT,
        };
        self.with::<ei::Button>(|b| b.button(code, state))
    }

    fn turn(&self, way: WheelWay) -> Result<(), TypeError> {
        let (x, y) = match way {
            WheelWay::Up => (0, -NOTCH),
            WheelWay::Down => (0, NOTCH),
            WheelWay::Left => (-NOTCH, 0),
            WheelWay::Right => (NOTCH, 0),
        };
        self.with::<ei::Scroll>(|s| s.scroll_discrete(x, y))
    }

    /// Waits until the desktop has taken all that was sent.
    fn finish(&mut self) -> Result<(), TypeError> {
        let done = std::rc::Rc::new(std::cell::Cell::new(false));
        let set = std::rc::Rc::clone(&done);
        let serial = self.events.connection().serial();
        for device in std::iter::once(&self.device).chain(&self.mouse) {
            device.device().stop_emulating(serial);
        }
        let asked = self.events.connection().connection().sync(1);
        self.events
            .add_callback_handler(asked, move |_| set.set(true));
        self.flush()?;
        let until = Instant::now().checked_add(Duration::from_secs(1));
        let until = until.unwrap_or_else(Instant::now);
        while !done.get() {
            pump(&self.context, &mut self.events, until)?;
        }
        Ok(())
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        // The session is closed next. What still waits in the socket would be lost with it.
        if self.finish().is_err() {
            tracing::debug!("the desktop did not say that it took the last keys");
        }
    }
}

/// What a mouse has: it moves the pointer from where it is, has buttons and a wheel. A desktop can give it in parts.
const MOUSE: [DeviceCapability; 3] = [
    DeviceCapability::Pointer,
    DeviceCapability::Button,
    DeviceCapability::Scroll,
];

impl Seen {
    /// Whether all that is needed is there.
    fn is_enough(&self) -> bool {
        let has = |c: DeviceCapability| self.ready.iter().any(|d| d.has_capability(c));
        let mouse = !self.pointer || MOUSE.into_iter().all(has);
        self.resumed && self.device.is_some() && mouse
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the many events of the protocol, an enum of another crate"
    )]
    fn take(&mut self, event: EiEvent) -> Result<(), TypeError> {
        match event {
            EiEvent::SeatAdded(added) => {
                let mut wanted = DeviceCapability::Keyboard.into();
                if self.pointer {
                    wanted |= MOUSE.into_iter().collect::<BitFlags<_>>();
                }
                added.seat.bind_capabilities(wanted);
            }
            EiEvent::DeviceAdded(added) => {
                if added.device.has_capability(DeviceCapability::Keyboard) {
                    self.device = Some(added.device);
                    self.resumed = false;
                } else if self.pointer && MOUSE.iter().any(|c| added.device.has_capability(*c)) {
                    self.others.push(added.device);
                }
            }
            EiEvent::DeviceResumed(resumed) => {
                self.resumed |= self.device.as_ref() == Some(&resumed.device);
                if self.others.contains(&resumed.device) && !self.ready.contains(&resumed.device) {
                    self.ready.push(resumed.device);
                }
            }
            EiEvent::KeyboardModifiers(m) => {
                self.held = m.depressed;
                self.now = now_of(&m);
            }
            EiEvent::Disconnected(_) => return Err(broken(&"it was not lent")),
            // Other devices, and what only a listener gets.
            _ => {}
        }
        Ok(())
    }
}

fn now_of(m: &reis::event::KeyboardModifiers) -> Now {
    Now {
        group: m.group,
        locked: m.locked,
    }
}

/// The greetings of the protocol.
fn greet(context: &ei::Context, until: Instant) -> Result<EiEventConverter, TypeError> {
    let name = "Device Center";
    let mut hands = EiHandshaker::new(name, ei::handshake::ContextType::Sender);
    loop {
        while let Some(event) = context.pending_event() {
            let PendingRequestResult::Request(event) = event else {
                return Err(broken(&"an answer that is not understood"));
            };
            if let Some(done) = hands.handle_event(event).map_err(|e| broken(&e))? {
                return Ok(EiEventConverter::new(context, done));
            }
        }
        context.flush().map_err(|e| broken(&e))?;
        read(context, until)?;
    }
}

/// Whether there is something to read before `until`.
fn ready(context: &ei::Context, until: Instant) -> Result<bool, TypeError> {
    let left = until.saturating_duration_since(Instant::now());
    let left = Timespec::try_from(left).map_err(|e| broken(&e))?;
    let mut fds = [PollFd::new(context, PollFlags::IN)];
    match poll(&mut fds, Some(&left)) {
        Ok(n) => Ok(n > 0),
        Err(rustix::io::Errno::INTR) => Ok(false),
        Err(error) => Err(broken(&error)),
    }
}

fn read(context: &ei::Context, until: Instant) -> Result<(), TypeError> {
    if !ready(context, until)? {
        return if Instant::now() >= until {
            Err(broken(&"no answer in time"))
        } else {
            Ok(())
        };
    }
    match context.read() {
        Ok(0) => Err(broken(&"it was taken back")),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
        Err(error) => Err(broken(&error)),
    }
}

/// Hands what has come to `events`; when that is nothing, reads once first. What came together with the greetings is there
/// already, and waiting for more would wait in vain.
fn pump(
    context: &ei::Context,
    events: &mut EiEventConverter,
    until: Instant,
) -> Result<(), TypeError> {
    if !hand_over(context, events)? {
        read(context, until)?;
        hand_over(context, events)?;
    }
    Ok(())
}

/// Whether there was anything.
fn hand_over(context: &ei::Context, events: &mut EiEventConverter) -> Result<bool, TypeError> {
    let mut any = false;
    while let Some(event) = context.pending_event() {
        any = true;
        match event {
            PendingRequestResult::Request(event) => {
                events.handle_event(event).map_err(|e| broken(&e))?;
            }
            // About something that is gone already.
            PendingRequestResult::InvalidObject(_) => {}
            PendingRequestResult::ParseError(error) => return Err(broken(&error)),
        }
    }
    Ok(any)
}

fn read_layout(keymap: &reis::event::Keymap) -> Option<Layout> {
    let size = usize::try_from(keymap.size).ok()?;
    if keymap.type_ != ei::keyboard::KeymapType::Xkb || size > MAX_LAYOUT {
        return None;
    }
    // From its start, wherever another reader of the same file left off.
    let mut text = vec![0_u8; size];
    let mut at = 0_usize;
    while let Some(rest) = text.get_mut(at..).filter(|r| !r.is_empty()) {
        let offset = u64::try_from(at).ok()?;
        match rustix::io::pread(&keymap.fd, rest, offset).ok()? {
            0 => break,
            n => at = at.saturating_add(n),
        }
    }
    Layout::read(text.get(..at)?)
}

/// Keys, or something of the mouse.
pub(super) enum Stroke {
    Keys(Codes),
    Pointer(PointerStep),
}

impl Hands for Lent {
    type Stroke = Stroke;

    fn letters(&mut self, text: &str) -> Result<Vec<Stroke>, TypeError> {
        let keyboard = &self.keyboard;
        let codes = text.chars().map(|c| {
            let codes = keyboard.layout.letter(c, keyboard.now);
            codes.map(Stroke::Keys).ok_or(TypeError::Layout)
        });
        codes.collect()
    }

    fn key(&mut self, key: KeyStroke) -> Result<Stroke, TypeError> {
        codes_of(key).map(Stroke::Keys)
    }

    fn pointer(&mut self, step: PointerStep) -> Result<Stroke, TypeError> {
        Ok(Stroke::Pointer(step))
    }

    fn held(&mut self) -> Result<bool, TypeError> {
        self.keyboard.look(Duration::ZERO)?;
        Ok(self.keyboard.held & HELD != 0)
    }

    fn down(&mut self, stroke: &Stroke) -> Result<(), TypeError> {
        // What the desktop said meanwhile is taken in, so that its socket never fills up.
        self.keyboard.look(Duration::ZERO)?;
        match stroke {
            Stroke::Keys(codes) => {
                let mut all = codes.held.iter().chain(&codes.key);
                all.try_for_each(|code| self.keyboard.send(*code, KeyState::Press))
            }
            Stroke::Pointer(PointerStep::Click(button)) => {
                self.keyboard.click(*button, ButtonState::Press)
            }
            Stroke::Pointer(PointerStep::Wheel(way)) => self.keyboard.turn(*way),
            Stroke::Pointer(PointerStep::Move(right, down)) => {
                let (x, y) = (f32::from(*right), f32::from(*down));
                self.keyboard
                    .with::<ei::Pointer>(|p| p.motion_relative(x, y))
            }
        }
    }

    fn up(&mut self, stroke: &Stroke) -> Result<(), TypeError> {
        match stroke {
            Stroke::Keys(codes) => {
                let mut all = codes.key.iter().chain(codes.held.iter().rev());
                all.try_for_each(|code| self.keyboard.send(*code, KeyState::Released))
            }
            Stroke::Pointer(PointerStep::Click(button)) => {
                self.keyboard.click(*button, ButtonState::Released)
            }
            Stroke::Pointer(PointerStep::Wheel(_) | PointerStep::Move(..)) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_kept_for_this_user_only_and_forgotten_again() {
        use std::os::unix::fs::PermissionsExt as _;
        for of in [Use::Keys, Use::Pointer] {
            let dir = tempfile::tempdir().unwrap();
            let data = dir.path().join("data");
            assert_eq!(token(&data, of), None);
            keep(&data, of, Some("7a6c"));
            assert_eq!(token(&data, of).as_deref(), Some("7a6c"));
            let mode = std::fs::metadata(data.join(file(of)))
                .unwrap()
                .permissions();
            assert_eq!(mode.mode() & 0o777, 0o600);
            keep(&data, of, None);
            assert_eq!(token(&data, of), None);
            // Nothing is asked of a desktop without one.
            assert_eq!(
                Lent::take(&data, of, &Patience::Endless).err(),
                Some(TypeError::NotAllowed)
            );
        }
    }

    #[test]
    fn nothing_is_typed_for_a_press_that_opened_a_window() {
        assert!(!was_asked(Duration::from_millis(300)));
        assert!(was_asked(Duration::from_secs(3)));
    }
}
