//! The second press of a magnetic key, further down than the first, and its guard against slips: two groups on the page of one key
//! (design/mock/magnetic.js, `in-deeper*`, approved 2026-12-29 by the coordinator, under the owner's delegation).

use dc_api::input_devices::{
    DeeperChange, DeeperKeys, InputKeys, KeyDeeper, KeyOffer, KeyPosition, KeyRequest, KeyWrite,
    PressDepth, SecondPress,
};

use super::{Ask, Told, mm, names};
use crate::view::galaxy::WriteLine;

/// The title of the group of the guard.
pub const GUARD_TITLE: &str = "Guard against slips";
/// The row that leads to what the second press does.
pub const DOES_TITLE: &str = "What the second press does";
/// The presses, above the keyboard on the page of what the keys do.
pub const PRESSES: [&str; 2] = ["First press", "Second press, further down"];
/// How long one place of the slider for a guard is, in milliseconds.
const TIME_STEP: u32 = 50;
const BOTTOM: &str = "The very bottom";

/// What a slider sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slides {
    /// Where the second press starts.
    Second,
    /// How much deeper a guarded key must go.
    By,
    /// How long a guard lasts.
    Lasts,
}

/// A row with a slider under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeeperRow {
    /// What it sets.
    pub slides: Slides,
    /// Its title.
    pub title: &'static str,
    /// The line under that.
    pub sub: String,
    /// The value now.
    pub words: String,
    /// Its place, the first and the last; `None` when there is only one.
    pub places: Option<(i8, i8, i8)>,
    /// The value now has no place: the slider is at none.
    pub elsewhere: bool,
    /// What stands at its two ends.
    pub ends: (String, String),
    /// Whether it can be moved now.
    pub enabled: bool,
}

impl DeeperRow {
    /// What a place of it asks for.
    #[must_use]
    pub fn to(&self, place: i8) -> DeeperChange {
        let places = u16::try_from(place).unwrap_or(0);
        let depth = PressDepth(places.saturating_mul(10));
        match self.slides {
            Slides::Second if self.places.is_some_and(|(_, _, last)| place >= last) => {
                DeeperChange::Second(None)
            }
            Slides::Second => DeeperChange::Second(Some(depth)),
            Slides::By => DeeperChange::By(depth),
            Slides::Lasts => DeeperChange::Lasts(TIME_STEP.saturating_mul(places.into())),
        }
    }
}

/// The two groups.
#[derive(Debug, Clone, PartialEq)]
pub struct DeeperView {
    /// The key.
    pub position: KeyPosition,
    /// Its name.
    pub name: String,
    /// Where its second press starts.
    pub second: DeeperRow,
    /// What that does.
    pub does: String,
    /// The place of the second press on the page of what the keys do.
    pub does_at: KeyPosition,
    /// Whether it is guarded.
    pub guarded: bool,
    /// What a guard is, and what it was before the first change here.
    pub guard_sub: String,
    /// Whether the switch can be used now, and whether a change of it waits.
    pub switch: (bool, bool),
    /// How much deeper, while it is guarded.
    pub by: Option<DeeperRow>,
    /// For how long.
    pub lasts: DeeperRow,
    /// How the last change of the second press ended, and what "Try again" asks for.
    pub second_line: (WriteLine, Option<KeyRequest>),
    /// The same of the guard.
    pub guard_line: (WriteLine, Option<KeyRequest>),
}

fn start(second: SecondPress) -> String {
    match second {
        SecondPress::Bottom => BOTTOM.to_owned(),
        SecondPress::At(depth) => mm(depth),
        SecondPress::Other => "Another depth".to_owned(),
    }
}

/// A place on a slider of tenths of a millimetre.
fn place(PressDepth(depth): PressDepth) -> i8 {
    i8::try_from(depth.div_euclid(10)).unwrap_or(i8::MAX)
}

