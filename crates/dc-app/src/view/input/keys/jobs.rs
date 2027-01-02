//! The page of what else a magnetic key can do (design/mock/magnetic.js, scenes `in-more*`), as plain data. Choosing a job sends nothing; "Use it" does.
//! The other key is chosen in the drawing: what a person types is never read.

use dc_api::ApiError;
use dc_api::input_devices::{
    Counts, InputSnapshot, JobChange, KeyAction, KeyJob, KeyJobs, KeyOffer, KeyPosition,
    KeyRequest, KeyStroke, KeysFor, PairWays, is_single, second_point_note,
};

use super::by_depth::{DeepDraft, DeepView, deep_view, why_not};
use super::{
    Ask, Count, Drawing, KeyAsks, KeyCopyChoice, KeysPage, Now, OlderCopies, ReadEnd, Told,
    WriteLine, action_name, drawing, from_words, name, names, off_note, with, without_keys,
};

/// The title of the row that leads to the page.
pub const JOBS_ROW: &str = "Second jobs";
/// The title over the drawing.
pub const JOBS_TITLE: &str = "What else a key can do";
/// Where the keyboard keeps its pairs by letter: what is confirmed, and what is not.
const BY_LETTER: &str = "The keyboard does this itself, also on another computer. It confirms each pair. It is then asked to keep them when it is \
                         unplugged, but it does not say whether it did: look here again after it was unplugged once.";
/// How long a tap is at first, in milliseconds.
const USUAL: u16 = 200;

/// A kind of second job, as a chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    /// None.
    Nothing,
    /// Of two keys the last one that is pressed.
    LastWins,
    /// The same on a keyboard on which another one can win, too, or none.
    OneOfTwo,
    /// Another key when it is only tapped.
    TapHold,
    /// A press stays.
    Stays,
    /// Up to four things by how deep it is.
    ByDepth,
}

impl JobKind {
    /// What it is called.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Nothing => "Nothing more",
            Self::LastWins => "Last key wins",
            Self::OneOfTwo => "One of two",
            Self::TapHold => "Tap and hold",
            Self::Stays => "Stays on",
            Self::ByDepth => "By depth",
        }
    }

    /// Whether it is a pair of keys of which not both count.
    fn is_pair(self) -> bool {
        matches!(self, Self::LastWins | Self::OneOfTwo)
    }
}

/// What is chosen on the page and not sent. Only the page keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobDraft {
    /// The key it is for: with another key it is over.
    pub key: KeyPosition,
    /// The job that is open.
    pub kind: JobKind,
    /// The other key.
    pub other: Option<KeyPosition>,
    /// Of two keys the one that counts; `None` for the last one pressed.
    pub counts: Option<Counts>,
    /// The next click in the drawing is that key.
    pub picking: bool,
    /// How long a tap is at most, in milliseconds.
    pub within: u16,
    /// What it does by depth.
    pub deep: DeepDraft,
}

impl JobDraft {
    /// The same with something else by depth, and no key being chosen.
    pub(super) fn deep(self, deep: DeepDraft) -> Self {
        Self {
            deep,
            picking: false,
            ..self
        }
    }

    /// Of `key`, with `kind` open.
    #[must_use]
    pub fn new(key: KeyPosition, kind: JobKind) -> Self {
        Self {
            key,
            kind,
            other: None,
            counts: None,
            picking: false,
            within: USUAL,
            deep: DeepDraft::default(),
        }
    }
}

/// What a click in the drawing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobClick {
    /// Opens this key.
    Open(KeyPosition),
    /// Changes the draft.
    Draft(JobDraft),
}

/// One key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobCell {
    /// Which one.
    pub position: KeyPosition,
    /// What a screen reader says.
    pub label: String,
    /// What is printed on it.
    pub cap: String,
    /// Its job, in a word.
    pub tag: &'static str,
    /// It has a job.
    pub has: bool,
    /// A change of it waits.
    pub pending: bool,
    /// It is the open one, or the other one.
    pub on: bool,
}

/// The row of the other key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondKey {
    /// Its title.
    pub title: &'static str,
    /// What it is for.
    pub sub: String,
    /// The key.
    pub name: Option<String>,
    /// The button, and the draft after a click on it; `None` when the keyboard has the job already.
    pub button: Option<(&'static str, JobDraft)>,
}

/// Which of the two keys counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairWay {
    /// What the chosen way does.
    pub sub: String,
    /// The chips, each with the draft after a click.
    pub chips: Vec<(String, JobDraft)>,
    /// The one that is chosen.
    pub at: usize,
    /// Whether another one can be chosen now.
    pub enabled: bool,
}

