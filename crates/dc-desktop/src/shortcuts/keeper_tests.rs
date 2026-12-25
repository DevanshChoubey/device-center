use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::shortcuts::Trigger;

/// Which desktop the fake is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Kind {
    /// What GNOME 51 was seen to do (see the head of `keeper.rs`).
    #[default]
    Gnome,
    /// The app's shortcuts are kept from one session to the next, and are listed at once; those that a bind leaves out go. When
    /// the window is closed, what there was stays.
    ///
    /// derived-doc: the review of 2026-12-25, which read the `GlobalShortcuts` part of KDE's portal; not seen on a real Plasma.
    Plasma,
}

/// A desktop.
#[derive(Default)]
struct Fake {
    kind: Kind,
    /// What the person agreed to before, by id: kept over sessions and restarts.
    kept: BTreeMap<String, String>,
    /// What the session has; `None` before its bind.
    session: Option<BTreeMap<String, String>>,
    /// How often its window came up.
    asked: usize,
    /// The person closes the window.
    closes: bool,
    /// Keys the person leaves without a trigger.
    disabled: BTreeSet<String>,
    /// How often its page about the app's keys was opened.
    pages: usize,
    /// It is too old to have that page.
    old: bool,
    /// Its next bind fails, not because of the person.
    fails: bool,
}

impl Fake {
    fn gnome() -> Self {
        Self::default()
    }

    /// It has these for this app.
    fn plasma(kept: &[&str]) -> Self {
        Self {
            kind: Kind::Plasma,
            kept: all_of(kept),
            ..Self::default()
        }
    }

    /// What fires now.
    fn works(&self) -> BTreeMap<String, String> {
        let mut there = match self.kind {
            Kind::Gnome => self.session.clone().unwrap_or_default(),
            Kind::Plasma => self.kept.clone(),
        };
        there.retain(|id, _| !self.disabled.contains(id));
        there
    }

    /// The person takes a key away on the desktop's page, or gives it back.
    fn disable(&mut self, id: &str, away: bool) {
        if away {
            self.disabled.insert(id.to_owned());
        } else {
            self.disabled.remove(id);
        }
    }
}

fn all_of(ids: &[&str]) -> BTreeMap<String, String> {
    let all = ids.iter().map(|id| ((*id).to_owned(), String::new()));
    all.collect()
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

impl Sessions for Fake {
    fn renew(&mut self) -> Result<(), ShortcutError> {
        self.session = None;
        Ok(())
    }

    fn list(&mut self) -> Result<Bound, ShortcutError> {
        Ok(bound(&self.works()))
    }

    fn bind(&mut self, wanted: &[Wanted]) -> Result<Bound, ShortcutError> {
        let refused = |why: &str| Err(crate::DesktopError::Refused(why.to_owned()).into());
        if self.session.is_some() {
            return refused("BindShortcuts ended with code 2");
        }
        self.session = Some(BTreeMap::new());
        if std::mem::take(&mut self.fails) {
            return refused("no answer");
        }
        if wanted.iter().any(|w| !self.kept.contains_key(&w.id)) {
            self.asked = self.asked.saturating_add(1);
            if self.closes {
                return Err(ShortcutError::Dismissed);
            }
        }
        let named = |w: &Wanted| (w.id.clone(), w.trigger.clone());
        self.kept = wanted.iter().map(named).collect();
        self.session = Some(self.kept.clone());
        Ok(bound(&self.works()))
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

fn works(keeper: &Keeper<Fake>) -> Vec<String> {
    keeper.sessions.works().into_keys().collect()
}

/// The app starts again.
fn after_a_restart(mut desktop: Fake) -> Keeper<Fake> {
    desktop.session = None;
    Keeper::new(desktop)
}

const ALL: [&str; 6] = [
    "connect",
    "mute",
    "next-mode",
    "scene-1",
    "scene-2",
    "scene-3",
];
const TWO: [Action; 2] = [Action::Mute, Action::Connect];

#[test]
fn after_a_restart_the_shortcuts_work_without_a_question() {
    let mut keeper = Keeper::new(Fake::gnome());
    assert!(keeper.choose().result.is_ok());
    assert_eq!(works(&keeper), ALL);
    let mut keeper = after_a_restart(keeper.sessions);
    let outcome = keeper.restore(Action::ALL.to_vec(), Vec::new());
    assert_eq!(works(&keeper), ALL);
    assert_eq!(outcome.result.unwrap().triggers.len(), 6);
    assert_eq!(keeper.sessions.asked, 1);
    // The person can still choose others.
    assert!(keeper.choose().result.is_ok());
}

#[test]
fn keys_can_be_chosen_a_second_time() {
    for old in [true, false] {
        let mut keeper = Keeper::new(Fake {
            old,
            ..Fake::gnome()
        });
        assert!(keeper.choose().result.is_ok());
        let again = keeper.choose().result;
        assert_eq!(again, Ok(bound(&keeper.sessions.works())));
        assert_eq!(works(&keeper), ALL);
    }
}

/// GNOME's window comes only for what is new to it. Without its page a second "Change…" showed nothing at all.
#[test]
fn keys_that_the_desktop_knows_are_changed_on_its_page() {
    let mut keeper = Keeper::new(Fake::gnome());
    assert!(keeper.choose().result.is_ok());
    assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 0));
    assert!(keeper.choose().result.is_ok());
    assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 1));
    let mut keeper = after_a_restart(keeper.sessions);
    let restored = keeper.restore(Action::ALL.to_vec(), Vec::new());
    assert!(restored.result.is_ok());
    assert!(keeper.choose().result.is_ok());
    assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 2));
}

