//! "Ready sets for games" (design/mock/ready.js, scenes `rdy-*`): the list, and what one of them changes, as plain data.

use dc_api::input_devices::{
    InputKeys, InputSnapshot, KeyCopyChoice, KeyDepth, KeyOffer, KeyPosition, KeyRequest,
    PressDepth, RapidGoal, ReadyPlan, ReadySet, ReadyState,
};

use super::several::{between, few};
use super::{
    Ask, DepthCell, Drawing, KeyAsks, KeyWrite, KeysPage, OlderCopies, ReadEnd, Told, WriteLine,
    WriteOutcome, drawing, from_words, mm, name, number, off_note, refusal, saved, with,
    without_keys,
};
use crate::view::headset::Banner;
use crate::view::time::Now;

/// The title of the list, and of the row that leads to it.
pub const READY: &str = "Ready sets for games";
/// Under the title of the list.
pub const READY_LEAD: &str = "These sets are a starting point from Device Center, not from the maker of the keyboard. Nobody measured which numbers are \
                              best; try them, and change single keys afterwards.";
/// The button that undoes one.
pub const PUT_BACK: &str = "Put back what was there before";
const LIST_NOTE: &str = "Choosing one shows what it changes. Nothing is sent before you press \"Use it\". No set uses \"Last key wins\", which some games \
                         forbid.";

/// Its name.
#[must_use]
pub const fn ready_name(set: ReadySet) -> &'static str {
    match set {
        ReadySet::QuickSteps => "Quick steps",
        ReadySet::OnTheBeat => "On the beat",
        ReadySet::NoSlips => "No slips",
    }
}

/// What it is for.
#[must_use]
pub const fn ready_sub(set: ReadySet) -> &'static str {
    match set {
        ReadySet::QuickSteps => "Shooters: W A S D react early and let go at once",
        ReadySet::OnTheBeat => "Rhythm games: D F J K react alike and are ready again fast",
        ReadySet::NoSlips => "Strategy and typing: every key must go deeper",
    }
}

/// The list.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadyList {
    /// The choice between older copies, when there is one to make.
    pub older: Option<OlderCopies>,
    /// What is in use, or that everything is back.
    pub banner: Option<Banner>,
    /// Each set, and what its row says at the right.
    pub rows: Vec<(ReadySet, Option<&'static str>)>,
    /// How putting back goes.
    pub line: WriteLine,
    /// What "Try again" asks for.
    pub retry: Option<KeyRequest>,
    /// "Put back what was there before", and whether it can be pressed; `None` when nothing is in use.
    pub back: Option<bool>,
    /// Under it.
    pub footnote: String,
}

/// One row of what a set changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyChange {
    /// What.
    pub title: String,
    /// Why.
    pub sub: String,
    /// What it is now, or was before.
    pub was: Option<String>,
}

/// One set.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadyView {
    /// The choice between older copies, when there is one to make.
    pub older: Option<OlderCopies>,
    /// Its name.
    pub name: &'static str,
    /// What it is for.
    pub lead: String,
    /// Whether it is in use, and anything after that.
    pub banner: Option<Banner>,
    /// Over the drawing.
    pub title: &'static str,
    /// Every key with the depth it has, or will have.
    pub keys: Vec<DepthCell>,
    /// How they are drawn.
    pub drawing: Drawing,
    /// Which of them it is about.
    pub legend: String,
    /// What it changes.
    pub changes: Vec<ReadyChange>,
    /// How that goes.
    pub line: WriteLine,
    /// What "Try again" asks for.
    pub retry: Option<KeyRequest>,
    /// The button: its label, what it asks for, and whether it can be pressed.
    pub action: (String, KeyRequest, bool),
    /// Whether "Not now" is there; it leads back to the list.
    pub not_now: bool,
    /// Under it.
    pub footnote: String,
}

/// The line under the row that leads to the sets; `None` when there is none for this keyboard.
pub(super) fn ready_row(keys: &InputKeys) -> Option<&'static str> {
    let any = ReadySet::ALL
        .iter()
        .any(|set| keys.ready_plan(*set).is_ok());
    any.then_some(if keys.has_rapid() {
        "Three starting points for depth and rapid trigger"
    } else {
        "Three starting points for how deep the keys must go"
    })
}

/// The list of the sets for `s`.
#[must_use]
pub fn ready_list(
    s: &InputSnapshot,
    read: ReadEnd<'_>,
    asks: KeyAsks<'_>,
    now: &Now,
) -> KeysPage<ReadyList> {
    match &s.keys {
        Some(keys) => KeysPage::Shown(Box::new(Told::new(s, keys, asks).list(asks.copy, now))),
        None => without_keys(s, read, READY),
    }
}

