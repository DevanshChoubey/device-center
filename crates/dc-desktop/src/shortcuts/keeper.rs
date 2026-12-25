//! Which shortcuts this app has at the desktop's portal, over its sessions.
//!
//! What GNOME does shapes this (observed: GNOME Shell 51.0, xdg-desktop-portal 1.21.1 and its GNOME part 51.0 of Ubuntu
//! 26.10, 2026-12-25): a session starts with nothing, also when the person chose keys before; it takes one bind, and
//! refuses a second; a bind of what was chosen before asks nobody, so its window for choosing comes only once; and a window
//! that is closed leaves the session with nothing. The keys that are left out of a bind are given back. A key the person took
//! away on the desktop's own page stays away when it is bound again.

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
        // The desktop asks nobody about what it knows, so a bind would change nothing.
        let known = |a: &Action| self.wish.shortcuts.contains(a);
        if Action::ALL.iter().all(known) && self.sessions.open_page() {
            let result = self.sessions.list();
            return Outcome { result, left: None };
        }
        let keys = self.wish.keys.clone();
        let shortcuts = Action::ALL.to_vec();
        self.change(Wish { shortcuts, keys })
    }

    /// Actions need these keys now. When the person took one of them away on the desktop's page, only they can give it back
    /// there, so the page is opened.
    pub(super) fn actions(&mut self, keys: Vec<(ActionKey, String)>) -> Outcome {
        if self.used && self.wish.keys == keys {
            let listed = self.sessions.list();
            let lacks = |b: &Bound| keys.iter().any(|(key, _)| !b.action_keys.contains(key));
            if listed.as_ref().is_ok_and(lacks) && self.sessions.open_page() {
                return Outcome {
                    result: listed,
                    left: None,
                };
            }
        }
        let shortcuts = self.wish.shortcuts.clone();
        self.change(Wish { shortcuts, keys })
    }

    /// The app starts: what was there before. A desktop that kept it is not asked again, and nothing else is asked for:
    /// nobody expects a window now.
    pub(super) fn restore(
        &mut self,
        mut shortcuts: Vec<Action>,
        keys: Vec<(ActionKey, String)>,
    ) -> Outcome {
        let listed = self.sessions.list();
        let has_all = listed.as_ref().is_ok_and(|bound| {
            let has = |a: &Action| bound.triggers.contains_key(a);
            let keys = keys.iter().all(|(k, _)| bound.action_keys.contains(k));
            keys && shortcuts.iter().all(has)
        });
        // What the desktop kept stays: it is not left out of a later bind.
        let there = listed.iter().flat_map(|b| b.triggers.keys());
        shortcuts.extend(there);
        shortcuts.sort_unstable();
        shortcuts.dedup();
        self.wish = Wish { shortcuts, keys };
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
        /// How often its page about the app's keys was opened.
        pages: usize,
        /// It is too old to have that page.
        old: bool,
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
            let named = |w: &Wanted| (w.id.clone(), w.trigger.clone());
            self.kept = wanted.iter().map(named).collect();
            let agreed = wanted.iter().filter(|w| !self.disabled.contains(&w.id));
            let all: BTreeMap<_, _> = agreed.map(named).collect();
            self.session = Some(all.clone());
            Ok(bound(&all))
        }

        fn open_page(&mut self) -> bool {
            self.pages = self.pages.saturating_add(usize::from(!self.old));
            !self.old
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
        let outcome = keeper.restore(Action::ALL.to_vec(), Vec::new());
        assert_eq!(works(&keeper), ALL);
        assert_eq!(outcome.result.unwrap().triggers.len(), 6);
        assert_eq!(keeper.sessions.asked, 1);
    }

    #[test]
    fn keys_can_be_chosen_a_second_time() {
        for old in [true, false] {
            let mut keeper = Keeper::new(Gnome {
                old,
                ..Gnome::default()
            });
            assert!(keeper.choose().result.is_ok());
            assert!(keeper.choose().result.is_ok());
            assert_eq!(works(&keeper), ALL);
        }
    }

    /// GNOME's window comes only for what is new to it. Without its page a second "Change…" showed nothing at all.
    #[test]
    fn keys_that_the_desktop_knows_are_changed_on_its_page() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.choose().result.is_ok());
        assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 0));
        assert!(keeper.choose().result.is_ok());
        assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 1));
    }

    #[test]
    fn a_key_of_an_action_that_was_taken_away_is_asked_for_on_the_desktops_page() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.actions(vec![key("f16")]).result.is_ok());
        // The person takes it away there.
        keeper.sessions.disabled = vec!["f16".to_owned()];
        keeper.sessions.session = Some(BTreeMap::new());
        let outcome = keeper.actions(vec![key("f16")]);
        assert!(outcome.result.unwrap().action_keys.is_empty());
        assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 1));
    }

    /// As after an update that brought more shortcuts.
    #[test]
    fn a_shortcut_that_is_new_opens_no_window_at_the_start_and_none_after_it_was_closed() {
        let two = ["connect", "mute"].map(|id| (id.to_owned(), String::new()));
        let mut keeper = Keeper::new(Gnome {
            kept: two.into(),
            closes: true,
            ..Gnome::default()
        });
        let chosen = vec![Action::Mute, Action::Connect];
        assert!(keeper.restore(chosen, Vec::new()).result.is_ok());
        assert_eq!((works(&keeper).len(), keeper.sessions.asked), (2, 0));
        // Now the person asks for all, and closes the window: the two still work, and it stays closed.
        assert_eq!(keeper.choose().result, Err(ShortcutError::Dismissed));
        assert_eq!((works(&keeper).len(), keeper.sessions.asked), (2, 1));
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
        let outcome = keeper.restore(Vec::new(), vec![key("f16")]);
        assert_eq!(outcome.result.unwrap().action_keys.len(), 1);
        assert_eq!(keeper.sessions.asked, 0);
    }
}