#[test]
fn a_window_that_is_closed_can_be_opened_again() {
    let mut keeper = Keeper::new(Fake {
        closes: true,
        ..Fake::gnome()
    });
    let outcome = keeper.choose();
    assert_eq!(outcome.result, Err(ShortcutError::Dismissed));
    assert_eq!(outcome.left, Some(Bound::none(Style::Desktop)));
    keeper.sessions.closes = false;
    assert!(keeper.choose().result.is_ok());
    assert_eq!(keeper.sessions.asked, 2);
}

/// The desktop forgot what the person chose, and its window is closed at the start: "Change…" asks again.
#[test]
fn a_window_that_is_closed_at_the_start_can_be_opened_again() {
    let mut keeper = Keeper::new(Fake {
        closes: true,
        ..Fake::gnome()
    });
    let outcome = keeper.restore(Action::ALL.to_vec(), Vec::new());
    assert_eq!(outcome.result, Err(ShortcutError::Dismissed));
    keeper.sessions.closes = false;
    assert!(keeper.choose().result.is_ok());
    assert_eq!(works(&keeper), ALL);
    assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (2, 0));
}

/// All go in one bind, so one key the desktop does not know would take the others with it.
#[test]
fn a_key_the_desktop_does_not_know_takes_no_shortcut_down_at_the_start() {
    let mut keeper = Keeper::new(Fake {
        kept: all_of(&ALL),
        closes: true,
        ..Fake::gnome()
    });
    let outcome = keeper.restore(Action::ALL.to_vec(), vec![key("f16")]);
    assert_eq!(outcome.result, Err(ShortcutError::Dismissed));
    assert_eq!(outcome.left.unwrap().triggers.len(), 6);
    assert_eq!((works(&keeper).len(), keeper.sessions.asked), (6, 1));
    // The page of the action asks again.
    keeper.sessions.closes = false;
    let again = keeper.actions(vec![key("f16")]).result.unwrap();
    assert_eq!((again.action_keys.len(), again.triggers.len()), (1, 6));
}

