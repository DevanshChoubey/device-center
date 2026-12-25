//! Global shortcuts (feature 8; design/mock/index.html `fSettings`, scenes `keys`…`keys-forget`,
//! gap G122): keys that work while another app has the focus, for the actions of [`Action`] only.
//!
//! - Linux: the desktop's `GlobalShortcuts` portal (`portal`). The desktop asks the user for the
//!   keys in its own window and may change them, so what it returns is what is shown
//!   ([`Style::Desktop`]). A desktop without the portal answers [`ShortcutError::NotOffered`].
//! - Windows: `RegisterHotKey` on a thread of its own (`dc-desktop-windows`).
//! - macOS: Carbon `RegisterEventHotKey` on the main thread, behind a proxy
//!   ([`main_thread_keys`]). No Accessibility permission is asked for.
//!
//! On Windows and macOS the app records the keys ([`Style::Own`]) and the system accepts or
//! refuses them: only Windows says when another app holds them ([`ShortcutError::Used`]); macOS
//! only says it did not accept them ([`ShortcutError::NotAccepted`]).
//!
//! The keys of the actions a person gives to buttons ([`ActionKey`]) are registered here too: on Linux an app has one set of
//! shortcuts, and binding a part of them would drop the rest.
//!
//! Sensitive actions (ring, forget, reset, firmware, safety features) are not an [`Action`], so
//! they can never be bound. A backend runs its blocking work off the caller's thread and answers
//! through a [`ShortcutSink`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::DesktopError;

mod action_key;
#[cfg(target_os = "macos")]
mod carbon;
#[cfg(target_os = "linux")]
mod keeper;
mod main_thread;
#[cfg(target_os = "linux")]
mod names;
mod own;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(windows)]
mod windows;

pub use action_key::{ActionKey, Held};
pub use main_thread::{KEYS_WAIT, MainHotKeys, MainKeys, MainKeysProxy, main_thread_keys};
pub use own::{NativeHotKeys, OwnKeys, PressFn};
#[cfg(target_os = "linux")]
pub use portal::Portal;

/// What a shortcut does. Only these: nothing sensitive can be bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    /// Next listening mode of the headphones this computer plays to.
    NextMode,
    /// Mute or unmute their microphone.
    Mute,
    /// Disconnect them, or connect the ones used last.
    Connect,
    /// Put on the scene that has the first scene shortcut.
    Scene1,
    /// The second.
    Scene2,
    /// The third.
    Scene3,
}

impl Action {
    /// Every action, in the order Settings lists them.
    pub const ALL: [Action; 6] = [
        Action::NextMode,
        Action::Mute,
        Action::Connect,
        Action::Scene1,
        Action::Scene2,
        Action::Scene3,
    ];

    /// The number of the scene shortcut it is, from 1.
    #[must_use]
    pub fn scene(self) -> Option<u8> {
        match self {
            Action::NextMode | Action::Mute | Action::Connect => None,
            Action::Scene1 => Some(1),
            Action::Scene2 => Some(2),
            Action::Scene3 => Some(3),
        }
    }

