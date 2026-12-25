//! Which shortcuts this app has at the desktop's portal, over its sessions.
//!
//! What GNOME does shapes this (observed: GNOME Shell 51.0, xdg-desktop-portal 1.21.1 and its GNOME part 51.0 of Ubuntu
//! 26.10, 2026-12-25): a session starts with nothing, also when the person chose keys before; it takes one bind, and
//! refuses a second; a bind of what was chosen before asks nobody; and a window that is closed leaves the session with
//! nothing. The keys that are left out of a bind are given back.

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

    /// The name of a key of an action at this desktop.
    fn trigger(&mut self, key: ActionKey) -> String;
}

/// What is wanted of the desktop.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Wish {
    /// The shortcuts of [`Action`]: the person chose them.
    chosen: bool,
    /// The keys of actions, each with the name of its action.
    keys: Vec<(ActionKey, String)>,
}

/// Keeps the shortcuts at the desktop as they are wanted.
pub(super) struct Keeper<S> {
    pub(super) sessions: S,
    wish: Wish,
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

impl<S: Sessions> Keeper<S> {
    pub(super) fn new(sessions: S) -> Self {
        Self {
            sessions,
            wish: Wish::default(),
            used: false,
        }
    }

    /// The person wants to choose the keys of the shortcuts.
    pub(super) fn choose(&mut self) -> Outcome {
        let keys = self.wish.keys.clone();
        self.change(Wish { chosen: true, keys })
    }

    /// Actions need these keys now.
    pub(super) fn actions(&mut self, keys: Vec<(ActionKey, String)>) -> Outcome {
        let chosen = self.wish.chosen;
        self.change(Wish { chosen, keys })
    }

    /// The app starts: what was there before. A desktop that kept it is not asked again.
    pub(super) fn restore(&mut self, chosen: bool, keys: Vec<(ActionKey, String)>) -> Outcome {
        let listed = self.sessions.list();
        let there = |action: &Action| {
            listed
                .as_ref()
                .is_ok_and(|b| b.triggers.contains_key(action))
        };
        self.wish = Wish {
            chosen: chosen || Action::ALL.iter().any(there),
            keys,
        };
        let has_all = listed.as_ref().is_ok_and(|bound| {
            let keys = self.wish.keys.iter();
            let shortcuts = !self.wish.chosen || !bound.triggers.is_empty();
            shortcuts && keys.clone().all(|(key, _)| bound.action_keys.contains(key))
        });
        Outcome {
            result: if has_all { listed } else { self.bind() },
            left: None,
        }
    }

    fn change(&mut self, wish: Wish) -> Outcome {
        let before = std::mem::replace(&mut self.wish, wish);
        let result = self.bind();
        let left = result.is_err().then(|| {
            // The session with what there was is gone. The person agreed to it before, so it is not asked for.
            self.wish = before;
            self.bind().unwrap_or_else(|_| Bound::none(Style::Desktop))
        });
        Outcome { result, left }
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
        let chosen = Action::ALL.into_iter().filter(|_| self.wish.chosen);
        let shortcuts = chosen.map(|a| Wanted {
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
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::shortcuts::Trigger;

    /// A desktop that does what GNOME 51 was seen to do (see the head of this file).
    #[derive(Default)]
    struct Gnome {
        /// What the person agreed to before, by id: kept over sessions and restarts.
        kept: BTreeMap<String, String>,
        /// What the session has; `None` before its bind.
        session: Option<BTreeMap<String, String>>,
        /// How often its window came up.
        asked: usize,
        /// The person closes the window.
        closes: bool,
        /// Keys the person leaves without a trigger.
        disabled: Vec<String>,
    }

    fn bound(ids: &BTreeMap<String, String>) -> Bound {
        let mut bound = Bound::none(Style::Desktop);
        for (id, trigger) in ids {
            if let Some(action) = Action::from_id(id) {
                let trigger = Trigger::Desktop(trigger.clone());
                bound.triggers.insert(action, trigger);
            }
            bound.action_keys.extend(ActionKey::from_text(id));
        }
        bound
    }

    impl Sessions for Gnome {
        fn renew(&mut self) -> Result<(), ShortcutError> {
            self.session = None;
            Ok(())
        }

        fn list(&mut self) -> Result<Bound, ShortcutError> {
            Ok(bound(&self.session.clone().unwrap_or_default()))
        }

        fn bind(&mut self, wanted: &[Wanted]) -> Result<Bound, ShortcutError> {
            if self.session.is_some() {
                let why = "BindShortcuts ended with code 2".to_owned();
                return Err(crate::DesktopError::Refused(why).into());
            }
            self.session = Some(BTreeMap::new());
            if wanted.iter().any(|w| !self.kept.contains_key(&w.id)) {
                self.asked = self.asked.saturating_add(1);
                if self.closes {
                    return Err(ShortcutError::Dismissed);
                }
            }
            let agreed = wanted.iter().filter(|w| !self.disabled.contains(&w.id));
            let all: BTreeMap<_, _> = agreed.map(|w| (w.id.clone(), w.trigger.clone())).collect();
            self.kept.clone_from(&all);
            self.session = Some(all.clone());
            Ok(bound(&all))
        }

        fn trigger(&mut self, key: ActionKey) -> String {
            key.label()
        }
    }

    fn key(text: &str) -> (ActionKey, String) {
        let key = ActionKey::from_text(text).unwrap();
        (key, format!("Action on {text}"))
    }

    /// What fires now.
    fn works(keeper: &Keeper<Gnome>) -> Vec<&str> {
        let session = keeper.sessions.session.iter().flatten();
        session.map(|(id, _)| id.as_str()).collect()
    }

    const ALL: [&str; 6] = [
        "connect",
        "mute",
        "next-mode",
        "scene-1",
        "scene-2",
        "scene-3",
    ];

    #[test]
    fn after_a_restart_the_shortcuts_work_without_a_question() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.choose().result.is_ok());
        assert_eq!(works(&keeper), ALL);
        // The app starts again.
        let mut desktop = keeper.sessions;
        desktop.session = None;
        let mut keeper = Keeper::new(desktop);
        let outcome = keeper.restore(true, Vec::new());
        assert_eq!(works(&keeper), ALL);
        assert_eq!(outcome.result.unwrap().triggers.len(), 6);
        assert_eq!(keeper.sessions.asked, 1);
    }

    #[test]
    fn keys_can_be_chosen_a_second_time() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.choose().result.is_ok());
        assert!(keeper.choose().result.is_ok());
        assert_eq!(works(&keeper), ALL);
    }