/// 0.1.26 did not note what was chosen, and Plasma lists it: a bind without it would take it away.
#[test]
fn what_the_desktop_lists_stays_when_the_first_action_gets_a_key() {
    let mut keeper = Keeper::new(Fake::plasma(&ALL));
    let bound = keeper.actions(vec![key("f16")]).result.unwrap();
    assert_eq!((bound.triggers.len(), bound.action_keys.len()), (6, 1));
    assert_eq!(works(&keeper).len(), 7);
    // The same for the keys of actions, when the shortcuts are chosen.
    let mut keeper = Keeper::new(Fake::plasma(&["f16"]));
    let bound = keeper.choose().result.unwrap();
    assert_eq!((bound.triggers.len(), bound.action_keys.len()), (6, 1));
}

/// The desktop fails for a moment, and nobody closed a window: what was chosen is asked for the next time too.
#[test]
fn a_bind_that_fails_by_itself_forgets_nothing() {
    let mut keeper = Keeper::new(Fake {
        kept: all_of(&ALL),
        fails: true,
        ..Fake::gnome()
    });
    let outcome = keeper.restore(Action::ALL.to_vec(), Vec::new());
    assert!(outcome.result.is_err());
    assert!(keeper.actions(vec![key("f16")]).result.is_ok());
    assert_eq!(works(&keeper).len(), 7);
}

#[test]
fn a_key_of_an_action_that_was_taken_away_is_asked_for_on_the_desktops_page() {
    let mut keeper = Keeper::new(Fake::gnome());
    assert!(keeper.actions(vec![key("f16")]).result.is_ok());
    // The person takes it away there.
    keeper.sessions.disable("f16", true);
    // Its action has another name since.
    let renamed = (key("f16").0, "Another name".to_owned());
    let outcome = keeper.actions(vec![renamed]);
    assert!(outcome.result.unwrap().action_keys.is_empty());
    assert_eq!((keeper.sessions.asked, keeper.sessions.pages), (1, 1));
}

/// As after an update that brought more shortcuts.
#[test]
fn a_shortcut_that_is_new_opens_no_window_at_the_start_and_none_after_it_was_closed() {
    let mut keeper = Keeper::new(Fake {
        kept: all_of(&["connect", "mute"]),
        closes: true,
        ..Fake::gnome()
    });
    assert!(keeper.restore(TWO.to_vec(), Vec::new()).result.is_ok());
    assert_eq!((works(&keeper).len(), keeper.sessions.asked), (2, 0));
    // Now the person asks for all, and closes the window: the two still work, and it stays closed.
    let outcome = keeper.choose();
    assert_eq!(outcome.result, Err(ShortcutError::Dismissed));
    assert_eq!(outcome.left.unwrap().triggers.len(), 2);
    assert_eq!((works(&keeper).len(), keeper.sessions.asked), (2, 1));
}

#[test]
fn a_key_for_an_action_comes_beside_the_shortcuts_and_goes_again() {
    let mut keeper = Keeper::new(Fake::gnome());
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
    let mut keeper = Keeper::new(Fake::gnome());
    assert!(keeper.actions(vec![key("f16")]).result.is_ok());
    assert_eq!(works(&keeper), ["f16"]);
}

#[test]
fn a_window_that_is_closed_leaves_what_there_was() {
    let mut keeper = Keeper::new(Fake::gnome());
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
    let mut keeper = Keeper::new(Fake::gnome());
    keeper.sessions.disable("f17", true);
    let outcome = keeper.actions(vec![key("f16"), key("f17")]);
    let keys = outcome.result.unwrap().action_keys;
    assert_eq!(keys.into_iter().collect::<Vec<_>>(), [key("f16").0]);
}

/// Plasma keeps the shortcuts itself: what is listed works.
#[test]
fn a_desktop_that_kept_them_is_not_asked_to_bind_them_again() {
    let mut keeper = Keeper::new(Fake::plasma(&["f16"]));
    let outcome = keeper.restore(Vec::new(), vec![key("f16")]);
    assert_eq!(outcome.result.unwrap().action_keys.len(), 1);
    let mut keeper = Keeper::new(Fake::plasma(&["connect", "mute"]));
    let bound = keeper.restore(TWO.to_vec(), Vec::new()).result.unwrap();
    assert_eq!(bound.triggers.len(), 2);
    assert_eq!((keeper.sessions.asked, keeper.sessions.session), (0, None));
}

