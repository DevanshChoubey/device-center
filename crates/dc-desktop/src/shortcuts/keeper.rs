//! What this app has bound at the desktop's shortcuts portal, over its sessions.
//!
//! What GNOME does shapes this (observed: GNOME Shell 51.0, xdg-desktop-portal 1.21.1 and its GNOME part 51.0 of Ubuntu
//! 26.10, 2026-12-25): a session starts with nothing, also when the person chose keys before; it takes one bind and refuses
//! a second; a bind of what was chosen before asks nobody, so its window for choosing comes only once; and a window that is
//! closed leaves the session with nothing. A shortcut the person took away stays away when it is bound again.

use super::{Action, Bound, ShortcutError, Style};

/// The session of the portal.
pub(super) trait Sessions {
    /// Opens a new session in the place of the one there is, which ends first.
    fn renew(&mut self) -> Result<(), ShortcutError>;

    /// What the session has.
    fn list(&mut self) -> Result<Bound, ShortcutError>;

    /// Binds these. The desktop asks the person in its window when one of them is new to it.
    fn bind(&mut self, actions: &[Action]) -> Result<Bound, ShortcutError>;

    /// Opens the desktop's own page about this app's keys, where the person changes them. Whether it has one.
    fn open_page(&mut self) -> bool;
}

/// Keeps the shortcuts bound.
pub(super) struct Keeper<S> {
    pub(super) sessions: S,
    /// The session has been bound, so it takes no other bind.
    used: bool,
    /// What the desktop has for this app: it asks nobody about these.
    known: Vec<Action>,
}

/// What came of a change.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Outcome {
    pub(super) result: Result<Bound, ShortcutError>,
    /// What is bound when the change did not take.
    pub(super) left: Option<Bound>,
}

impl<S: Sessions> Keeper<S> {
    pub(super) fn new(sessions: S) -> Self {
        Self {
            sessions,
            used: false,
            known: Vec::new(),
        }
    }

    /// The person wants to choose the keys.
    pub(super) fn choose(&mut self) -> Outcome {
        // The desktop asks nobody about what it knows, so a bind would change nothing.
        let all_known = Action::ALL.iter().all(|a| self.known.contains(a));
        if all_known && self.sessions.open_page() {
            let result = self.sessions.list();
            return Outcome { result, left: None };
        }
        let result = self.bind(&Action::ALL);
        // The session with what there was is gone. Only what the desktop knows is bound again, so that its window does not
        // come back right after it was closed.
        let left = result.is_err().then(|| {
            let known = self.known.clone();
            let again = self.bind(&known);
            again.unwrap_or_else(|_| Bound::none(Style::Desktop))
        });
        Outcome { result, left }
    }

    /// The app starts, and the person chose `known` before. Any other is not asked for: nobody expects a window now.
    pub(super) fn restore(&mut self, known: &[Action]) -> Outcome {
        let listed = self.sessions.list();
        let there = listed
            .as_ref()
            .is_ok_and(|bound| known.iter().all(|a| bound.triggers.contains_key(a)));
        let result = if there {
            self.known = known.to_vec();
            listed
        } else {
            self.bind(known)
        };
        Outcome { result, left: None }
    }