impl PairWay {
    /// The title of the row.
    pub const TITLE: &str = "Which one counts";
}

/// How long a tap is at most. The places are steps of 10 ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapTime {
    /// The place.
    pub at: i8,
    /// The draft with another place; `None` when it cannot be moved.
    pub draft: Option<JobDraft>,
}

impl TapTime {
    /// The first and the last place.
    pub const ENDS: (i8, i8) = (1, 100);

    /// In words.
    #[must_use]
    pub fn words(self) -> String {
        format!(
            "{} ms",
            u16::from(self.at.unsigned_abs()).saturating_mul(10)
        )
    }

    /// The draft with the place `at`.
    #[must_use]
    pub fn to(self, at: i8) -> Option<JobDraft> {
        let within = u16::from(at.unsigned_abs()).saturating_mul(10);
        self.draft.map(|draft| JobDraft { within, ..draft })
    }
}

/// The key that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenJob {
    /// Its name.
    pub name: String,
    /// Why it has no job and gets none.
    pub fixed: Option<String>,
    /// The chips, each with the draft after a click; none for a fixed key.
    pub kinds: Vec<(JobKind, JobDraft)>,
    /// The one that is open.
    pub kind: JobKind,
    /// Whether another kind can be chosen: a key that has a job keeps it until that is taken off.
    pub is_free: bool,
    /// What it does: title and line, where there is no other key to choose.
    pub what: Option<(&'static str, String)>,
    /// The other key.
    pub second: Option<SecondKey>,
    /// Which of the two counts, on a keyboard that knows more than one way.
    pub way: Option<PairWay>,
    /// Whose keys belong to the pair, on a keyboard that counts by letter.
    pub letters: Option<String>,
    /// Why there can be no pair at all.
    pub full: Option<String>,
    /// What it does by depth.
    pub deep: Option<DeepView>,
    /// How long a tap is.
    pub time: Option<TapTime>,
    /// Whether some games forbid it.
    pub warns: bool,
    /// "Use it": what it asks for once everything is chosen, and why it cannot be used.
    pub use_it: Option<(Option<KeyRequest>, String)>,
    /// "Take it off": whether it can be used now, and what it asks for.
    pub off: Option<(bool, KeyRequest)>,
}

/// The page.
#[derive(Debug, Clone, PartialEq)]
pub struct JobsView {
    /// The choice between older copies, when there is one to make.
    pub older: Option<OlderCopies>,
    /// Every key, in the order of the offers.
    pub keys: Vec<JobCell>,
    /// How they are drawn.
    pub drawing: Drawing,
    /// How many have a job.
    pub count: Count,
    /// How to choose one.
    pub hint: &'static str,
    /// The one that is open.
    pub chosen: Option<ChosenJob>,
    /// The line about the last change.
    pub line: WriteLine,
    /// What "Try again" asks for, when the line offers it.
    pub retry: Option<KeyRequest>,
    /// The footnote.
    pub footnote: String,
    /// The open key, and what is chosen for it.
    draft: Option<JobDraft>,
    /// The keys that can be chosen in the drawing, each with the draft after a click.
    can_be_other: Vec<(KeyPosition, JobDraft)>,
}

impl JobsView {
    /// What a click on the key at `position` does.
    #[must_use]
    pub fn click(&self, position: KeyPosition) -> Option<JobClick> {
        if !self.draft.is_some_and(|d| d.picking) {
            return Some(JobClick::Open(position));
        }
        let mut all = self.can_be_other.iter();
        all.find(|(at, _)| *at == position)
            .map(|(_, draft)| JobClick::Draft(*draft))
    }
}

/// Whether the device has the page.
#[must_use]
pub fn has_jobs(s: &InputSnapshot, read: ReadEnd<'_>) -> bool {
    match &s.keys {
        Some(keys) => keys.jobs.any(),
        None => super::has_depths(s, read),
    }
}

/// The line under the row that leads to the page.
pub(in crate::view::input) fn jobs_sub(s: &InputSnapshot) -> Option<String> {
    let keys = s.keys.as_ref().filter(|k| k.jobs.any())?;
    let n = with_job(keys).count();
    Some(match n {
        0 => "No key has one".to_owned(),
        1 => "1 key has one".to_owned(),
        n => format!("{n} keys have one"),
    })
}

