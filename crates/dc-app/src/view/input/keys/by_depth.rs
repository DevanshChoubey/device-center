//! One key that does up to four things by how deep it is (design/mock/by-depth.js, scenes `in-more-deep*`), as plain data.

use dc_api::input_devices::{
    ByDepth, DepthDoes, DepthJobs, DepthKey, DepthLimits, DepthPoints, KeyAction, KeyJob,
    KeyStroke, Moment, NoDepth, PressDepth, Stuck,
};

use super::action_name;
use super::jobs::JobDraft;

/// Where the points are at first, in hundredths of a millimetre.
const USUAL: DepthPoints = DepthPoints {
    first: PressDepth(80),
    second: PressDepth(300),
};
/// Where the slider of each point begins and ends, in tenths of a millimetre, on a keyboard that goes as far.
const FIRST: (i8, i8) = (5, 25);
const SECOND: (i8, i8) = (10, 38);
/// How far the second point is below the first at least, in tenths.
const APART: i8 = 1;

/// What is chosen for a job by depth and not sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeepDraft {
    /// The points; `None` where the keyboard has none to choose.
    points: Option<DepthPoints>,
    /// What is typed.
    keys: [Option<DepthKey>; 4],
    /// The row and the point whose choices are open.
    open: Option<(usize, Moment)>,
}

impl DeepDraft {
    /// The first one for a key: with points and no key.
    pub(super) fn new(can: Option<DepthJobs>) -> Self {
        // Where the sources disagree on the second point, it begins where all of them have it.
        let second = can.and_then(|can| can.second_may_be);
        let usual = DepthPoints {
            second: second.unwrap_or(USUAL.second),
            ..USUAL
        };
        let points = can.and_then(|can| can.points).map(|_| usual);
        Self {
            points,
            ..Self::default()
        }
    }

    /// What the keyboard has.
    pub(super) fn of(job: ByDepth) -> Self {
        Self {
            points: job.points,
            keys: job.keys,
            open: None,
        }
    }

    pub(super) fn job(self) -> ByDepth {
        ByDepth {
            points: self.points,
            keys: self.keys,
        }
    }

    /// The same as a keyboard that `can` do this keeps it.
    pub(super) fn kept(self, can: Option<DepthJobs>) -> Result<ByDepth, NoDepth> {
        can.map_or(Ok(self.job()), |can| can.as_kept(self.job()))
    }

    /// Whether this is what the key does now.
    pub(super) fn is(self, has: KeyJob, can: Option<DepthJobs>) -> bool {
        if let KeyJob::ByDepth(now) = has {
            self.kept(can).is_ok_and(|kept| kept.is_like(&now))
        } else {
            false
        }
    }

    fn rows(self) -> impl Iterator<Item = DepthKey> {
        self.keys.into_iter().flatten()
    }

    fn is_full(self) -> bool {
        self.rows().count() >= self.keys.len()
    }

    /// With one more key, whose first point is open; `None` when there is no room, or it is there.
    pub(super) fn and(self, key: KeyStroke) -> Option<Self> {
        if self.is_full() || self.rows().any(|typed| typed.key == key) {
            return None;
        }
        let new = DepthKey {
            key,
            does: [DepthDoes::Nothing; 4],
        };
        let at = self.rows().count();
        Some(Self {
            open: Some((at, Moment::DownFirst)),
            ..self.with(self.rows().chain([new]))
        })
    }

    fn with(self, keys: impl Iterator<Item = DepthKey>) -> Self {
        let mut keys = keys;
        Self {
            keys: [(); 4].map(|()| keys.next()),
            ..self
        }
    }

    fn without(self, row: usize) -> Self {
        let rest = self.rows().enumerate().filter(|(i, _)| *i != row);
        Self {
            open: None,
            ..self.with(rest.map(|(_, typed)| typed))
        }
    }

    fn set(self, row: usize, moment: Moment, does: DepthDoes) -> Self {
        let all = self.rows().enumerate();
        self.with(all.map(|(i, typed)| {
            if i == row {
                typed.with(moment, does)
            } else {
                typed
            }
        }))
    }
}

/// Which of the two points a slider is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    First,
    Second,
}

/// The slider of a point. Its places are tenths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeepPoint {
    which: Which,
    points: DepthPoints,
    /// The draft, when it can be moved.
    draft: Option<JobDraft>,
    /// Where it may be instead.
    may_be: Option<PressDepth>,
    /// The first and the last place.
    pub ends: (i8, i8),
}

