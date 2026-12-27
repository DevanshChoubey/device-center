//! Which shortcuts this app has at the desktop's portal, over its sessions.
//!
//! What GNOME does shapes this (observed: GNOME Shell 51.0, xdg-desktop-portal 1.21.1 and its GNOME part 51.0 of Ubuntu
//! 26.10, 2026-12-25): a session starts with nothing, also when the person chose keys before; it takes one bind, and
//! refuses a second; a bind of what was chosen before asks nobody, so its window for choosing comes only once; and a window
//! that is closed leaves the session with nothing. The keys that are left out of a bind are given back. A key the person took
//! away on the desktop's own page stays away when it is bound again.

use std::collections::BTreeSet;

use super::{Action, ActionKey, Bound, ShortcutError, Style};

/// What the portal calls a shortcut, and what the person reads in the desktop's window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Wanted {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) trigger: String,
}

/// The sessions of the portal.
pub(super) trait Sessions {
    /// Opens a new session in the place of the one there is, which ends first.
    fn renew(&mut self) -> Result<(), ShortcutError>;

    /// What the session has.
    fn list(&mut self) -> Result<Bound, ShortcutError>;

    /// Binds these, after the person has agreed in the desktop's window, if it asks.
    fn bind(&mut self, wanted: &[Wanted]) -> Result<Bound, ShortcutError>;

    /// Opens the desktop's own page about this app's keys, where the person changes them. Whether it has one.
    fn open_page(&mut self) -> bool;

    /// The name of a key of an action at this desktop.
    fn trigger(&mut self, key: ActionKey) -> String;
}

/// What is wanted of the desktop.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Wish {
    /// The shortcuts of [`Action`] that the person was asked for.
    shortcuts: Vec<Action>,
    /// The keys of actions, each with the name of its action.
    keys: Vec<(ActionKey, String)>,
}

/// Keeps the shortcuts at the desktop as they are wanted.
pub(super) struct Keeper<S> {
    pub(super) sessions: S,
    /// What the person agreed to, as far as it is known. A change that does not take is never in it.
    wish: Wish,
    /// The desktop took the wish: it asks nobody about it.
    agreed: bool,
    /// The session has been bound, so it takes no other bind.
    used: bool,
}

/// What came of a change.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Outcome {
    pub(super) result: Result<Bound, ShortcutError>,
    /// What is bound when the change did not take: not always what was before.
    pub(super) left: Option<Bound>,
}

impl Outcome {
    fn only(result: Result<Bound, ShortcutError>) -> Self {
        Self { result, left: None }
    }
}

impl<S: Sessions> Keeper<S> {
    pub(super) fn new(sessions: S) -> Self {
        Self {
            sessions,
            wish: Wish::default(),
            agreed: false,
            used: false,
        }
    }

    /// The person wants to choose the keys of the shortcuts.
    pub(super) fn choose(&mut self) -> Outcome {
        let listed = self.look();
        // The desktop asks nobody about what it knows, so a bind would change nothing.
        let known = |a: &Action| self.wish.shortcuts.contains(a);
        if self.agreed && Action::ALL.iter().all(known) && self.sessions.open_page() {
            return Outcome::only(listed);
        }
        let keys = self.wish.keys.clone();
        let shortcuts = Action::ALL.to_vec();
        self.change(Wish { shortcuts, keys })
    }

    /// Actions need these keys now. When the person took one of them away on the desktop's page, only they can give it back
    /// there, so the page is opened.
    pub(super) fn actions(&mut self, keys: Vec<(ActionKey, String)>) -> Outcome {
        // By the keys only: an action can have another name since.
        let only = |all: &[(ActionKey, String)]| all.iter().map(|k| k.0).collect::<BTreeSet<_>>();
        let known = self.agreed && only(&self.wish.keys) == only(&keys);
        let listed = self.look();
        let lacks = |b: &Bound| keys.iter().any(|(key, _)| !b.action_keys.contains(key));
        if known && listed.as_ref().is_ok_and(lacks) && self.sessions.open_page() {
            return Outcome::only(listed);
        }
        let shortcuts = self.wish.shortcuts.clone();
        self.change(Wish { shortcuts, keys })
    }