/// The page of `set`.
#[must_use]
pub fn ready_page(
    s: &InputSnapshot,
    set: ReadySet,
    read: ReadEnd<'_>,
    asks: KeyAsks<'_>,
    now: &Now,
) -> KeysPage<ReadyView> {
    let Some(keys) = &s.keys else {
        return without_keys(s, read, ready_name(set));
    };
    match keys.ready_plan(set) {
        Ok(plan) => {
            let told = Told::new(s, keys, asks);
            KeysPage::Shown(Box::new(told.set((set, &plan), asks.copy, now)))
        }
        Err(why) => KeysPage::Notice(Banner {
            warn: false,
            title: format!("{} does not fit this keyboard.", ready_name(set)),
            text: refusal(&why),
        }),
    }
}

fn info(title: String, text: String) -> Banner {
    Banner {
        warn: false,
        title,
        text,
    }
}

impl ReadyChange {
    fn depth((set, plan): (ReadySet, &ReadyPlan), was: Option<String>) -> Self {
        let (who, why) = match set {
            ReadySet::QuickSteps => (
                "W A S D count",
                "Early, but deep enough that a resting finger does not walk by itself.",
            ),
            ReadySet::OnTheBeat => (
                "D F J K count",
                "All four alike, so that a hit on each feels the same.",
            ),
            ReadySet::NoSlips => (
                "Every key counts",
                "A key that is only touched does nothing.",
            ),
        };
        let depth = mm(plan.depth);
        let sub = if plan.depth == set.depth() {
            why.to_owned()
        } else {
            format!(
                "{why} The set has {}, and this is the nearest that the keyboard has.",
                mm(set.depth())
            )
        };
        Self {
            title: format!("{who} as pressed after {depth}"),
            sub,
            was,
        }
    }

    fn rapid((set, plan): (ReadySet, &ReadyPlan), was: Option<String>) -> Self {
        let (title, why) = match plan.rapid {
            Err(why) => {
                return Self {
                    title: "Rapid trigger is left out".to_owned(),
                    sub: crate::view::kit::sentence(why),
                    was: None,
                };
            }
            Ok(RapidGoal::On(moves)) => (
                format!("Rapid trigger for these keys, {} down and up", mm(moves)),
                match set {
                    ReadySet::QuickSteps => {
                        "You stop as soon as you begin to let go. Shorter distances can flicker when a finger trembles."
                    }
                    ReadySet::OnTheBeat | ReadySet::NoSlips => {
                        "The same key can be hit again without letting it go all the way."
                    }
                },
            ),
            Ok(RapidGoal::Off) => (
                "Rapid trigger off for every key".to_owned(),
                "Each press counts once, until the key is let go.",
            ),
        };
        Self {
            title,
            sub: why.to_owned(),
            was,
        }
    }
}

/// How rapid trigger of these keys is: "Off now".
fn rapid_words(all: &[KeyDepth]) -> Option<&'static str> {
    let on = all.iter().filter(|k| k.rapid).count();
    match on {
        _ if all.is_empty() => None,
        0 => Some("Off"),
        n if n == all.len() => Some("On"),
        _ => Some("On for some"),
    }
}

