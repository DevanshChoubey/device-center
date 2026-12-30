//! The depth and rapid trigger of several keys at once (design/mock/magnetic.js).

use dc_api::input_devices::{
    DepthChange, KeyDepth, KeyOffer, KeyPosition, KeyRequest, KeySet, PressDepth, RapidDistances,
    RapidMove, distance_words,
};

use super::bottom::zone_of;
use super::{
    ChosenDepth, DepthSlider, DistanceRow, ForAll, RapidRow, RapidSwitch, RapidWay, Told, listed,
    mm, name, number, still_is,
};

/// Which keys the page is about, as the person chose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Picks {
    /// The one that was clicked.
    #[default]
    One,
    /// W, A, S and D.
    Wasd,
    /// These.
    Own(KeySet),
    /// Every key that can be changed.
    All,
}

/// Which of the choices above the keyboard is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    /// "One key".
    One,
    /// "W A S D".
    Wasd,
    /// "Several".
    Several,
    /// "All keys".
    All,
}

/// The row of choices above the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// The one that is on.
    pub now: Picked,
    /// The keys it stands for.
    pub keys: KeySet,
    /// The keys that can be chosen.
    pub can: KeySet,
    /// Whether the keyboard has W, A, S and D where they can be changed.
    pub wasd: bool,
}

impl Choice {
    /// The choices that are shown.
    #[must_use]
    pub fn shown(&self) -> Vec<Picked> {
        let all = [Picked::One, Picked::Wasd, Picked::Several, Picked::All];
        let shown = all.into_iter().filter(|p| *p != Picked::Wasd || self.wasd);
        shown.collect()
    }

    /// What a click on one of them opens. "Several" goes on from the keys that are chosen.
    #[must_use]
    pub fn open(&self, picked: Picked) -> Picks {
        match picked {
            Picked::One => Picks::One,
            Picked::Wasd => Picks::Wasd,
            Picked::Several => Picks::Own(self.keys),
            Picked::All => Picks::All,
        }
    }

    /// What a click on a key opens, when the page is about several: it is added or taken out.
    #[must_use]
    pub fn click(&self, key: KeyPosition) -> Option<Picks> {
        (self.now != Picked::One && self.can.contains(key))
            .then(|| Picks::Own(self.keys.toggled(key)))
    }
}

impl Picked {
    /// What it is called.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::One => "One key",
            Self::Wasd => "W A S D",
            Self::Several => "Several",
            Self::All => "All keys",
        }
    }
}

/// What a change is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// One key.
    One(KeyPosition),
    /// All of these.
    Several(KeySet),
}

impl Target {
    /// Asks for `change` of it.
    #[must_use]
    pub fn ask(self, change: DepthChange) -> KeyRequest {
        match self {
            Self::One(key) => KeyRequest::Depth(key, change),
            Self::Several(keys) => {
                let mut all = keys.iter();
                match (all.next(), all.next()) {
                    (Some(one), None) => KeyRequest::Depth(one, change),
                    (Some(_) | None, _) => KeyRequest::Depths(keys, change),
                }
            }
        }
    }
}

pub(super) fn hint_of_several(as_built: bool) -> &'static str {
    if as_built {
        "Click a key to add it or to take it out."
    } else {
        "Click a key to add it or to take it out. The keys are in the order of a list, not as on the keyboard."
    }
}

/// The distances that were asked for: "0.2 mm down and 0.2 mm up".
pub(super) fn asked_moves(new: RapidDistances) -> String {
    let one = |d: Option<PressDepth>, way| d.map(|d| format!("{} {way}", mm(d)));
    let both = [one(new.press, "down"), one(new.release, "up")];
    let both: Vec<String> = both.into_iter().flatten().collect();
    both.join(" and ")
}