    /// The scene shortcut with this number.
    #[must_use]
    pub fn of_scene(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.scene() == Some(number))
    }

    /// Its stable name: the portal's shortcut id and the settings file's key.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Action::NextMode => "next-mode",
            Action::Mute => "mute",
            Action::Connect => "connect",
            Action::Scene1 => "scene-1",
            Action::Scene2 => "scene-2",
            Action::Scene3 => "scene-3",
        }
    }

    /// The action named `id`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    /// What Settings and the desktop's window call it (the mock's row titles).
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Action::NextMode => "Next listening mode",
            Action::Mute => "Mute or unmute the microphone",
            Action::Connect => "Connect or disconnect headphones",
            Action::Scene1 => "Put on the first scene with a shortcut",
            Action::Scene2 => "Put on the second scene with a shortcut",
            Action::Scene3 => "Put on the third scene with a shortcut",
        }
    }

    /// The number a hot key of this action is registered under, from 1.
    #[must_use]
    pub fn number(self) -> u32 {
        match self {
            Action::NextMode => 1,
            Action::Mute => 2,
            Action::Connect => 3,
            Action::Scene1 => 4,
            Action::Scene2 => 5,
            Action::Scene3 => 6,
        }
    }

    /// The action registered under `number`.
    #[must_use]
    pub fn from_number(number: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.number() == number)
    }

    /// The keys the app suggests (the mock's): Ctrl Alt N, M and H, and 1 to 3 for the scenes.
    #[must_use]
    pub fn suggested(self) -> Keys {
        let key = match self {
            Action::NextMode => Key::Letter(b'N'),
            Action::Mute => Key::Letter(b'M'),
            Action::Connect => Key::Letter(b'H'),
            Action::Scene1 => Key::Digit(b'1'),
            Action::Scene2 => Key::Digit(b'2'),
            Action::Scene3 => Key::Digit(b'3'),
        };
        Keys {
            mods: Mods {
                ctrl: true,
                alt: true,
                shift: false,
                logo: false,
            },
            key,
        }
    }
}

/// The modifier keys held with a shortcut. `logo` is Windows' Win key, the Mac's Command key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[expect(clippy::struct_excessive_bools, reason = "four independent keys")]
pub struct Mods {
    /// Control.
    pub ctrl: bool,
    /// Alt (Option on a Mac).
    pub alt: bool,
    /// Shift.
    pub shift: bool,
    /// Win or Command.
    pub logo: bool,
}

/// The key pressed with the modifiers. Only keys every keyboard layout has in the same place
/// are offered: letters, digits and F1 to F12.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// `b'A'` to `b'Z'`.
    Letter(u8),
    /// `b'0'` to `b'9'`.
    Digit(u8),
    /// F1 to F12, by number.
    Function(u8),
}

impl Key {
    /// Whether it is one of the keys offered.
    #[must_use]
    pub fn valid(self) -> bool {
        match self {
            Key::Letter(c) => c.is_ascii_uppercase(),
            Key::Digit(c) => c.is_ascii_digit(),
            Key::Function(n) => (1..=12).contains(&n),
        }
    }

    fn label(self) -> String {
        match self {
            Key::Letter(c) | Key::Digit(c) => char::from(c).to_string(),
            Key::Function(n) => format!("F{n}"),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let upper = text.to_ascii_uppercase();
        let key = match upper.as_bytes() {
            [c] if c.is_ascii_uppercase() => Key::Letter(*c),
            [c] if c.is_ascii_digit() => Key::Digit(*c),
            [b'F', rest @ ..] if !rest.is_empty() => {
                Key::Function(std::str::from_utf8(rest).ok()?.parse().ok()?)
            }
            _ => return None,
        };
        key.valid().then_some(key)
    }
}

/// A shortcut the app records (Windows, macOS): modifiers and a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Keys {
    /// The modifiers.
    pub mods: Mods,
    /// The key.
    pub key: Key,
}

impl Keys {
    /// `mods` with `key`, when they make a shortcut: a key offered, with Control, Alt or the
    /// logo key (Shift alone would take a letter from typing).
    #[must_use]
    pub fn new(mods: Mods, key: Key) -> Option<Self> {
        (key.valid() && (mods.ctrl || mods.alt || mods.logo)).then_some(Self { mods, key })
    }

    /// The keys as Settings draws them, one label per key: `["Ctrl", "Alt", "N"]`.
    #[must_use]
    pub fn labels(self) -> Vec<String> {
        let mut out = Vec::new();
        if self.mods.ctrl {
            out.push("Ctrl".to_owned());
        }
        if self.mods.alt {
            out.push(ALT.to_owned());
        }
        if self.mods.shift {
            out.push("Shift".to_owned());
        }
        if self.mods.logo {
            out.push(LOGO.to_owned());
        }
        out.push(self.key.label());
        out
    }