    /// Binds these, in a session that has not been bound.
    fn bind(&mut self, actions: &[Action]) -> Result<Bound, ShortcutError> {
        if self.used {
            self.sessions.renew()?;
            self.used = false;
        }
        if actions.is_empty() {
            return self.sessions.list();
        }
        self.used = true;
        let bound = self.sessions.bind(actions)?;
        self.known = actions.to_vec();
        Ok(bound)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::DesktopError;
    use crate::shortcuts::Trigger;

    /// A desktop that does what GNOME 51 was seen to do (see the head of this file).
    #[derive(Default)]
    struct Gnome {
        /// What the person agreed to before: it is kept over sessions and restarts.
        kept: BTreeSet<Action>,
        /// What the session has; `None` before its bind.
        session: Option<BTreeSet<Action>>,
        /// How often its window came up.
        asked: usize,
        /// The person closes the window.
        closes: bool,
        /// How often its page about the app's keys was opened.
        pages: usize,
        /// It is too old to have that page.
        old: bool,
    }

    impl Gnome {
        fn bound(&self) -> Bound {
            let mut bound = Bound::none(Style::Desktop);
            for action in self.session.iter().flatten() {
                let words = Trigger::Desktop(action.id().to_owned());
                bound.triggers.insert(*action, words);
            }
            bound
        }

        fn works(&self) -> usize {
            self.bound().triggers.len()
        }
    }

    impl Sessions for Gnome {
        fn renew(&mut self) -> Result<(), ShortcutError> {
            self.session = None;
            Ok(())
        }

        fn list(&mut self) -> Result<Bound, ShortcutError> {
            Ok(self.bound())
        }

        fn bind(&mut self, actions: &[Action]) -> Result<Bound, ShortcutError> {
            if self.session.is_some() {
                let why = "BindShortcuts ended with code 2".to_owned();
                return Err(DesktopError::Refused(why).into());
            }
            self.session = Some(BTreeSet::new());
            let actions: BTreeSet<Action> = actions.iter().copied().collect();
            if !actions.is_subset(&self.kept) {
                self.asked = self.asked.saturating_add(1);
                if self.closes {
                    return Err(ShortcutError::Dismissed);
                }
            }
            self.kept.clone_from(&actions);
            self.session = Some(actions);
            Ok(self.bound())
        }

        fn open_page(&mut self) -> bool {
            self.pages = self.pages.saturating_add(usize::from(!self.old));
            !self.old
        }
    }

    const ALL: usize = Action::ALL.len();
    const TWO: [Action; 2] = [Action::Mute, Action::Connect];

    fn after_a_restart(mut desktop: Gnome) -> Keeper<Gnome> {
        desktop.session = None;
        Keeper::new(desktop)
    }

    #[test]
    fn keys_can_be_chosen_a_second_time() {
        for old in [true, false] {
            let mut keeper = Keeper::new(Gnome {
                old,
                ..Gnome::default()
            });
            assert!(keeper.choose().result.is_ok());
            assert_eq!(keeper.choose().result, Ok(keeper.sessions.bound()));
            assert_eq!(keeper.sessions.works(), ALL);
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
        let mut keeper = after_a_restart(keeper.sessions);
        assert!(keeper.restore(&Action::ALL).result.is_ok());
        assert!(keeper.choose().result.is_ok());
        assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 2));
    }

    #[test]
    fn a_window_that_is_closed_can_be_opened_again() {
        let mut keeper = Keeper::new(Gnome {
            closes: true,
            ..Gnome::default()
        });
        let outcome = keeper.choose();
        assert_eq!(outcome.result, Err(ShortcutError::Dismissed));
        assert_eq!(outcome.left, Some(Bound::none(Style::Desktop)));
        keeper.sessions.closes = false;
        assert!(keeper.choose().result.is_ok());
        assert_eq!(keeper.sessions.asked, 2);
    }

    #[test]
    fn after_a_restart_the_shortcuts_work_without_a_question() {
        let mut keeper = Keeper::new(Gnome::default());
        assert!(keeper.choose().result.is_ok());
        let mut keeper = after_a_restart(keeper.sessions);
        let bound = keeper.restore(&Action::ALL).result.unwrap();
        assert_eq!(bound.triggers.len(), ALL);
        assert_eq!((keeper.sessions.works(), keeper.sessions.asked), (ALL, 1));
        // The person can still choose others.
        assert!(keeper.choose().result.is_ok());
    }

    /// As after an update that brought more shortcuts.
    #[test]
    fn a_shortcut_that_is_new_opens_no_window_at_the_start_and_none_after_it_was_closed() {
        let mut keeper = Keeper::new(Gnome {
            kept: TWO.into(),
            closes: true,
            ..Gnome::default()
        });
        assert!(keeper.restore(&TWO).result.is_ok());
        assert_eq!((keeper.sessions.works(), keeper.sessions.asked), (2, 0));
        // Now the person asks for all, and closes the window: the two still work, and it stays closed.
        let outcome = keeper.choose();
        assert_eq!(outcome.result, Err(ShortcutError::Dismissed));
        assert_eq!(outcome.left.unwrap().triggers.len(), 2);
        assert_eq!((keeper.sessions.works(), keeper.sessions.asked), (2, 1));
    }

    /// Plasma keeps the shortcuts itself: what is listed works.
    #[test]
    fn a_desktop_that_kept_them_is_not_asked_to_bind_them_again() {
        let mut keeper = Keeper::new(Gnome {
            session: Some(TWO.into()),
            ..Gnome::default()
        });
        let bound = keeper.restore(&TWO).result.unwrap();
        assert_eq!((bound.triggers.len(), keeper.sessions.asked), (2, 0));
    }
}