impl DeepPoint {
    /// Its title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self.which {
            Which::First => "First point",
            Which::Second => "Second point",
        }
    }

    /// What it is for.
    #[must_use]
    pub fn sub(self) -> String {
        let sub = match self.which {
            Which::First => {
                "Where the first things happen on the way down, and on the way up a little above it"
            }
            Which::Second => "Further down. The first point is always above it.",
        };
        match self.may_be {
            Some(other) => format!(
                "Further down than the first point. On this keyboard it may stay at {} whatever you choose: the sources disagree.",
                super::mm(other)
            ),
            None => sub.to_owned(),
        }
    }

    fn depth(self) -> PressDepth {
        match self.which {
            Which::First => self.points.first,
            Which::Second => self.points.second,
        }
    }

    /// Its place: the nearest end for one that lies outside.
    #[must_use]
    pub fn at(self) -> i8 {
        tenths(self.depth()).clamp(self.ends.0, self.ends.1)
    }

    /// How deep it is, in words.
    #[must_use]
    pub fn words(self) -> String {
        super::mm(self.depth())
    }

    /// Whether it can be moved.
    #[must_use]
    pub fn enabled(self) -> bool {
        self.draft.is_some()
    }

    /// The draft with it at `place`. It stops at the other point.
    #[must_use]
    pub fn to(self, place: i8) -> Option<JobDraft> {
        let draft = self.draft?;
        let DepthPoints { first, second } = self.points;
        let points = match self.which {
            Which::First => DepthPoints {
                first: at(place.min(tenths(second).saturating_sub(APART))),
                second,
            },
            Which::Second => DepthPoints {
                first,
                second: at(place.max(tenths(first).saturating_add(APART))),
            },
        };
        Some(draft.deep(DeepDraft {
            points: Some(points),
            ..draft.deep
        }))
    }
}

fn tenths(depth: PressDepth) -> i8 {
    i8::try_from(depth.0 / 10).unwrap_or(i8::MAX)
}

fn at(place: i8) -> PressDepth {
    PressDepth(u16::from(place.unsigned_abs()).saturating_mul(10))
}

/// One key at one point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepCell {
    /// What happens.
    pub label: &'static str,
    /// What a screen reader says.
    pub says: String,
    /// Nothing happens.
    pub is_nothing: bool,
    /// Its choices are open.
    pub is_open: bool,
    /// The draft after a click.
    pub draft: JobDraft,
}

/// One key that is typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepRow {
    /// Its name.
    pub name: String,
    /// What it does, in the order of [`DEEP_POINTS`].
    pub cells: [DeepCell; 4],
    /// The choices of the point that is open: what, whether it is that one, and the draft after a click.
    pub choices: Vec<(&'static str, bool, JobDraft)>,
    /// The draft without the key.
    pub remove: JobDraft,
}

/// The part of the page for a job by depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepView {
    /// The sliders; none where the keyboard has its own points ([`DeepView::OWN_POINTS`]).
    pub points: Vec<DeepPoint>,
    /// What stands under "What is typed".
    pub sub: String,
    /// The button for one more key, and the draft after a click; `None` for the draft when there is no room.
    pub add: (&'static str, Option<JobDraft>),
    /// The keys.
    pub rows: Vec<DeepRow>,
    /// Whether anything can be chosen now.
    pub enabled: bool,
}

impl DeepView {
    /// The row in place of the sliders: its title, and where the points are.
    pub const OWN_POINTS: (&str, &str) = (
        "Where the points are",
        "The first is how deep the key must go. The second is all the way down.",
    );
}

/// The four points as heads of the columns.
pub const DEEP_POINTS: [&str; 4] = ["Down, first", "Down, second", "Up, second", "Up, first"];

fn label(does: DepthDoes) -> &'static str {
    match does {
        DepthDoes::Nothing => "Nothing",
        DepthDoes::Tap => "Tap",
        DepthDoes::Press => "Press",
        DepthDoes::LetGo => "Let go",
    }
}

fn ends(limits: DepthLimits, (first, last): (i8, i8)) -> (i8, i8) {
    let (min, max) = (tenths(limits.min), tenths(limits.max));
    (first.max(min), last.min(max))
}