    /// The keys as the settings file keeps them: `ctrl+alt+n`.
    #[must_use]
    pub fn to_text(self) -> String {
        let mut out = Vec::new();
        for (on, name) in [
            (self.mods.ctrl, "ctrl"),
            (self.mods.alt, "alt"),
            (self.mods.shift, "shift"),
            (self.mods.logo, "logo"),
        ] {
            if on {
                out.push(name.to_owned());
            }
        }
        out.push(self.key.label().to_ascii_lowercase());
        out.join("+")
    }

    /// Reads [`Keys::to_text`]; anything else is `None`.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let mut mods = Mods::default();
        let mut parts: Vec<&str> = text.trim().split('+').collect();
        let key = Key::parse(parts.pop()?)?;
        for part in parts {
            let flag = match part {
                "ctrl" => &mut mods.ctrl,
                "alt" => &mut mods.alt,
                "shift" => &mut mods.shift,
                "logo" => &mut mods.logo,
                _ => return None,
            };
            if *flag {
                return None;
            }
            *flag = true;
        }
        Self::new(mods, key)
    }
}

#[cfg(target_os = "macos")]
const ALT: &str = "Option";
#[cfg(not(target_os = "macos"))]
const ALT: &str = "Alt";
#[cfg(target_os = "macos")]
const LOGO: &str = "Cmd";
#[cfg(windows)]
const LOGO: &str = "Win";
#[cfg(not(any(windows, target_os = "macos")))]
const LOGO: &str = "Super";

/// What a shortcut is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trigger {
    /// Keys the app recorded and the system accepted (Windows, macOS).
    Keys(Keys),
    /// The desktop's own words for the keys it chose (Linux), shown as they are.
    Desktop(String),
}

/// Who chooses the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// The desktop, in its own window (Linux).
    Desktop,
    /// The app records them and the system accepts them (Windows, macOS).
    Own,
}

/// The shortcuts in force, as the system reports them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    /// Who chooses the keys.
    pub style: Style,
    /// Each bound action's keys; an action left out has none.
    pub triggers: BTreeMap<Action, Trigger>,
    /// The keys of actions that are this app's now.
    pub action_keys: BTreeSet<ActionKey>,
    /// The desktop cannot tell this app apart between starts, so it may forget the keys when
    /// the app quits (`keys-forget`).
    pub may_forget: bool,
}

impl Bound {
    /// Nothing bound yet.
    #[must_use]
    pub fn none(style: Style) -> Self {
        Self {
            style,
            triggers: BTreeMap::new(),
            action_keys: BTreeSet::new(),
            may_forget: false,
        }
    }
}

/// Why shortcuts were not set.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShortcutError {
    /// This desktop does not offer global shortcuts to apps (`keys-os`).
    #[error("this desktop does not offer global shortcuts to apps")]
    NotOffered,
    /// This desktop gives keys only to apps that are installed, and it found no desktop file of this one.
    #[error("this desktop gives keys only to apps that are installed")]
    NotInstalled,
    /// Another app holds these keys (Windows says so; `keys-used`).
    #[error("another app already uses these keys")]
    Used,
    /// The system did not accept the keys, and does not say why (macOS; `keys-taken`).
    #[error("the system did not accept these keys")]
    NotAccepted,
    /// Another of this app's shortcuts already has these keys (`keys-twice`).
    #[error("another shortcut of this app has these keys")]
    Twice,
    /// The desktop's window was closed without setting keys (`keys-refused`).
    #[error("the desktop did not set any keys")]
    Dismissed,
    /// The desktop or the system failed.
    #[error(transparent)]
    Desktop(#[from] DesktopError),
}