    #[test]
    fn a_key_for_an_action_comes_beside_the_shortcuts_and_goes_again() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.choose().result.is_ok());
        let bound = keeper.actions(vec![key("f16")]).result.unwrap();
        assert_eq!(bound.action_keys.len(), 1);
        assert_eq!(works(&keeper), [&ALL[..1], &["f16"], &ALL[1..]].concat());
        assert_eq!(keeper.sessions.asked, 2);
        assert!(keeper.actions(Vec::new()).result.is_ok());
        assert_eq!(works(&keeper), ALL);
        assert_eq!(keeper.sessions.asked, 2);
    }

    #[test]
    fn shortcuts_that_were_never_chosen_are_not_asked_for_with_an_action() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.actions(vec![key("f16")]).result.is_ok());
        assert_eq!(works(&keeper), ["f16"]);
    }

    #[test]
    fn a_window_that_is_closed_leaves_what_there_was() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.actions(vec![key("f16")]).result.is_ok());
        keeper.sessions.closes = true;
        let outcome = keeper.actions(vec![key("f16"), key("f17")]);
        assert_eq!(outcome.result, Err(ShortcutError::Dismissed));
        assert_eq!(works(&keeper), ["f16"]);
        assert_eq!(outcome.left.unwrap().action_keys.len(), 1);
        // The next change does not ask for the refused one again.
        keeper.sessions.closes = false;
        assert!(keeper.actions(vec![key("f16")]).result.is_ok());
        assert_eq!(keeper.sessions.asked, 2);
    }

    #[test]
    fn a_key_the_person_did_not_give_is_not_said_to_be_there() {
        let mut keeper = Keeper::new(Gnome {
            disabled: vec!["f17".to_owned()],
            ..Gnome::default()
        });
        let outcome = keeper.actions(vec![key("f16"), key("f17")]);
        let keys = outcome.result.unwrap().action_keys;
        assert_eq!(keys.into_iter().collect::<Vec<_>>(), [key("f16").0]);
    }

    /// Plasma keeps the shortcuts itself: what is listed works.
    #[test]
    fn a_desktop_that_kept_them_is_not_asked_to_bind_them_again() {
        let mut keeper = Keeper::new(Gnome {
            session: Some(BTreeMap::from([("f16".to_owned(), "F16".to_owned())])),
            ..Gnome::default()
        });
        let outcome = keeper.restore(false, vec![key("f16")]);
        assert_eq!(outcome.result.unwrap().action_keys.len(), 1);
        assert_eq!(keeper.sessions.asked, 0);
    }
}
