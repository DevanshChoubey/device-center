//! Shortcuts whose keys the app records and the system accepts (Windows, macOS): which keys each
//! action has, kept in step with what the system registered. The system calls are a
//! [`NativeHotKeys`]; tests use fakes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{
    Action, ActionKey, Bound, Held, Key, Keys, Mods, ShortcutBackend, ShortcutError, ShortcutEvent,
    ShortcutRequest, ShortcutSink, Style, Trigger,
};
use crate::DesktopError;

/// Called with the number of the hot key pressed. Must not block.
pub type PressFn = Arc<dyn Fn(u32) + Send + Sync>;

/// The system's hot keys. Blocking calls; the desktop thread makes them.
pub trait NativeHotKeys: Send {
    /// Gets ready; each later press is reported to `on_press` with its number.
    ///
    /// # Errors
    /// When the system's hot keys cannot be used.
    fn start(&mut self, on_press: PressFn) -> Result<(), ShortcutError>;

    /// Registers `keys` under `number`.
    ///
    /// # Errors
    /// [`ShortcutError::Used`] when the system says another app holds them (Windows),
    /// [`ShortcutError::NotAccepted`] when it refuses without saying why.
    fn register(&mut self, number: u32, keys: Keys) -> Result<(), ShortcutError>;

    /// Takes away what is registered under `number`, if anything.
    fn unregister(&mut self, number: u32);

    /// Takes every hot key away and stops.
    fn stop(&mut self);
}

/// A [`ShortcutBackend`] over the system's hot keys.
pub struct OwnKeys<N> {
    native: N,
    keys: BTreeMap<Action, Keys>,
    /// The keys of actions the system accepted.
    actions: BTreeSet<ActionKey>,
    sink: Option<ShortcutSink>,
    started: bool,
}

impl<N: NativeHotKeys> OwnKeys<N> {
    /// Over `native`; nothing is asked of the system until [`ShortcutBackend::start`].
    pub fn new(native: N) -> Self {
        Self {
            native,
            keys: BTreeMap::new(),
            actions: BTreeSet::new(),
            sink: None,
            started: false,
        }
    }

    fn bound(&self) -> Bound {
        Bound {
            style: Style::Own,
            triggers: self
                .keys
                .iter()
                .map(|(action, keys)| (*action, Trigger::Keys(*keys)))
                .collect(),
            action_keys: self.actions.clone(),
            may_forget: false,
        }
    }

    fn set(&mut self, action: Action, keys: Option<Keys>) -> Result<Bound, ShortcutError> {
        if !self.started {
            return Err(DesktopError::NotOnThisSystem.into());
        }
        let old = self.keys.get(&action).copied();
        if old == keys {
            return Ok(self.bound());
        }
        if let Some(new) = keys
            && self.keys.iter().any(|(a, k)| *a != action && *k == new)
        {
            return Err(ShortcutError::Twice);
        }
        let number = action.number();
        if old.is_some() {
            self.native.unregister(number);
            self.keys.remove(&action);
        }
        if let Some(new) = keys {
            if let Err(error) = self.native.register(number, new) {
                // The keys it had stay, if the system takes them back.
                if let Some(old) = old
                    && self.native.register(number, old).is_ok()
                {
                    self.keys.insert(action, old);
                }
                return Err(error);
            }
            self.keys.insert(action, new);
        }
        Ok(self.bound())
    }
}

impl<N: NativeHotKeys> OwnKeys<N> {
    /// Has exactly these keys of actions, as far as the system accepts them.
    fn set_actions(&mut self, wanted: &[(ActionKey, String)]) -> Result<Bound, ShortcutError> {
        if !self.started {
            return Err(DesktopError::NotOnThisSystem.into());
        }
        let wanted: BTreeSet<ActionKey> = wanted.iter().map(|(key, _)| *key).collect();
        let native = &mut self.native;
        self.actions.retain(|key| {
            let stays = wanted.contains(key);
            if !stays {
                native.unregister(key.hot_key());
            }
            stays
        });
        for key in wanted {
            if self.actions.contains(&key) {
                continue;
            }
            match self.native.register(key.hot_key(), keys_of(key)) {
                Ok(()) => {
                    self.actions.insert(key);
                }
                Err(error) => {
                    tracing::debug!(%error, "the system did not give a key for an action");
                }
            }
        }
        Ok(self.bound())
    }
}

/// The key of an action as the system registers it.
fn keys_of(key: ActionKey) -> Keys {
    let mods = Mods {
        ctrl: key.held() == Held::Ctrl,
        shift: key.held() == Held::Shift,
        ..Mods::default()
    };
    Keys {
        mods,
        key: Key::Function(key.number()),
    }
}

impl<N: NativeHotKeys> ShortcutBackend for OwnKeys<N> {
    fn start(&mut self, sink: ShortcutSink) {
        let presses = Arc::clone(&sink);
        let on_press: PressFn = Arc::new(move |number| {
            if let Some(action) = Action::from_number(number) {
                presses(ShortcutEvent::Pressed(action));
            } else if let Some(key) = ActionKey::of_hot_key(number) {
                presses(ShortcutEvent::ActionPressed(key));
            }
        });
        let ready = self
            .native
            .start(on_press)
            .map(|()| Bound::none(Style::Own));
        self.started = ready.is_ok();
        sink(ShortcutEvent::Ready(ready));
        self.sink = Some(sink);
    }

    fn ask(&mut self, request: ShortcutRequest) {
        let number = request.request();
        let result = match request {
            // The desktop does not choose here: the app records the keys.
            ShortcutRequest::Choose { .. } => Err(DesktopError::NotOnThisSystem.into()),
            ShortcutRequest::Set { action, keys, .. } => self.set(action, keys),
            ShortcutRequest::Actions { keys, .. } | ShortcutRequest::Restore { keys, .. } => {
                self.set_actions(&keys)
            }
        };
        if let Err(error) = &result {
            tracing::debug!(%error, "a shortcut was not set");
        }
        if let Some(sink) = &self.sink {
            sink(ShortcutEvent::Answer {
                request: number,
                result,
            });
        }
    }

    fn stop(&mut self) {
        if self.started {
            for action in std::mem::take(&mut self.keys).into_keys() {
                self.native.unregister(action.number());
            }
            for key in std::mem::take(&mut self.actions) {
                self.native.unregister(key.hot_key());
            }
            self.native.stop();
            self.started = false;
        }
    }
}