/// The keys that have a second job.
fn with_job(keys: &super::InputKeys) -> impl Iterator<Item = KeyPosition> {
    // A letter can be on several layers; the page shows the first.
    let all = keys.physical().map(|offer| offer.position);
    all.filter(|at| keys.job(*at).is_some_and(|j| j != KeyJob::None))
}

/// A job in a word, below the name of its key.
fn tag(job: KeyJob) -> &'static str {
    match job {
        KeyJob::None => "",
        KeyJob::LastWins { .. } => "last",
        KeyJob::OneOf { counts, .. } => match counts {
            Counts::This | Counts::Other => "one",
            Counts::Deeper => "deep",
            Counts::Neither => "none",
        },
        KeyJob::TapHold { .. } => "hold",
        KeyJob::Stays { .. } => "on",
        KeyJob::ByDepth(_) => "depth",
        KeyJob::Other => "other",
    }
}

/// The page of the second jobs of `s`, with the key `open` and what is chosen for it.
#[must_use]
pub fn jobs_page(
    s: &InputSnapshot,
    read: ReadEnd<'_>,
    asks: KeyAsks<'_>,
    (open, draft): (Option<KeyPosition>, Option<JobDraft>),
    now: &Now,
) -> KeysPage<JobsView> {
    match &s.keys {
        Some(keys) => {
            let told = Told::new(s, keys, asks);
            KeysPage::Shown(Box::new(told.jobs(asks.copy, open, draft, now)))
        }
        None => without_keys(s, read, JOBS_TITLE),
    }
}

/// The kinds of a second job that a key can be given, each with the choice that a click on it begins.
fn kinds_of(
    jobs: KeyJobs,
    draft: JobDraft,
    key: KeyPosition,
) -> impl Iterator<Item = (JobKind, JobDraft)> {
    let all = [
        (true, JobKind::Nothing),
        (jobs.last_wins && jobs.one_of.is_none(), JobKind::LastWins),
        (jobs.one_of.is_some(), JobKind::OneOfTwo),
        (jobs.tap_hold, JobKind::TapHold),
        (jobs.stays, JobKind::Stays),
        (jobs.by_depth.is_some(), JobKind::ByDepth),
    ];
    let shown = all.into_iter().filter(move |k| k.0 || draft.kind == k.1);
    shown.map(move |(_, kind)| {
        let deep = DeepDraft::new(jobs.by_depth);
        (kind, JobDraft::new(key, kind).deep(deep))
    })
}

/// What is said of a key that a change left with half of a second job.
fn half_of_a_job(name: &str, copy_differs: bool, keys_for: KeysFor) -> (&'static str, String) {
    let back = if copy_differs {
        "Taking it off gives it back what it had."
    } else if keys_for == KeysFor::Mac {
        "The saved copy is damaged in the same way, so what this key did before is not known. Give it a key on the keys page."
    } else {
        "The saved copy is damaged in the same way, so what this key did before is not known. Taking it off gives the key the job it had when new."
    };
    (
        "Half of a second job",
        format!("A change was cut off, and {name} has only half of a second job. {back}"),
    )
}