fn refs(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// These names, with a number for what goes beyond four.
pub(in crate::view::input) fn few(names: &[String]) -> String {
    match names.split_at_checked(3) {
        Some((first, rest)) if rest.len() > 1 => {
            format!("{} and {} more", first.join(", "), rest.len())
        }
        Some(_) | None => listed(&refs(names)),
    }
}

/// The least and the most: "0.4 to 2.0 mm", or the one there is.
pub(super) fn between(all: &[PressDepth]) -> Option<(PressDepth, String)> {
    let (least, most) = (all.iter().min()?, all.iter().max()?);
    let words = if least == most {
        mm(*least)
    } else {
        format!("{} to {}", number(*least), mm(*most))
    };
    Some((*least, words))
}

pub(super) fn hundredths(distance: RapidMove) -> PressDepth {
    let hundredths = distance.thousandths().checked_div(10).unwrap_or(0);
    PressDepth(u16::try_from(hundredths).unwrap_or(u16::MAX))
}

/// The chosen keys, by what rapid trigger can do for them.
struct Kinds {
    /// It can be turned on and off.
    ready: Vec<KeyDepth>,
    /// The keyboard says 0 for a distance: both are set first.
    zero: Vec<KeyDepth>,
    /// It stays as it is.
    odd: Vec<KeyDepth>,
}

impl Kinds {
    fn of(all: &[KeyDepth]) -> Self {
        let mut kinds = Self {
            ready: Vec::new(),
            zero: Vec::new(),
            odd: Vec::new(),
        };
        for depth in all {
            let kind = match depth.moves {
                Some(moves) if moves.are_known() => &mut kinds.ready,
                Some(moves) if moves.can_change() && !depth.rapid => &mut kinds.zero,
                Some(_) | None => &mut kinds.odd,
            };
            kind.push(*depth);
        }
        kinds
    }
}

/// A row for `keys` that has no control yet.
fn row_of(keys: &[KeyDepth], sub: String) -> RapidRow {
    RapidRow {
        target: Target::Several(set_of(keys)),
        on: false,
        sub,
        switch: None,
        way: None,
        for_all: None,
        distances: Vec::new(),
    }
}

fn set_of(keys: &[KeyDepth]) -> KeySet {
    KeySet::of(keys.iter().map(|d| d.position)).unwrap_or_default()
}

impl Told<'_> {
    /// Whether the depth of this key can be changed at all.
    fn takes_depths(&self, offer: &KeyOffer) -> bool {
        let limits = self.keys.limits;
        limits.is_some_and(|l| {
            // The least one: a key with a second press takes no depth below that.
            let any = DepthChange::To(l.min);
            self.keys.can_react(offer.position, any).is_ok()
        })
    }

    pub(super) fn choice(&self, picks: Picks, one: Option<&KeyOffer>) -> Choice {
        let offers: Vec<&KeyOffer> = self.keys.physical().collect();
        let can = offers.iter().filter(|o| self.takes_depths(o));
        let can = KeySet::of(can.map(|o| o.position)).unwrap_or_default();
        let named = |n: &&str| {
            offers
                .iter()
                .find(|o| super::names::is_letter(o, n))
                .map(|o| o.position)
        };
        let wasd: Vec<KeyPosition> = ["W", "A", "S", "D"].iter().filter_map(named).collect();
        let has_wasd = wasd.len() == 4 && wasd.iter().all(|k| can.contains(*k));
        let (now, keys) = match picks {
            Picks::Wasd if has_wasd => (Picked::Wasd, KeySet::of(wasd).unwrap_or_default()),
            Picks::Own(keys) => {
                let keys = KeySet::of(keys.iter().filter(|k| can.contains(*k)));
                (Picked::Several, keys.unwrap_or_default())
            }
            Picks::All => (Picked::All, can),
            Picks::One | Picks::Wasd => {
                let one = one.map(|o| o.position).filter(|k| can.contains(*k));
                (Picked::One, KeySet::of(one).unwrap_or_default())
            }
        };
        Choice {
            now,
            keys,
            can,
            wasd: has_wasd,
        }
    }

    /// The start of the footnote while all keys are chosen: which are not.
    pub(super) fn left_out(&self, choice: Option<Choice>) -> String {
        let Some(choice) = choice.filter(|c| c.now == Picked::All) else {
            return String::new();
        };
        let left = self.names_of(|k| !choice.can.contains(k));
        match left.as_slice() {
            [] => String::new(),
            [one] => format!("Every key but {one}, which stays as it is. "),
            [..] => format!("Every key but {}, which stay as they are. ", few(&left)),
        }
    }

    /// The page about `keys`.
    pub(super) fn several(&self, keys: KeySet, picked: Picked) -> ChosenDepth {
        let mut all = self.keys.depths.clone();
        all.retain(|d| keys.contains(d.position));
        let names = self.names_of(|k| keys.contains(k));
        let presses: Vec<PressDepth> = all.iter().map(|d| d.press).collect();
        let now = between(&presses);
        let same = presses.iter().min() == presses.iter().max();
        let changed = super::changed_in_depth(self.keys).any(|k| keys.contains(k));
        let limits = self.keys.limits;
        let back = self.can_go_back(changed)
            && (!self.keys.uses_profile_defaults()
                || keys
                    .iter()
                    .all(|k| self.keys.can_react(k, DepthChange::Original).is_ok()));
        let enabled = self.enabled && !all.is_empty();
        let press = now.as_ref().map(|(least, _)| *least);
        let slider = limits.and_then(|l| {
            let at = press.unwrap_or(l.min);
            let slider = DepthSlider::for_keys(self.keys, at, l, enabled, back)?;
            Some(DepthSlider {
                mixed: !same || all.is_empty(),
                ..slider
            })
        });
        let (rapid, odd) = self.rapid_of(&all);
        ChosenDepth {
            target: Target::Several(keys),
            name: match (names.len(), picked) {
                (0, _) => "No key is chosen".to_owned(),
                (n, Picked::All) => format!("All {n} keys"),
                (_, Picked::One | Picked::Wasd | Picked::Several) => self.these(keys),
            },
            press: press.filter(|_| same),
            words: now.map_or_else(|| "\u{2014}".to_owned(), |(_, words)| words),
            sub: Some(if all.is_empty() {
                "Choose keys in the drawing first.".to_owned()
            } else if same && self.keys.uses_profile_defaults() {
                "Moving the slider sets an individual depth for each selected key.".to_owned()
            } else if same {
                self.originals(keys)
            } else {
                "These keys have different depths. The slider gives them all the same.".to_owned()
            }),
            most: limits.map(|l| l.max),
            slider,
            rapid,
            odd,
            bottom: self.bottom(&all, Target::Several(keys)),
            let_go: None,
            top: None,
        }
    }

    /// What the depths of `keys` were before the first change here.
    fn originals(&self, keys: KeySet) -> String {
        let was = self.keys.changed_depths.iter();
        let was: Vec<Option<PressDepth>> = was
            .filter(|(k, _)| keys.contains(*k))
            .map(|(_, d)| *d)
            .collect();
        if was.is_empty() {
            return "Not changed here.".to_owned();
        }
        let known: Option<Vec<PressDepth>> = was.iter().copied().collect();
        // Those that were not changed have what the others have now.
        let rest = keys
            .iter()
            .filter(|k| self.keys.changed_depths.iter().all(|(c, _)| c != k));
        let rest = rest.filter_map(|k| self.depth(k)).map(|d| d.press);
        let all = known.map(|known| known.into_iter().chain(rest).collect::<Vec<_>>());
        match all.as_deref().and_then(between) {
            Some((_, words)) if words.contains(" to ") => {
                format!("The originals are {words}: each key gets its own back.")
            }
            Some((_, words)) => format!("The original is {words}."),
            None => "Changed here. The originals are kept exactly.".to_owned(),
        }
    }

    /// The names of `keys`, in the order they are shown.
    fn names_in(&self, keys: &[KeyDepth]) -> Vec<String> {
        let set = set_of(keys);
        self.names_of(|k| set.contains(k))
    }

    /// The same as text, with a number for what goes beyond four.
    pub(super) fn few_of(&self, keys: &[KeyDepth]) -> String {
        few(&self.names_in(keys))
    }

    /// Rapid trigger of these keys, and the sentence about those it does nothing for.
    fn rapid_of(&self, all: &[KeyDepth]) -> (Option<RapidRow>, Option<String>) {
        if !self.keys.has_rapid() {
            return (None, None);
        }
        let Kinds { ready, zero, odd } = Kinds::of(all);
        let kept = (!odd.is_empty()).then(|| {
            let their = if odd.len() == 1 {
                "keeps its"
            } else {
                "keep their"
            };
            format!(
                "{} {their} rapid trigger as it is: the keyboard says a distance Device Center does not know.",
                few(&self.names_in(&odd))
            )
        });
        let row = if !zero.is_empty() {
            Some(self.without_distances(&zero, ready.is_empty()))
        } else if !ready.is_empty() {
            Some(self.with_distances(&ready))
        } else {
            None
        };
        (row, kept)
    }

    /// The row while some keys have no distances: they get both first. `all`: it is so for every chosen key.
    fn without_distances(&self, zero: &[KeyDepth], all: bool) -> RapidRow {
        let (which, rest) = if all {
            ("These keys have".to_owned(), "")
        } else {
            (
                format!("{} of these keys have", zero.len()),
                " The others keep theirs.",
            )
        };
        let sub = format!(
            "{which} no distances for rapid trigger yet (the keyboard says 0 mm). Set both first; you can change them \
             afterwards.{rest}"
        );
        RapidRow {
            way: Some(RapidWay::SetBoth {
                enabled: self.enabled,
            }),
            ..row_of(zero, sub)
        }
    }

    /// The row of keys that can have it: a switch when they agree, and two buttons when they do not.
    fn with_distances(&self, ready: &[KeyDepth]) -> RapidRow {
        const WHAT: &str = "Also reacts when a key changes direction further down";
        let (on, off): (Vec<KeyDepth>, Vec<KeyDepth>) = ready.iter().partition(|d| d.rapid);
        let asked = |key| ready.iter().any(|d| d.position == key);
        let refused = |to| self.keys.rapid_refused(asked, to);
        if !on.is_empty() && !off.is_empty() {
            let without = if off.len() > 4 {
                format!("the other {}", off.len())
            } else {
                few(&self.names_in(&off))
            };
            let with = few(&self.names_in(&on));
            // One of them can be the only one that has it, which can go to the others and not end.
            let keeps = refused(false).map(crate::view::kit::sentence);
            let sub = format!("{WHAT}. On for {with}, off for {without}.");
            return RapidRow {
                for_all: Some(ForAll {
                    enabled: self.enabled,
                    can_end: keeps.is_none(),
                }),
                ..row_of(
                    ready,
                    keeps.map_or(sub.clone(), |why| format!("{sub} {why}")),
                )
            };
        }
        if let Some(why) = refused(on.is_empty()) {
            return RapidRow {
                on: off.is_empty(),
                distances: if off.is_empty() {
                    self.distances_of(ready)
                } else {
                    Vec::new()
                },
                ..row_of(ready, crate::view::kit::sentence(why))
            };
        }
        let pending = matches!(
            self.waits,
            Some(KeyRequest::Depths(_, DepthChange::Rapid(_)))
        );
        RapidRow {
            on: off.is_empty(),
            switch: Some(RapidSwitch {
                enabled: self.enabled,
                pending,
            }),
            distances: if off.is_empty() {
                self.distances_of(ready)
            } else {
                Vec::new()
            },
            ..row_of(ready, WHAT.to_owned())
        }
    }

    /// How far these keys move for rapid trigger.
    fn distances_of(&self, all: &[KeyDepth]) -> Vec<DistanceRow> {
        let moves = || all.iter().filter_map(|d| d.moves);
        let row = |title, what: &str, up: bool, all: Vec<RapidMove>| {
            let least = all.iter().min_by_key(|m| m.thousandths())?;
            let most = all.iter().max_by_key(|m| m.thousandths())?;
            let mixed = least != most;
            let slider = DepthSlider::distance(self.keys, *least, self.enabled)?;
            let words = if !mixed {
                distance_words(*least)
            } else if self.keys.uses_profile_defaults() {
                let from = distance_words(*least);
                format!(
                    "{} to {}",
                    from.trim_end_matches(" mm"),
                    distance_words(*most)
                )
            } else {
                between(&[hundredths(*least), hundredths(*most)])?.1
            };
            Some(DistanceRow {
                title,
                sub: if mixed {
                    format!("{what}. The slider gives them all the same.")
                } else {
                    what.to_owned()
                },
                words,
                up,
                both: false,
                slider: DepthSlider {
                    mixed: mixed || slider.mixed,
                    ..slider
                },
            })
        };
        if self.keys.one_move {
            let (title, what) = super::BOTH_WAYS;
            let one = row(title, what, false, moves().map(|m| m.press).collect());
            let one = one.map(|one| vec![DistanceRow { both: true, ..one }]);
            return one.unwrap_or_default();
        }
        let down = row(
            "Presses again after",
            "How far down a key must move again",
            false,
            moves().map(|m| m.press).collect(),
        );
        let up = row(
            "Lets go after",
            "How far up it must move",
            true,
            moves().map(|m| m.release).collect(),
        );
        down.into_iter().chain(up).collect()
    }

    /// The same for several keys at once: "0.8 mm for W, A, S and D".
    pub(super) fn say_several(&self, keys: KeySet, change: DepthChange) -> String {
        let these = self.these(keys);
        match change {
            DepthChange::To(depth) => format!("{} for {these}", mm(depth)),
            DepthChange::Rapid(true) => format!("rapid trigger of {these}"),
            DepthChange::Rapid(false) => format!("{these} without rapid trigger"),
            DepthChange::Distances(new) => {
                format!("rapid trigger of {these} with {}", asked_moves(new))
            }
            DepthChange::Bottom(zone) => zone_of(zone, "bottom", &these),
            // Never asked for several at once, and neither is the other.
            DepthChange::Top(zone) => zone_of(zone, "top", &these),
            DepthChange::LetGo(number) => format!("{} for letting go of {these}", mm(number)),
            DepthChange::Original => format!("the originals of {these}"),
        }
    }

    /// The names of `keys`, in the order they are shown.
    pub(super) fn names_of(&self, keys: impl Fn(KeyPosition) -> bool) -> Vec<String> {
        let shown = self.keys.physical().filter(|o| keys(o.position));
        shown.map(super::names::plain_name).collect()
    }

    /// Up to four keys by name, and more as a number.
    fn these(&self, keys: KeySet) -> String {
        let names = self.names_of(|k| keys.contains(k));
        if names.len() <= 4 {
            listed(&refs(&names))
        } else {
            format!("{} keys", names.len())
        }
    }

    /// How a change of several keys failed: which of them took it, which did not, and what those still have.
    pub(super) fn not_all_took(
        &self,
        keys: KeySet,
        change: DepthChange,
        differing: &[KeyPosition],
    ) -> String {
        let name = name(self.s);
        let asked = self.say_several(keys, change);
        if self.old || differing.is_empty() {
            let when = if self.old { "said before" } else { "says now" };
            return format!(
                "{name} did not say whether it took {asked}. The numbers are what it {when}."
            );
        }
        let left = |k: KeyPosition| keys.contains(k) && differing.contains(&k);
        let (missed, took) = (
            self.names_of(left),
            self.names_of(|k| keys.contains(k) && !left(k)),
        );
        let still = self.still_have(&missed, left, change);
        if took.is_empty() || missed.is_empty() {
            return format!("{name} did not confirm {asked}.{still}");
        }
        let what = match change {
            DepthChange::To(depth) => format!("took {}", mm(depth)),
            DepthChange::Rapid(true) => "turned rapid trigger on".to_owned(),
            DepthChange::Rapid(false) => "turned rapid trigger off".to_owned(),
            DepthChange::Distances(new) => format!("took {}", asked_moves(new)),
            DepthChange::Bottom(zone) | DepthChange::Top(zone) => {
                format!("took a dead zone of {}", mm(zone))
            }
            DepthChange::LetGo(number) => format!("took {} for letting go", mm(number)),
            DepthChange::Original => "put the originals back".to_owned(),
        };
        format!(
            "{name} {what} for {}, but not for {}.{still}",
            few(&took),
            few(&missed)
        )
    }

    /// " D is still at 0.4 mm.", when all of them have the same.
    fn still_have(
        &self,
        names: &[String],
        keys: impl Fn(KeyPosition) -> bool,
        change: DepthChange,
    ) -> String {
        let all = self.keys.depths.iter().filter(|d| keys(d.position));
        let mut has: Vec<String> = all.map(|d| still_is(change, *d)).collect();
        has.dedup();
        let who = match names {
            [one] => format!("{one} is"),
            [] | [..] => "They are".to_owned(),
        };
        let at = match change {
            DepthChange::To(_)
            | DepthChange::Bottom(_)
            | DepthChange::LetGo(_)
            | DepthChange::Top(_)
            | DepthChange::Original => "at ",
            DepthChange::Rapid(_) | DepthChange::Distances(_) => "",
        };
        match has.as_slice() {
            [one] => format!(" {who} still {at}{one}."),
            [] | [..] => String::new(),
        }
    }
}