/// What the app asks of the shortcuts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutRequest {
    /// Ask the desktop to choose the keys, in its window (Linux).
    Choose {
        /// The app's number for this request, given back with the answer.
        request: u64,
    },
    /// Bind `action` to `keys`, or unbind it (`None`) (Windows, macOS).
    Set {
        /// The app's number for this request, given back with the answer.
        request: u64,
        /// The action.
        action: Action,
        /// The keys, or none.
        keys: Option<Keys>,
    },
    /// These are the keys that actions need now, each with the name of its action for the desktop's window; those of before
    /// that are not among them are given back. The answer has the ones that are this app's
    /// ([`Bound::action_keys`]): on Windows and macOS one that another app holds is left out.
    Actions {
        /// The app's number for this request, given back with the answer.
        request: u64,
        /// The keys.
        keys: Vec<(ActionKey, String)>,
    },
    /// The same at the start of the app, with whether the person has chosen the other shortcuts before (Linux). A desktop
    /// that keeps them does not ask again.
    Restore {
        /// The app's number for this request, given back with the answer.
        request: u64,
        /// The shortcuts that the person was asked for before.
        actions: Vec<Action>,
        /// The keys of actions.
        keys: Vec<(ActionKey, String)>,
    },
}

impl ShortcutRequest {
    /// The request's number.
    #[must_use]
    pub fn request(&self) -> u64 {
        match self {
            Self::Choose { request }
            | Self::Set { request, .. }
            | Self::Actions { request, .. }
            | Self::Restore { request, .. } => *request,
        }
    }
}

/// What the shortcuts report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutEvent {
    /// Started: what is bound now, or why there are no shortcuts. Sent once.
    Ready(Result<Bound, ShortcutError>),
    /// The answer to a [`ShortcutRequest`]: what is bound now, or why the change did not take.
    Answer {
        /// The request's number.
        request: u64,
        /// What is bound after it, or why it did not take.
        result: Result<Bound, ShortcutError>,
    },
    /// A shortcut was pressed.
    Pressed(Action),
    /// The key of an action was pressed. A key that is held counts once.
    ActionPressed(ActionKey),
    /// The desktop changed what is bound by itself.
    Changed(Bound),
}

/// Where a backend reports. A press never blocks (it may come from the
/// main thread); the other events may wait for room, so they are sent only from threads that
/// may wait.
pub type ShortcutSink = Arc<dyn Fn(ShortcutEvent) + Send + Sync>;

/// One way to have global shortcuts. Blocking work happens on the backend's own thread, or on
/// the desktop thread that calls it, never on the app's UI thread.
pub trait ShortcutBackend: Send {
    /// Starts, and reports [`ShortcutEvent::Ready`] to `sink`, with every later event.
    fn start(&mut self, sink: ShortcutSink);

    /// Asks for a change, answered with [`ShortcutEvent::Answer`].
    fn ask(&mut self, request: ShortcutRequest);

    /// Takes every shortcut away.
    fn stop(&mut self);
}

/// This system's shortcuts: the portal on Linux, hot keys on Windows; on macOS the given
/// `main` proxy to the main thread (from [`main_thread_keys`]). Nothing is asked of the system
/// here.
#[must_use]
pub fn for_this_system(main: Option<MainKeysProxy>) -> Option<Box<dyn ShortcutBackend>> {
    #[cfg(target_os = "linux")]
    {
        drop(main);
        Some(Box::new(Portal::new()))
    }
    #[cfg(windows)]
    {
        drop(main);
        Some(Box::new(OwnKeys::new(windows::WindowsHotKeys::default())))
    }
    #[cfg(target_os = "macos")]
    {
        main.map(|proxy| Box::new(OwnKeys::new(proxy)) as Box<dyn ShortcutBackend>)
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        drop(main);
        None
    }
}

/// The main-thread end of the macOS shortcuts and the proxy the desktop thread uses; `None`
/// elsewhere. `wake` gets the main thread's loop to call [`MainKeys::pump`].
#[must_use]
pub fn main_thread_for_this_system(
    wake: crate::service::Wake,
) -> (Option<MainKeysProxy>, Option<MainKeys>) {
    #[cfg(target_os = "macos")]
    {
        let (proxy, host) = main_thread_keys(
            Box::new(|| Box::new(carbon::CarbonHotKeys::default()) as Box<dyn MainHotKeys>),
            wake,
            KEYS_WAIT,
        );
        (Some(proxy), Some(host))
    }
    #[cfg(not(target_os = "macos"))]
    {
        drop(wake);
        (None, None)
    }
}

#[cfg(test)]
mod tests;