/// The keys whose second press or guard is not as before the first change here.
pub(super) fn changed_deeper(keys: &InputKeys) -> impl Iterator<Item = KeyPosition> {
    let both = keys.deeper.as_ref().zip(keys.deeper_before.as_ref());
    both.into_iter().flat_map(|(now, before)| {
        let same = |k: &KeyDeeper| {
            let was = before.of(k.position);
            was.is_none_or(|was| (was.second, was.guarded, was.by) == (k.second, k.guarded, k.by))
        };
        now.keys
            .iter()
            .filter(move |k| !same(k))
            .map(|k| k.position)
    })
}

/// How long a guard lasted before the first change here, when that is another time.
pub(super) fn time_before(keys: &InputKeys) -> Option<u32> {
    let (now, before) = keys.deeper.as_ref().zip(keys.deeper_before.as_ref())?;
    (now.lasts != before.lasts).then_some(before.lasts)
}

impl Told<'_> {
    /// What was asked last, while it waits or when it did not go well.
    fn asked_last(&self) -> Option<KeyRequest> {
        let kept = self.keys.change.as_ref().map(|change| match change {
            KeyWrite::Pending { requested, .. }
            | KeyWrite::NotConfirmed { requested, .. }
            | KeyWrite::OtherChanged { requested, .. }
            | KeyWrite::NotStored { requested } => *requested,
        });
        let asked = match self.ask {
            Ask::Ended(requested, _) => Some(*requested),
            Ask::Nothing | Ask::Busy | Ask::Waiting(_) => None,
        };
        self.waits.or(asked).or(kept)
    }

    /// Whether the line about the last change is in one of these groups, and not with the first press.
    pub(super) fn is_of_deeper(&self) -> bool {
        matches!(self.asked_last(), Some(KeyRequest::Deeper(..)))
    }

    /// The groups of `offer`; `None` for a key or a keyboard without them.
    pub(super) fn deeper(&self, offer: &KeyOffer) -> Option<DeeperView> {
        let all = self.keys.deeper.as_ref()?;
        let position = offer.position;
        let now = all.of(position)?;
        let before = self.keys.deeper_before.as_ref();
        let was = before.and_then(|b| b.of(position));
        let enabled = self.enabled && self.chose();
        let name = names::plain_name(offer);
        let does_at = KeyPosition::in_layer(1, position.of_layer().1);
        let line = |second: bool| match self.asked_last() {
            Some(KeyRequest::Deeper(_, change))
                if matches!(change, DeeperChange::Second(_)) == second =>
            {
                self.line()
            }
            Some(_) | None => (WriteLine::None, None),
        };
        let pending = matches!(self.waits, Some(KeyRequest::Deeper(of, DeeperChange::Guard(_))) if of == position);
        let was_guarded = was.filter(|w| w.guarded != now.guarded);
        let original = was_guarded.map_or("", |w| {
            if w.guarded {
                ". The original is on."
            } else {
                ". The original is off."
            }
        });
        Some(DeeperView {
            position,
            second: second(now, was, enabled),
            does: self
                .listed(does_at)
                .unwrap_or_else(|| "Not read".to_owned()),
            does_at,
            guarded: now.guarded,
            guard_sub: format!(
                "For a moment after a key next to it was pressed, {name} must go deeper to count{original}"
            ),
            switch: (enabled, pending),
            by: now.guarded.then(|| by(now, was, enabled)),
            lasts: lasts(all, time_before(self.keys), enabled),
            second_line: line(true),
            guard_line: line(false),
            name,
        })
    }

    /// A change of these, in words.
    pub(super) fn say_deeper(&self, position: KeyPosition, change: DeeperChange) -> String {
        let key = self.switch(position);
        match change {
            DeeperChange::Second(_) => format!("the second press of {key}"),
            DeeperChange::Guard(_) => format!("the guard of {key}"),
            DeeperChange::By(_) => format!("how much deeper {key} must go"),
            DeeperChange::Lasts(_) => "for how long a guard lasts".to_owned(),
        }
    }
}