impl Told<'_> {
    /// The set that was begun or is in use, as far as the keyboard says so now.
    fn in_use(&self) -> Option<&ReadyState> {
        self.keys.ready.as_ref()
    }

    fn is_back(&self) -> bool {
        matches!(
            self.ask,
            Ask::Ended(KeyRequest::Unready, Ok(WriteOutcome::Confirmed))
        )
    }

    fn everything_back(&self) -> Option<Banner> {
        let back = self.in_use().is_none() && self.is_back() && !self.old;
        back.then(|| {
            info(
                "Everything is as it was before the set.".to_owned(),
                "Every key confirmed it.".to_owned(),
            )
        })
    }

    fn list(&self, copy: Ask<'_, KeyCopyChoice>, now: &Now) -> ReadyList {
        let banner = match self.in_use() {
            None => self.everything_back(),
            Some(state) => {
                let name = ready_name(state.set);
                let at = saved(state.at, now);
                Some(if state.whole {
                    info(format!("{name} is in use."), format!("Set {at}."))
                } else {
                    Banner {
                        warn: true,
                        title: format!("{name} was begun, and not every key has it."),
                        text: format!("Begun {at}. Open it to go on, or put everything back."),
                    }
                })
            }
        };
        let (line, retry) = self.ready_line(None);
        let shown = |set: &ReadySet| self.keys.ready_plan(*set).is_ok();
        let of = |set: ReadySet| {
            let state = self.in_use().filter(|s| s.set == set);
            state.map(|s| if s.whole { "In use" } else { "Begun" })
        };
        ReadyList {
            older: self.older(copy, now),
            banner,
            rows: (ReadySet::ALL.into_iter())
                .filter(shown)
                .map(|set| (set, of(set)))
                .collect(),
            line,
            retry,
            back: self.in_use().map(|_| self.enabled),
            footnote: if self.old {
                format!("{}{}", from_words(&self.keys.map, now), off_note(self.s))
            } else {
                LIST_NOTE.to_owned()
            },
        }
    }

    /// The line about the last change, when that was a set or its way back. `about`: the set whose page it is.
    fn ready_line(&self, about: Option<ReadySet>) -> (WriteLine, Option<KeyRequest>) {
        let here = |requested: KeyRequest| match requested {
            KeyRequest::Ready(set) => about.is_none_or(|of| of == set),
            KeyRequest::Unready => true,
            KeyRequest::One(..)
            | KeyRequest::Depth(..)
            | KeyRequest::Depths(..)
            | KeyRequest::Job(..)
            | KeyRequest::Deeper(..)
            | KeyRequest::Macro(_)
            | KeyRequest::PutAllBack
            | KeyRequest::Keep
            | KeyRequest::Profile(_) => false,
        };
        let ended = match self.ask {
            Ask::Ended(requested, end) => Some((*requested, end.is_err())),
            Ask::Nothing | Ask::Busy | Ask::Waiting(_) => None,
        };
        let not_confirmed = match &self.keys.change {
            Some(
                KeyWrite::NotConfirmed { requested, .. } | KeyWrite::OtherChanged { requested, .. },
            ) => Some(*requested),
            Some(KeyWrite::Pending { .. } | KeyWrite::NotStored { .. }) | None => None,
        };
        // As in `last_change`: a refusal is newer than what was not confirmed before it.
        let refused = ended.filter(|(_, refused)| *refused).map(|(r, _)| r);
        let last = self.waits.or(refused).or(not_confirmed);
        let last = last.or(ended.map(|(requested, _)| requested));
        if last.is_some_and(here) {
            self.line()
        } else {
            (WriteLine::None, None)
        }
    }

    /// The words of the line after a set or its way back was not confirmed.
    pub(super) fn set_not_whole(&self, requested: KeyRequest) -> String {
        let name = name(self.s);
        let Some(state) = self.in_use() else {
            return format!("{name} did not confirm {}.", self.say(requested));
        };
        if self.old {
            return format!(
                "{name} stopped answering. How many keys have the set is known once it answers again."
            );
        }
        let missing = state.missing;
        let names = |of: &dyn Fn(KeyPosition) -> bool| self.names_of(of);
        if requested == KeyRequest::Unready {
            let differ = state.before.iter().filter(|was| {
                let now = self.depth(was.position);
                now.is_none_or(|n| (n.press, n.rapid, n.moves) != (was.press, was.rapid, was.moves))
            });
            let differ: Vec<KeyPosition> = differ.map(|k| k.position).collect();
            let left = names(&|k| differ.contains(&k));
            return format!(
                "{name} did not confirm it for {}. The others have back what they had.",
                few(&left)
            );
        }
        let (all, left) = (state.keys.len(), missing.len());
        let have = all.saturating_sub(left);
        if left > 4 {
            return format!(
                "{name} did not take all of it. {have} of {all} keys have the set, the others do not."
            );
        }
        format!(
            "{name} did not take all of it for {}. {have} of {all} keys have the set.",
            few(&names(&|k| missing.contains(k)))
        )
    }

    fn set(
        &self,
        (set, plan): (ReadySet, &ReadyPlan),
        copy: Ask<'_, KeyCopyChoice>,
        now: &Now,
    ) -> ReadyView {
        let state = self.in_use().filter(|s| s.set == set);
        let offers: Vec<&KeyOffer> = self.keys.physical().collect();
        let n = plan.keys.len();
        let (line, retry) = self.ready_line(Some(set));
        let whose: Vec<KeyDepth> = match state {
            Some(state) => state.before.clone(),
            None => self.keys.depths.clone(),
        };
        let whose = whose.into_iter().filter(|d| plan.keys.contains(d.position));
        let whose: Vec<KeyDepth> = whose.collect();
        let when = if state.is_some() { "before" } else { "now" };
        let presses: Vec<PressDepth> = whose.iter().map(|d| d.press).collect();
        let depth = between(&presses).map(|(_, words)| format!("{words} {when}"));
        let rapid = rapid_words(&whose).map(|words| format!("{words} {when}"));
        ReadyView {
            older: self.older(copy, now),
            name: ready_name(set),
            lead: format!("{}.", ready_sub(set)),
            banner: self.set_banner(set, state),
            title: if state.is_some() {
                "What the keys have"
            } else {
                "What the keys will have"
            },
            keys: offers
                .iter()
                .map(|o| self.set_cell(o, plan, state))
                .collect(),
            drawing: drawing(self.s, &offers),
            legend: self.set_legend(set, plan),
            changes: vec![
                ReadyChange::depth((set, plan), depth),
                ReadyChange::rapid((set, plan), rapid),
            ],
            line,
            retry,
            action: match (state, set) {
                (Some(_), _) => (PUT_BACK.to_owned(), KeyRequest::Unready, self.enabled),
                (None, ReadySet::NoSlips) => (
                    format!("Use it for {n} keys"),
                    KeyRequest::Ready(set),
                    self.enabled,
                ),
                (None, ReadySet::QuickSteps | ReadySet::OnTheBeat) => {
                    ("Use it".to_owned(), KeyRequest::Ready(set), self.enabled)
                }
            },
            not_now: state.is_none(),
            footnote: self.set_note(now),
        }
    }

    fn set_banner(&self, set: ReadySet, state: Option<&ReadyState>) -> Option<Banner> {
        let name = ready_name(set);
        let Some(state) = state else {
            let other = self.in_use().map(|s| {
                info(
                    format!("{} is in use.", ready_name(s.set)),
                    "This set goes on top of it. Putting back undoes both.".to_owned(),
                )
            });
            return other.or_else(|| self.everything_back());
        };
        if !state.whole || self.old {
            return None;
        }
        let n = state.keys.len();
        if state.missing.is_empty() {
            return Some(info(
                format!("{name} is in use."),
                format!("{n} of {n} keys confirmed it."),
            ));
        }
        let changed = few(&self.names_of(|k| state.missing.contains(k)));
        let (was, puts) = if state.missing.len() == 1 {
            ("was", "it")
        } else {
            ("were", "them")
        };
        Some(info(
            format!("{name} is in use, and {changed} {was} changed after it."),
            format!("Putting back also gives {puts} back what was there before the set."),
        ))
    }

    fn set_cell(
        &self,
        offer: &KeyOffer,
        plan: &ReadyPlan,
        state: Option<&ReadyState>,
    ) -> DepthCell {
        let of_it = plan.keys.contains(offer.position);
        let cell = self.depth_cell(offer, |_| false);
        let waits = matches!(self.waits, Some(KeyRequest::Ready(_) | KeyRequest::Unready));
        let depth = if of_it && state.is_none() && !waits {
            number(plan.depth)
        } else {
            cell.depth
        };
        DepthCell {
            depth,
            changed: of_it && state.is_none_or(|s| !s.missing.contains(offer.position)),
            pending: waits && of_it,
            on: false,
            ..cell
        }
    }

    /// Which keys, and which of them are left out.
    fn set_legend(&self, set: ReadySet, plan: &ReadyPlan) -> String {
        let n = plan.keys.len();
        let left: Vec<KeyPosition> = plan.left_out.iter().map(|(k, _)| *k).collect();
        let names = self.names_of(|k| left.contains(&k));
        match (set.letters(), names.as_slice()) {
            (Some(_), []) => format!("{n} keys, the others stay as they are"),
            (Some(_), names) => format!("{n} keys; {} cannot have it", few(names)),
            (None, []) => "Every key but Fn, which stays as it is".to_owned(),
            (None, names) => format!("{n} keys; {} and Fn stay as they are", few(names)),
        }
    }

    fn set_note(&self, now: &Now) -> String {
        if self.old {
            return format!("{}{}", from_words(&self.keys.map, now), off_note(self.s));
        }
        let text = format!(
            "What every key has now is saved on this computer first, and one button gives each key its own old value back. {} A starting \
             point from Device Center, not from the maker. A change counts only when the keyboard confirms it.",
            self.keeps("keeps")
        );
        with(text, self.s.depth_page_not_tried())
    }
}