    /// The app starts: what was there before. A desktop that kept it is not asked again, and nothing else is asked for:
    /// nobody expects a window now.
    pub(super) fn restore(
        &mut self,
        shortcuts: Vec<Action>,
        keys: Vec<(ActionKey, String)>,
    ) -> Outcome {
        self.wish = Wish { shortcuts, keys };
        let asked = self.wish.clone();
        let listed = self.look();
        // A key the desktop kept although no action has it goes.
        self.wish.keys = asked.keys;
        let has_all = listed.as_ref().is_ok_and(|bound| {
            let has = |a: &Action| bound.triggers.contains_key(a);
            let keys = self.wish.keys.iter();
            let mut keys = keys.map(|(k, _)| bound.action_keys.contains(k));
            keys.all(|has| has) && asked.shortcuts.iter().all(has)
        });
        if has_all {
            self.agreed = true;
            return Outcome::only(listed);
        }
        let result = self.bind();
        self.agreed = result.is_ok();
        if result != Err(ShortcutError::Dismissed) {
            // It may work the next time, so nothing is forgotten.
            return Outcome::only(result);
        }
        // One that the desktop does not know, as a key from another computer, took all with it. The shortcuts are the older ones.
        let before = std::mem::take(&mut self.wish);
        if !before.keys.is_empty() {
            self.wish.shortcuts = before.shortcuts;
        }
        let left = Some(self.again());
        Outcome { result, left }
    }

    /// The session ended, not by the app, and this is a new one: it gets what the last one had.
    pub(super) fn go_on_with(&mut self, sessions: S) -> Outcome {
        self.sessions = sessions;
        self.used = false;
        let Wish { shortcuts, keys } = std::mem::take(&mut self.wish);
        self.restore(shortcuts, keys)
    }

    /// What the session has. All of it is wanted: 0.1.26 did not note what the person chose, and a bind drops what it leaves
    /// out.
    fn look(&mut self) -> Result<Bound, ShortcutError> {
        let listed = self.sessions.list()?;
        let wish = &mut self.wish;
        wish.shortcuts.extend(listed.triggers.keys());
        wish.shortcuts.sort_unstable();
        wish.shortcuts.dedup();
        for key in &listed.action_keys {
            if !wish.keys.iter().any(|(k, _)| k == key) {
                wish.keys.push((*key, key.label()));
            }
        }
        Ok(listed)
    }

    fn change(&mut self, wish: Wish) -> Outcome {
        let before = std::mem::replace(&mut self.wish, wish);
        let result = self.bind();
        self.agreed = result.is_ok();
        let left = result.is_err().then(|| {
            // The session with what there was is gone. The person agreed to it before, so it is not asked for.
            self.wish = before;
            self.again()
        });
        Outcome { result, left }
    }

    /// Binds the wish after a change that did not take.
    fn again(&mut self) -> Bound {
        let bound = self.bind();
        self.agreed = bound.is_ok();
        bound.unwrap_or_else(|error| {
            if error == ShortcutError::Dismissed {
                // The desktop does not know it any more, and the person does not want it now.
                self.wish = Wish::default();
            }
            Bound::none(Style::Desktop)
        })
    }

    /// Binds what is wanted, in a session that has not been bound.
    fn bind(&mut self) -> Result<Bound, ShortcutError> {
        if self.used {
            self.sessions.renew()?;
            self.used = false;
        }
        let wanted = self.wanted();
        if wanted.is_empty() {
            return self.sessions.list();
        }
        self.used = true;
        self.sessions.bind(&wanted)
    }

    fn wanted(&mut self) -> Vec<Wanted> {
        let shortcuts = self.wish.shortcuts.iter().map(|a| Wanted {
            id: a.id().to_owned(),
            title: a.title().to_owned(),
            trigger: super::portal::preferred_trigger(a.suggested()),
        });
        let mut all: Vec<Wanted> = shortcuts.collect();
        for (key, title) in &self.wish.keys {
            all.push(Wanted {
                id: key.to_text(),
                title: title.clone(),
                trigger: self.sessions.trigger(*key),
            });
        }
        all
    }
}

#[cfg(test)]
#[path = "keeper_tests.rs"]
mod tests;