fn second(now: &KeyDeeper, was: Option<&KeyDeeper>, enabled: bool) -> DeeperRow {
    // The place after the deepest one is the very bottom.
    let last = place(DeeperKeys::BY.max).saturating_add(1);
    let first = now.least.map(place);
    let at = match now.second {
        SecondPress::At(depth) => place(depth),
        SecondPress::Bottom | SecondPress::Other => last,
    };
    DeeperRow {
        slides: Slides::Second,
        title: "A second press starts after",
        sub: match was.filter(|w| w.second != now.second).map(|w| w.second) {
            Some(SecondPress::Bottom) => "The original is the very bottom.".to_owned(),
            Some(SecondPress::At(depth)) => format!("The original is {}.", mm(depth)),
            Some(SecondPress::Other) => "Changed here. The original is kept exactly.".to_owned(),
            None => "Not changed here. Always deeper than the first press.".to_owned(),
        },
        words: start(now.second),
        places: first.map(|first| (at.max(first), first, last)),
        elsewhere: now.second == SecondPress::Other,
        ends: (
            now.least
                .map_or_default(|d| format!("Just after the first, {}", mm(d))),
            BOTTOM.to_owned(),
        ),
        enabled,
    }
}

fn by(now: &KeyDeeper, was: Option<&KeyDeeper>, enabled: bool) -> DeeperRow {
    let was = was.filter(|w| w.by != now.by).and_then(|w| w.by);
    let (min, max) = (DeeperKeys::BY.min, DeeperKeys::BY.max);
    DeeperRow {
        slides: Slides::By,
        title: "How much deeper",
        sub: was.map_or_else(String::new, |was| format!("The original is {}.", mm(was))),
        words: now.by.map_or_else(|| "Another depth".to_owned(), mm),
        places: Some((now.by.map_or(place(min), place), place(min), place(max))),
        elsewhere: now.by.is_none(),
        ends: (mm(min), mm(max)),
        enabled,
    }
}

fn lasts(all: &DeeperKeys, was: Option<u32>, enabled: bool) -> DeeperRow {
    let most = *DeeperKeys::LASTS.end();
    let place = |time: u32| i8::try_from(time.div_euclid(TIME_STEP)).unwrap_or(1).max(1);
    let original = was.map_or_else(String::new, |was| format!(" The original is {was} ms."));
    DeeperRow {
        slides: Slides::Lasts,
        title: "For how long",
        sub: format!(
            "For every key with a guard. It ends earlier when the first key is let go.{original}"
        ),
        words: format!("{} ms", all.lasts),
        places: Some((place(all.lasts).min(place(most)), 1, place(most))),
        elsewhere: !DeeperKeys::LASTS.contains(&all.lasts),
        ends: (format!("{TIME_STEP} ms"), format!("{most} ms")),
        enabled,
    }
}

/// How it still is, for the notice of a change that was not confirmed.
pub(super) fn still(
    keys: &InputKeys,
    position: KeyPosition,
    change: DeeperChange,
) -> Option<String> {
    let all = keys.deeper.as_ref()?;
    let now = all.of(position)?;
    Some(match change {
        DeeperChange::Second(_) => {
            let start = match now.second {
                SecondPress::At(depth) => mm(depth),
                SecondPress::Bottom => "the very bottom".to_owned(),
                SecondPress::Other => "another depth".to_owned(),
            };
            format!("its second press still starts at {start}")
        }
        DeeperChange::Guard(_) if now.guarded => "still with a guard".to_owned(),
        DeeperChange::Guard(_) => "still without a guard".to_owned(),
        DeeperChange::By(_) => {
            let by = now.by.map_or_else(|| "another depth".to_owned(), mm);
            format!("a guard still asks for {by}")
        }
        DeeperChange::Lasts(_) => format!("a guard still lasts {} ms", all.lasts),
    })
}
