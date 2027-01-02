//! The dead zone at the bottom of a magnetic key, or of several, and the number for letting go of one (design/mock/magnetic.js, `ends`).

use dc_api::input_devices::{
    DepthChange, DepthLimits, KeyDepth, KeyEnds, KeyRequest, KeySet, KeyWrite, PressDepth,
    distance_words,
};

use super::several::{between, hundredths};
use super::{BottomRow, DepthSlider, Target, Told, mm};
use crate::view::input::Ask;

/// "a dead zone of 0.5 mm at the bottom of E".
pub(super) fn zone_of(zone: PressDepth, end: &str, these: &str) -> String {
    match zone {
        PressDepth(0) => format!("no dead zone at the {end} of {these}"),
        PressDepth(_) => format!("a dead zone of {} at the {end} of {these}", mm(zone)),
    }
}

/// The group that the line about the last change stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineAt {
    /// That of the stored profile default.
    Profile,
    /// That of the depth and rapid trigger.
    Key,
    /// That of the dead zone at the top.
    Top,
    /// That of letting go and the bottom.
    Bottom,
}

fn end_of(request: KeyRequest) -> LineAt {
    match request {
        KeyRequest::Depth(_, change) | KeyRequest::Depths(_, change) => match change {
            DepthChange::Top(_) => LineAt::Top,
            DepthChange::Bottom(_) | DepthChange::LetGo(_) => LineAt::Bottom,
            DepthChange::To(_)
            | DepthChange::Rapid(_)
            | DepthChange::Distances(_)
            | DepthChange::Original => LineAt::Key,
        },
        KeyRequest::One(..)
        | KeyRequest::Job(..)
        | KeyRequest::Macro(_)
        | KeyRequest::Deeper(..)
        | KeyRequest::Keep
        | KeyRequest::Ready(_)
        | KeyRequest::Unready
        | KeyRequest::PutAllBack
        | KeyRequest::Profile(_) => LineAt::Key,
    }
}