impl Told<'_> {
    pub(super) fn job(&self, position: KeyPosition) -> Option<KeyJob> {
        self.keys.job(position)
    }

    fn jobs(
        &self,
        copy: Ask<'_, KeyCopyChoice>,
        open: Option<KeyPosition>,
        draft: Option<JobDraft>,
        now: &Now,
    ) -> JobsView {
        let offers: Vec<&KeyOffer> = self.keys.physical().collect();
        let drawing = drawing(self.s, &offers);
        let picked = offers.iter().find(|o| Some(o.position) == open);
        let had = || {
            offers
                .iter()
                .find(|o| self.job(o.position).is_some_and(|j| j != KeyJob::None))
        };
        let one = picked.or_else(had).or(offers.first()).copied();
        let draft = one.map(|o| self.draft(o, draft));
        let other = draft.and_then(|d| d.other);
        let n = with_job(self.keys).count();
        let (line, retry) = self.line();
        let kept = self.keeps("does");
        let not_tried = if self.keys.jobs.by_letter.is_some() {
            self.s.pairs_not_tried()
        } else {
            self.s.jobs_not_tried()
        };
        let kept = if self.keys.jobs.repeats {
            format!(
                "{kept} A key with a second job has no other changes on the pages about keys and depth until you take the job off."
            )
        } else if self.keys.jobs.by_letter.is_some() {
            BY_LETTER.to_owned()
        } else {
            kept
        };
        let picking = draft.filter(|d| d.picking).map(|d| d.kind);
        JobsView {
            older: self.older(copy, now),
            keys: offers
                .iter()
                .map(|o| self.job_cell(o, one, other))
                .collect(),
            count: Count {
                text: match n {
                    0 => "No key has a second job".to_owned(),
                    1 => "1 key has a second job".to_owned(),
                    n => format!("{n} keys have a second job"),
                },
                some: n > 0,
            },
            hint: match &drawing {
                _ if picking == Some(JobKind::ByDepth) => "Click the key to type.",
                _ if picking.is_some() => "Click the second key.",
                Drawing::Board(board) if !board.as_built => {
                    "Choose a key. They are in the order of a list, not as on the keyboard."
                }
                Drawing::Board(_) | Drawing::List(_) => "Choose a key.",
            },
            drawing,
            chosen: one.zip(draft).map(|(o, d)| self.chosen_job(o, d)),
            line,
            retry,
            footnote: if self.old {
                format!("{}{}", from_words(&self.keys.map, now), off_note(self.s))
            } else {
                with(kept, not_tried)
            },
            can_be_other: draft.map_or_else(Vec::new, |d| {
                let all = offers.iter().map(|o| o.position);
                all.filter_map(|p| Some((p, self.with_other(d, p)?)))
                    .collect()
            }),
            draft,
        }
    }

    fn kind_of(&self, job: KeyJob) -> Option<JobKind> {
        match job {
            KeyJob::None => Some(JobKind::Nothing),
            KeyJob::LastWins { .. } if self.keys.jobs.one_of.is_none() => Some(JobKind::LastWins),
            KeyJob::LastWins { .. } | KeyJob::OneOf { .. } => Some(JobKind::OneOfTwo),
            KeyJob::TapHold { .. } => Some(JobKind::TapHold),
            KeyJob::Stays { .. } => Some(JobKind::Stays),
            KeyJob::ByDepth(_) => Some(JobKind::ByDepth),
            KeyJob::Other => None,
        }
    }

    /// What is open for `offer`: what the person chose, or what the keyboard has.
    fn draft(&self, offer: &KeyOffer, draft: Option<JobDraft>) -> JobDraft {
        let key = offer.position;
        let has = self.job(key).unwrap_or(KeyJob::None);
        let now = self.kind_of(has).unwrap_or(JobKind::Nothing);
        let way = |d: &JobDraft| d.kind == JobKind::OneOfTwo && d.other.is_some();
        let at_once = self.keys.jobs.by_depth.is_some_and(|can| can.at_once);
        let deep = |d: &JobDraft| at_once && d.kind == JobKind::ByDepth && now == JobKind::ByDepth;
        let same = |d: &JobDraft| deep(d) || (way(d) && d.other == has.partner());
        match draft.filter(|d| d.key == key) {
            // Another job is chosen only once it has none; another way for the same two keys at once, and
            // other things by depth.
            Some(draft) if has == KeyJob::None || same(&draft) => draft,
            Some(_) | None => JobDraft {
                other: has.partner(),
                counts: match has {
                    KeyJob::OneOf { counts, .. } => Some(counts),
                    KeyJob::None
                    | KeyJob::LastWins { .. }
                    | KeyJob::TapHold { .. }
                    | KeyJob::Stays { .. }
                    | KeyJob::ByDepth(_)
                    | KeyJob::Other => None,
                },
                deep: if let KeyJob::ByDepth(job) = has {
                    DeepDraft::of(job)
                } else {
                    DeepDraft::default()
                },
                ..JobDraft::new(key, now)
            },
        }
    }

    /// `draft` after a click on the key at `position` in the drawing; `None` when that one cannot be chosen. One that has a job can be clicked: the
    /// page then says why not.
    fn with_other(&self, draft: JobDraft, position: KeyPosition) -> Option<JobDraft> {
        let offer = self.keys.offers.iter().find(|o| o.position == position);
        let free = offer.is_some_and(|o| o.read_only.is_none()) && position != draft.key;
        let can = match draft.kind {
            JobKind::LastWins | JobKind::OneOfTwo => free,
            JobKind::TapHold => self.types(position).is_some() && position != draft.key,
            JobKind::ByDepth => {
                // The key itself, too: it can go on typing its own letter.
                let key = self.types(position).filter(|key| is_single(*key))?;
                return Some(draft.deep(draft.deep.and(key)?));
            }
            JobKind::Nothing | JobKind::Stays => false,
        };
        can.then_some(JobDraft {
            other: Some(position),
            picking: false,
            ..draft
        })
    }

    /// The key that the one at `position` types now.
    fn types(&self, position: KeyPosition) -> Option<KeyStroke> {
        match self.does(position)? {
            KeyAction::Key(stroke) => Some(stroke),
            KeyAction::Off
            | KeyAction::Mouse(_)
            | KeyAction::Media(_)
            | KeyAction::Function(_)
            | KeyAction::Other(_) => None,
        }
    }

    fn job_cell(
        &self,
        offer: &KeyOffer,
        open: Option<&KeyOffer>,
        other: Option<KeyPosition>,
    ) -> JobCell {
        let position = offer.position;
        let job = self.job(position).unwrap_or(KeyJob::None);
        let says = match self.kind_of(job) {
            Some(JobKind::Nothing) => String::new(),
            Some(kind) => format!(", {}", kind.label().to_lowercase()),
            None => ", another second job".to_owned(),
        };
        JobCell {
            position,
            label: format!("{}{says}", names::plain_name(offer)),
            cap: names::cap_of(offer, self.does(position)),
            tag: tag(job),
            has: job != KeyJob::None,
            pending: match self.waits {
                Some(KeyRequest::Job(of, change)) => {
                    of == position || self.pair_of(of, change) == Some(position)
                }
                Some(KeyRequest::PutAllBack) => {
                    self.keys.changed_jobs.iter().any(|(p, _)| *p == position)
                }
                Some(
                    KeyRequest::One(..)
                    | KeyRequest::Depth(..)
                    | KeyRequest::Deeper(..)
                    | KeyRequest::Depths(..)
                    | KeyRequest::Macro(_)
                    | KeyRequest::Ready(_)
                    | KeyRequest::Unready
                    | KeyRequest::Keep
                    | KeyRequest::Profile(_),
                )
                | None => false,
            },
            on: open.is_some_and(|o| o.position == position) || other == Some(position),
        }
    }

    /// The other key that `change` of the one at `position` is about.
    fn pair_of(&self, position: KeyPosition, change: JobChange) -> Option<KeyPosition> {
        let job = match change {
            JobChange::Use(job) => job,
            JobChange::Off => self.job(position)?,
        };
        job.partner()
    }

    /// What it does by depth. On some keyboards that is not changed while it is in use.
    fn deep(&self, draft: JobDraft, is_set: bool, free: bool) -> DeepView {
        let can = self.keys.jobs.by_depth;
        let at_once = !is_set || can.is_some_and(|can| can.at_once);
        deep_view(draft, can, free && at_once)
    }

    fn chosen_job(&self, offer: &KeyOffer, draft: JobDraft) -> ChosenJob {
        let (key, name) = (offer.position, names::plain_name(offer));
        let has = self.job(key).unwrap_or(KeyJob::None);
        let is_set = has != KeyJob::None;
        let half = self.keys.more.half.contains(&Some(key));
        let fixed = match (&offer.read_only, has) {
            (Some(why), _) => Some(format!(
                "It gets no second job here: {}.",
                why.trim_end_matches('.')
            )),
            (None, KeyJob::Other) if !half => Some(
                "It has a job that Device Center does not know well enough, and leaves alone."
                    .to_owned(),
            ),
            (None, _) => None,
        };
        let free = self.enabled && self.chose();
        let jobs = self.keys.jobs;
        let kinds = kinds_of(jobs, draft, key);
        let nothing = fixed.is_some() || half;
        let is_deep = !nothing && draft.kind == JobKind::ByDepth;
        let other_deep = is_deep && !draft.deep.is(has, jobs.by_depth);
        let another =
            !nothing && is_set && (other_deep || Self::pair(draft).is_some_and(|job| job != has));
        ChosenJob {
            is_free: !is_set,
            way: (!nothing && draft.kind == JobKind::OneOfTwo)
                .then(|| self.way(&name, draft, free)),
            kinds: if nothing { Vec::new() } else { kinds.collect() },
            kind: draft.kind,
            what: if half && fixed.is_none() {
                // A half that the copy has too is not among what was changed here.
                let ours = self.keys.changed_jobs.iter().any(|(at, _)| *at == key);
                Some(half_of_a_job(&name, ours, self.keys.more.keys_for))
            } else if nothing {
                None
            } else {
                self.what(&name, draft.kind, has)
            },
            second: if nothing {
                None
            } else {
                self.second(&name, draft, has, free)
            },
            deep: is_deep.then(|| self.deep(draft, is_set, free)),
            letters: (!nothing).then(|| self.letters(&name, draft)).flatten(),
            full: (!nothing && !is_set).then(|| self.full(draft)).flatten(),
            time: (!nothing && draft.kind == JobKind::TapHold && !self.keys.jobs.own_tap_time)
                .then(|| {
                    let within = match has {
                        KeyJob::TapHold { within, .. } => within,
                        KeyJob::None
                        | KeyJob::LastWins { .. }
                        | KeyJob::OneOf { .. }
                        | KeyJob::Stays { .. }
                        | KeyJob::ByDepth(_)
                        | KeyJob::Other => draft.within,
                    };
                    let (first, last) = TapTime::ENDS;
                    let at = within.checked_div(10).and_then(|w| i8::try_from(w).ok());
                    TapTime {
                        at: at.unwrap_or(last).clamp(first, last),
                        draft: (free && !is_set).then_some(draft),
                    }
                }),
            warns: !nothing && draft.kind.is_pair(),
            use_it: (another || (!nothing && !is_set && draft.kind != JobKind::Nothing))
                .then(|| self.use_it(draft, free)),
            off: (half && fixed.is_none() && !self.by_hand(key) || is_set && !nothing && !another)
                .then_some((free, KeyRequest::Job(key, JobChange::Off))),
            name,
            fixed,
        }
    }

    /// Whether half of a job at `key` can only be mended by giving the key a key: on the keys for a Mac, when the copy has the same.
    fn by_hand(&self, key: KeyPosition) -> bool {
        let ours = self.keys.changed_jobs.iter().any(|(at, _)| *at == key);
        self.keys.more.keys_for == KeysFor::Mac && !ours
    }

    fn what(&self, name: &str, kind: JobKind, has: KeyJob) -> Option<(&'static str, String)> {
        match kind {
            JobKind::Nothing => Some((
                JobKind::Nothing.label(),
                format!("{name} does one thing, however it is pressed."),
            )),
            JobKind::Stays if has == (KeyJob::Stays { repeats: true }) => Some((
                "One press turns it on, the next one off",
                "While it is on, the key is pressed again and again.".to_owned(),
            )),
            JobKind::Stays if !self.keys.jobs.lets_go => Some((
                "One press turns it on, the next one off",
                "However long you hold it, it stays pressed until you press it again.".to_owned(),
            )),
            JobKind::Stays => Some((
                "One press turns it on, the next one off",
                "Held a little longer, it works as usual and ends when you let go.".to_owned(),
            )),
            JobKind::LastWins | JobKind::OneOfTwo | JobKind::TapHold | JobKind::ByDepth => None,
        }
    }

    /// What is said about a tap, and on a keyboard with its own time for it, that it has one.
    fn own_time_too(&self, mut sub: String) -> String {
        if self.keys.jobs.own_tap_time {
            sub.push_str(
                " How long a tap can be is the keyboard's own, and is set in the maker's app.",
            );
        }
        sub
    }

    /// Which keys belong to the pair, where it counts by letter.
    fn letters(&self, name: &str, draft: JobDraft) -> Option<String> {
        self.keys.jobs.by_letter.filter(|_| draft.kind.is_pair())?;
        let both = draft.other.map(|o| format!("{name} or {}", self.switch(o)));
        let both = both.unwrap_or_else(|| "one of the two letters".to_owned());
        Some(format!(
            "Every key that types {both} belongs to the pair, on every layer."
        ))
    }

    /// That every place for a pair is in use.
    fn full(&self, draft: JobDraft) -> Option<String> {
        let room = self.keys.jobs.by_letter;
        let room = room.filter(|room| draft.kind.is_pair() && room.free == 0)?;
        Some(format!(
            "The keyboard has room for {} pairs, and all are in use. Take one off first.",
            room.all
        ))
    }

    /// The pair that `draft` is about, once both keys are chosen.
    fn pair(draft: JobDraft) -> Option<KeyJob> {
        let with = draft.other.filter(|_| draft.kind.is_pair())?;
        Some(match draft.counts {
            None => KeyJob::LastWins { with },
            Some(counts) => KeyJob::OneOf { with, counts },
        })
    }

    /// Which of the two keys counts.
    fn way(&self, name: &str, draft: JobDraft, enabled: bool) -> PairWay {
        let other = draft.other.map(|o| self.switch(o));
        let other = other.unwrap_or_else(|| "the other key".to_owned());
        let mut ways = vec![
            None,
            Some(Counts::This),
            Some(Counts::Other),
            Some(Counts::Deeper),
            Some(Counts::Neither),
        ];
        if self.keys.jobs.by_letter.is_some() {
            // Ordinary switches do not know it.
            ways.retain(|way| *way != Some(Counts::Deeper));
        }
        let label = |counts| match counts {
            None => "Last pressed".to_owned(),
            Some(Counts::This) => format!("Always {name}"),
            Some(Counts::Other) => format!("Always {other}"),
            Some(Counts::Deeper) => "The deeper one".to_owned(),
            Some(Counts::Neither) => "Neither".to_owned(),
        };
        let chips = ways.iter().map(|counts| {
            let counts = *counts;
            (label(counts), JobDraft { counts, ..draft })
        });
        let held = match draft.counts {
            None => "only the one pressed last counts".to_owned(),
            Some(Counts::This) => format!("only {name} counts"),
            Some(Counts::Other) => format!("only {other} counts"),
            Some(Counts::Deeper) => "only the one that is further down counts".to_owned(),
            Some(Counts::Neither) => "none of them counts".to_owned(),
        };
        let then = match (self.keys.jobs.one_of, draft.counts) {
            (Some(PairWays::Known), None) => {
                " When it is let go, the other one counts again if it is still held.".to_owned()
            }
            (Some(PairWays::Known), Some(Counts::This)) => {
                format!(" When it is let go, {other} counts if it is still held.")
            }
            (Some(PairWays::Known), Some(Counts::Other)) => {
                format!(" When it is let go, {name} counts if it is still held.")
            }
            (Some(PairWays::Known), Some(Counts::Neither)) => {
                " When one is let go, the other one counts.".to_owned()
            }
            (Some(PairWays::WhileHeld), Some(Counts::Deeper)) => {
                " What happens when both are all the way down is not known.".to_owned()
            }
            (Some(PairWays::Known), Some(Counts::Deeper))
            | (
                Some(PairWays::WhileHeld),
                None | Some(Counts::This | Counts::Other | Counts::Neither),
            )
            | (None, _) => String::new(),
        };
        PairWay {
            sub: format!("While both are held, {held}.{then}"),
            at: ways
                .iter()
                .position(|w| *w == draft.counts)
                .unwrap_or_default(),
            chips: chips.collect(),
            enabled,
        }
    }

    fn second(&self, name: &str, draft: JobDraft, has: KeyJob, free: bool) -> Option<SecondKey> {
        let (title, sub) = match draft.kind {
            JobKind::LastWins => (
                "Together with",
                "While both are held, only the one pressed last counts. When it is let go, the other one counts again if it is still held."
                    .to_owned(),
            ),
            JobKind::OneOfTwo => (
                "Together with",
                "While both are held, not both of them count.".to_owned(),
            ),
            JobKind::TapHold => (
                "When it is only tapped",
                self.own_time_too(match self.does(draft.key) {
                    Some(KeyAction::Off | KeyAction::Other(_)) => {
                        "Held, it does what it did before. Tapped, it is this key.".to_owned()
                    }
                    Some(
                        KeyAction::Key(_)
                        | KeyAction::Mouse(_)
                        | KeyAction::Media(_)
                        | KeyAction::Function(_),
                    )
                    | None => format!(
                        "Held, it is {} as before. Tapped, it is this key.",
                        self.sentence(draft.key).unwrap_or_else(|| name.to_owned())
                    ),
                }),
            ),
            JobKind::Nothing | JobKind::Stays | JobKind::ByDepth => return None,
        };
        let tapped = if let KeyJob::TapHold { tap, .. } = has {
            Some(action_name(KeyAction::Key(tap)))
        } else if draft.kind == JobKind::TapHold {
            draft
                .other
                .and_then(|o| self.types(o))
                .map(|t| action_name(KeyAction::Key(t)))
        } else {
            draft.other.map(|o| self.switch(o))
        };
        let button = if draft.picking {
            (
                "Cancel",
                JobDraft {
                    picking: false,
                    ..draft
                },
            )
        } else if tapped.is_some() {
            let again = JobDraft {
                other: None,
                picking: true,
                ..draft
            };
            ("Another key\u{2026}", again)
        } else {
            (
                "Choose a key\u{2026}",
                JobDraft {
                    picking: true,
                    ..draft
                },
            )
        };
        Some(SecondKey {
            title,
            sub,
            name: tapped,
            button: (free && has == KeyJob::None).then_some(button),
        })
    }

    /// What to know before "Use it": that a point may be elsewhere than chosen.
    fn second_point_note(&self, job: KeyJob) -> Option<String> {
        let KeyJob::ByDepth(job) = job else {
            return None;
        };
        second_point_note(self.keys.jobs.by_depth?, &job)
    }

    /// What "Use it" asks for, or why not.
    fn use_it(&self, draft: JobDraft, free: bool) -> (Option<KeyRequest>, String) {
        let job = match draft.kind {
            JobKind::Nothing => None,
            JobKind::LastWins | JobKind::OneOfTwo => Self::pair(draft),
            JobKind::TapHold => {
                draft
                    .other
                    .and_then(|o| self.types(o))
                    .map(|tap| KeyJob::TapHold {
                        tap,
                        within: if self.keys.jobs.own_tap_time {
                            0
                        } else {
                            draft.within
                        },
                    })
            }
            JobKind::Stays => Some(KeyJob::Stays { repeats: false }),
            JobKind::ByDepth => {
                let can = self.keys.jobs.by_depth;
                if let Some(why) = why_not(draft.deep, can, &self.switch(draft.key)) {
                    return (None, why);
                }
                draft.deep.kept(can).ok().map(KeyJob::ByDepth)
            }
        };
        let Some(job) = job else {
            return (None, String::new());
        };
        let change = JobChange::Use(job);
        match self.keys.can_get(draft.key, change) {
            Ok(()) => (
                free.then_some(KeyRequest::Job(draft.key, change)),
                self.second_point_note(job).unwrap_or_default(),
            ),
            Err(_)
                if let Some(other) = draft.other
                    && draft.kind.is_pair()
                    && self.job(other).is_some_and(|j| j != KeyJob::None) =>
            {
                let other = self.switch(other);
                (
                    None,
                    format!("{other} has another job. Take that off first."),
                )
            }
            // The line above says it.
            Err(_) if self.full(draft).is_some() => (None, String::new()),
            Err(ApiError::Refused { reason }) => (None, crate::view::kit::sentence(reason)),
            Err(error) => (None, crate::view::kit::sentence(&error.to_string())),
        }
    }

    /// A change of a second job in words: "\"Last key wins\" for A and D".
    pub(super) fn say_job(&self, position: KeyPosition, change: JobChange) -> String {
        let key = self.switch(position);
        let JobChange::Use(job) = change else {
            return format!("{key} without a second job");
        };
        let label = self.kind_of(job).map_or("another job", JobKind::label);
        match job.partner() {
            Some(with) => format!(
                "\u{201c}{label}\u{201d} for {key} and {}",
                self.switch(with)
            ),
            None => format!("\u{201c}{label}\u{201d} for {key}"),
        }
    }

    /// The line about a change of a second job that was not confirmed, and what "Try again" asks for.
    pub(super) fn job_not_taken(
        &self,
        (position, change): (KeyPosition, JobChange),
    ) -> (WriteLine, Option<KeyRequest>) {
        let said = format!(
            "{} did not confirm {}.",
            name(self.s),
            self.say_job(position, change)
        );
        let other = self.pair_of(position, change);
        let has = |p| self.job(p).is_some_and(|j| j != KeyJob::None);
        let still = if self.old {
            " What it has now is not known.".to_owned()
        } else {
            match (change, other) {
                (JobChange::Use(_), Some(other)) if has(position) != has(other) => {
                    let (took, not) = if has(position) {
                        (position, other)
                    } else {
                        (other, position)
                    };
                    let (took, not) = (self.switch(took), self.switch(not));
                    format!(
                        " {took} took it and {not} did not. Take it off {took}, then try again."
                    )
                }
                (JobChange::Use(_), _) if !has(position) => " It has no second job.".to_owned(),
                (JobChange::Off, _) if has(position) => " It still has it.".to_owned(),
                (JobChange::Use(_) | JobChange::Off, _) => String::new(),
            }
        };
        let text = format!("{said}{still}");
        if self.keys.can_get(position, change).is_err() {
            // One of the two has it: the way on is to take it off.
            return (WriteLine::Refused(text), None);
        }
        let again = self.enabled.then_some(KeyRequest::Job(position, change));
        (WriteLine::NotConfirmed { text }, again)
    }
}

/// Whether the change that failed is one of a second job, for the notice on another page.
pub(super) fn failed_job(told: &Told<'_>, position: KeyPosition) -> String {
    let job = told.job(position).filter(|_| !told.old);
    let has = match job {
        None => "what second job it has now is not known",
        Some(KeyJob::None) => "still without a second job",
        Some(_) => "still with a second job",
    };
    format!("{}: {has}", told.switch(position))
}