/// The part of the page for `draft`.
pub(super) fn deep_view(draft: JobDraft, can: Option<DepthJobs>, enabled: bool) -> DeepView {
    let deep = draft.deep;
    let sliders = can.and_then(|can| can.points).zip(deep.points);
    let points = sliders.map_or_else(Vec::new, |([first, second], points)| {
        let both = [
            (Which::First, first, FIRST),
            (Which::Second, second, SECOND),
        ];
        let slider = |(which, limits, usual)| DeepPoint {
            which,
            points,
            draft: enabled.then_some(draft),
            may_be: can
                .and_then(|can| can.second_may_be)
                .filter(|_| which == Which::Second),
            ends: ends(limits, usual),
        };
        both.map(slider).to_vec()
    });
    let mut sub =
        "Up to four keys. \"Tap\" is a short press, \"Press\" holds the key until \"Let go\"."
            .to_owned();
    let up_first = |typed: DepthKey| typed.at(Moment::UpFirst) == DepthDoes::Tap;
    if can.is_some_and(|can| can.up_first_only_after_second) && deep.rows().any(up_first) {
        sub.push_str(" A tap at \"Up, first\" comes only when the key was past the second point.");
    }
    let picking = JobDraft {
        picking: !draft.picking,
        ..draft
    };
    let add = if draft.picking {
        "Cancel"
    } else {
        "Add a key\u{2026}"
    };
    DeepView {
        points,
        sub,
        add: (add, (!deep.is_full()).then_some(picking)),
        rows: deep
            .rows()
            .enumerate()
            .map(|(i, typed)| row(draft, i, typed))
            .collect(),
        enabled,
    }
}

fn row(draft: JobDraft, i: usize, typed: DepthKey) -> DeepRow {
    let deep = draft.deep;
    let name = key_name(typed.key);
    let mut heads = DEEP_POINTS.into_iter();
    let cells = Moment::ALL.map(|moment| {
        let does = typed.at(moment);
        let is_open = deep.open == Some((i, moment));
        let head = heads.next().unwrap_or_default();
        DeepCell {
            label: label(does),
            says: format!("{name}, {head}: {}", label(does)).to_lowercase(),
            is_nothing: does == DepthDoes::Nothing,
            is_open,
            draft: draft.deep(DeepDraft {
                open: (!is_open).then_some((i, moment)),
                ..deep
            }),
        }
    });
    let open = deep.open.filter(|(at, _)| *at == i);
    DeepRow {
        cells,
        choices: open.map_or_else(Vec::new, |(_, moment)| {
            let choice = |does| {
                let next = draft.deep(deep.set(i, moment, does));
                (label(does), typed.at(moment) == does, next)
            };
            DepthDoes::ALL.map(choice).to_vec()
        }),
        remove: draft.deep(deep.without(i)),
        name,
    }
}

fn key_name(key: KeyStroke) -> String {
    action_name(KeyAction::Key(key))
}

/// Why "Use it" is off, by what is chosen alone, for the key that is called `of`.
pub(super) fn why_not(draft: DeepDraft, can: Option<DepthJobs>, of: &str) -> Option<String> {
    let name = key_name;
    let whether = draft.job().can_be();
    let why = whether.and_then(|()| draft.kept(can).map(|_| ())).err()?;
    Some(match why {
        NoDepth::Empty => "Add a key first.".to_owned(),
        NoDepth::Nothing(key) => format!("{} does nothing yet. Choose a point.", name(key)),
        NoDepth::Stays(key, stuck) => {
            let how = match stuck {
                Stuck::PressedALittle => "only a little",
                Stuck::PressedWhole => "all the way",
            };
            let key = name(key);
            // "It" would be the key that is typed.
            let what = if key == of { "it" } else { of };
            format!(
                "{key} can stay pressed when you press {what} {how}. Choose \"Let go\" for \"Up, first\"."
            )
        }
        NoDepth::NotKept(key, moment) => {
            let mut heads = Moment::ALL.into_iter().zip(DEEP_POINTS);
            let head = heads
                .find(|(m, _)| *m == moment)
                .map_or("", |(_, head)| head);
            format!(
                "This keyboard can't keep what you chose for {} at \"{head}\". Choose something else there.",
                name(key)
            )
        }
        NoDepth::Twice(key) => format!("{} is there twice. Remove one.", name(key)),
        NoDepth::Points => "The second point must be below the first.".to_owned(),
    })
}