impl Told<'_> {
    /// Which group the line about the last change is about.
    pub(super) fn line_at(&self) -> LineAt {
        let last = match (self.ask, &self.keys.change) {
            (Ask::Ended(requested, _), _)
            | (
                _,
                Some(
                    KeyWrite::NotConfirmed { requested, .. }
                    | KeyWrite::OtherChanged { requested, .. }
                    | KeyWrite::NotStored { requested },
                ),
            ) => Some(*requested),
            (Ask::Nothing | Ask::Busy | Ask::Waiting(_), Some(KeyWrite::Pending { .. }) | None) => {
                None
            }
        };
        let request = self.waits.or(last);
        if let Some(KeyRequest::Depths(keys, _)) = request
            && self.keys.profile_depth_keys() == Some(keys)
        {
            return LineAt::Profile;
        }
        request.map_or(LineAt::Key, end_of)
    }

    /// The row of the number for letting go of one key. It is shown as the keyboard has it.
    pub(super) fn let_go(&self, depth: &KeyDepth) -> Option<BottomRow> {
        const WHAT: &str = "It is not known for certain whether it counts from the top or from the bottom. Opened by you with \"Try it\".";
        let ends = depth.ends.filter(|_| self.keys.let_go && !depth.rapid)?;
        let (limits, release) = (ends.let_go()?, ends.release?);
        let enabled = self.enabled && self.chose();
        let mut changed = self.keys.changed_let_go.iter();
        let was = changed.find(|(key, _)| *key == depth.position);
        Some(BottomRow {
            target: Target::One(depth.position),
            sub: was.map_or_else(
                || WHAT.to_owned(),
                |(_, was)| format!("{WHAT} The original is {}.", distance_words(*was)),
            ),
            words: distance_words(release),
            slider: DepthSlider::new(hundredths(release), limits, enabled, false),
        })
    }

    /// The row of the dead zone at the top of one key.
    pub(super) fn top(&self, depth: &KeyDepth) -> Option<BottomRow> {
        const WHAT: &str = "The first bit of the way, in which nothing counts";
        const OPENED: &str =
            "The first bit of the way, in which nothing counts. Opened by you with \"Try it\"";
        let ends = depth.ends.filter(|_| self.keys.top)?;
        let top = ends.top?;
        // Only the keyboards that have a number for letting go need a trial for it.
        let what = ends.release.map_or(WHAT, |_| OPENED);
        let enabled = self.enabled && self.chose();
        let limits = DepthLimits {
            min: PressDepth(0),
            max: ends.farthest,
        };
        let mut changed = self.keys.changed_tops.iter();
        let was = changed.find(|(key, _)| *key == depth.position);
        Some(BottomRow {
            target: Target::One(depth.position),
            sub: was.map_or_else(
                || format!("{what}."),
                |(_, was)| format!("{what}. The original is {}.", distance_words(*was)),
            ),
            words: distance_words(top),
            slider: DepthSlider::new(hundredths(top), limits, enabled, false),
        })
    }

    /// The row for these keys; `None` when the keyboard does not say it.
    pub(super) fn bottom(&self, all: &[KeyDepth], target: Target) -> Option<BottomRow> {
        const WHAT: &str = "The last bit of the way, in which small movements do not count";
        let can = |d: &&KeyDepth| d.ends.and_then(KeyEnds::most).is_some();
        let ready: Vec<KeyDepth> = all.iter().filter(can).copied().collect();
        let zones = |of: &[KeyDepth]| -> Vec<PressDepth> {
            let all = of.iter().filter_map(|d| d.ends);
            all.map(|e| hundredths(e.bottom)).collect()
        };
        let shown = if ready.is_empty() { all } else { &ready };
        let zones = zones(shown);
        let (least, words) = between(&zones)?;
        let mixed = zones.iter().any(|z| *z != least);
        let words = match shown.first().and_then(|d| d.ends) {
            Some(ends) if !mixed => distance_words(ends.bottom),
            Some(_) | None => words,
        };
        let keys = KeySet::of(ready.iter().map(|d| d.position)).unwrap_or_default();
        let most = self.keys.most_at_the_bottom(keys);
        let slider = most.and_then(|max| {
            let limits = DepthLimits {
                min: PressDepth(0),
                max,
            };
            let enabled = self.enabled && self.chose();
            let slider = DepthSlider::new(least, limits, enabled, false)?;
            Some(DepthSlider { mixed, ..slider })
        });
        let one = match target {
            Target::One(key) => Some(key),
            Target::Several(_) => None,
        };
        // Why it ends before the most there is.
        let all_the_way = ready.first().and_then(|d| d.ends).map(|e| e.farthest);
        let less = most.filter(|most| all_the_way.is_some_and(|all| *most < all));
        let what = less.map(|most| {
            let release = ready.first().and_then(|d| d.ends?.release);
            let release = release.filter(|_| all.len() == 1).map_or_else(String::new, |r| {
                format!(" ({})", distance_words(r))
            });
            format!(
                "{WHAT}. It ends at {}: with the number for letting go{release} it is never more than 3.3 mm",
                mm(most)
            )
        });
        let what = what.unwrap_or_else(|| WHAT.to_owned());
        let mut changed = self.keys.changed_bottoms.iter();
        let was = changed
            .find(|(key, _)| Some(*key) == one)
            .map(|(_, was)| *was);
        let sub = match (slider, was) {
            (None, _) => format!(
                "{WHAT}. It stays as it is: next to the other numbers the keyboard has here, Device Center knows no other that is safe."
            ),
            (Some(_), _) if mixed => format!("{what}. The slider gives them all the same."),
            (Some(_), Some(was)) => format!("{what}. The original is {}.", distance_words(was)),
            (Some(_), None) => what,
        };
        let sub = if ready.is_empty() || ready.len() == all.len() {
            sub
        } else {
            let left: Vec<KeyDepth> = all.iter().filter(|d| !can(d)).copied().collect();
            let their = if left.len() == 1 {
                "keeps its"
            } else {
                "keep their"
            };
            let stop = if sub.ends_with('.') { "" } else { "." };
            format!("{sub}{stop} {} {their} own.", self.few_of(&left))
        };
        Some(BottomRow {
            target: match target {
                Target::One(_) => target,
                Target::Several(_) => Target::Several(keys),
            },
            sub,
            words,
            slider,
        })
    }
}