/// Numbers that look random and are the same at every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.checked_rem(n).unwrap()
    }

    fn yes(&mut self) -> bool {
        self.below(2) == 0
    }
}

/// What the app holds beside the keeper, over a restart too.
#[derive(Default)]
struct App {
    /// The shortcuts whose keys the person chose.
    chosen: Vec<Action>,
    keys: BTreeSet<&'static str>,
}

const KEYS: [&str; 5] = ["f16", "f17", "shift+f16", "ctrl+f19", "f20"];

/// One thing that can happen; what it was, for a failure.
fn step(app: &mut App, keeper: &mut Keeper<Fake>, dice: &mut Dice) -> String {
    let wanted = |keys: &BTreeSet<&'static str>| keys.iter().map(|k| key(k)).collect::<Vec<_>>();
    keeper.sessions.closes = dice.yes();
    let closes = keeper.sessions.closes;
    let pick = KEYS[usize::try_from(dice.below(5)).unwrap()];
    match dice.below(6) {
        0 => {
            if keeper.choose().result.is_ok() {
                app.chosen = Action::ALL.to_vec();
            }
            format!("choose, window closed: {closes}")
        }
        1 | 2 => {
            let mut keys = app.keys.clone();
            if !keys.remove(pick) {
                keys.insert(pick);
            }
            if keeper.actions(wanted(&keys)).result.is_ok() {
                app.keys = keys;
            }
            format!("give or delete {pick}, window closed: {closes}")
        }
        3 => {
            let id = if dice.yes() { pick } else { "mute" };
            let away = dice.yes();
            keeper.sessions.disable(id, away);
            format!("on the desktop's page: {id} away: {away}")
        }
        4 => {
            let desktop = std::mem::take(&mut keeper.sessions);
            *keeper = after_a_restart(desktop);
            keeper.restore(app.chosen.clone(), wanted(&app.keys));
            "restart".to_owned()
        }
        _ => {
            // The app's file has a key the desktop does not know, as from another computer.
            let desktop = std::mem::take(&mut keeper.sessions);
            *keeper = after_a_restart(desktop);
            let strange = !keeper.sessions.kept.contains_key(pick);
            let mut keys = app.keys.clone();
            keys.insert(pick);
            let refused = keeper.restore(app.chosen.clone(), wanted(&keys));
            if refused.result.is_ok() {
                app.keys = keys;
            } else {
                assert!(strange && closes);
                // They can be asked for on the pages of the actions; nothing else may be gone.
                app.keys.clear();
            }
            format!("restart with {pick} beside, window closed: {closes}")
        }
    }
}

/// After whatever happens, what the person agreed to works, except what they took away themselves.
#[test]
fn a_walk_over_everything_that_can_happen_loses_no_shortcut() {
    for (seed, kind) in (1..400).flat_map(|s| [(s, Kind::Gnome), (s, Kind::Plasma)]) {
        let mut dice = Dice(seed * 0x9E37_79B9);
        let mut app = App::default();
        let mut keeper = Keeper::new(Fake {
            kind,
            old: dice.yes(),
            ..Fake::default()
        });
        let mut story = Vec::new();
        for _ in 0..40 {
            story.push(step(&mut app, &mut keeper, &mut dice));
            let ids = app.chosen.iter().map(|a| a.id());
            let agreed: BTreeSet<&str> = ids.chain(app.keys.iter().copied()).collect();
            let there = keeper.sessions.works();
            let gone =
                |id: &&str| !there.contains_key(*id) && !keeper.sessions.disabled.contains(*id);
            let lost: Vec<&str> = agreed.into_iter().filter(gone).collect();
            assert!(
                lost.is_empty(),
                "{kind:?} {seed}: lost {lost:?} after {story:#?}"
            );
        }
    }
}
