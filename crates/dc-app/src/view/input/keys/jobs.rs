//! The page of what else a magnetic key can do (design/mock/magnetic.js, scenes `in-more*`), as plain data. Choosing a job sends nothing; "Use it" does.
//! The other key is chosen in the drawing: what a person types is never read.

use dc_api::ApiError;
use dc_api::input_devices::{
    InputSnapshot, JobChange, KeyAction, KeyJob, KeyOffer, KeyPosition, KeyRequest, KeyStroke,
};

use super::{
    Ask, Count, Drawing, KeyAsks, KeyCopyChoice, KeysPage, Now, OlderCopies, ReadEnd, Told,
    WriteLine, action_name, drawing, from_words, name, names, off_note, with, without_keys,
};

/// The title of the row that leads to the page.
pub const JOBS_ROW: &str = "Second jobs";
/// The title over the drawing.
pub const JOBS_TITLE: &str = "What else a key can do";
/// How long a tap is at first, in milliseconds.
const USUAL: u16 = 200;

/// A kind of second job, as a chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    /// None.
    Nothing,
    /// Of two keys the last one that is pressed.
    LastWins,
    /// Another key when it is only tapped.
    TapHold,
    /// A press stays.
    Stays,
}

impl JobKind {
    /// What it is called.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Nothing => "Nothing more",
            Self::LastWins => "Last key wins",
            Self::TapHold => "Tap and hold",
            Self::Stays => "Stays on",
        }
    }

    fn of(job: KeyJob) -> Option<Self> {
        match job {
            KeyJob::None => Some(Self::Nothing),
            KeyJob::LastWins { .. } => Some(Self::LastWins),
            KeyJob::TapHold { .. } => Some(Self::TapHold),
            KeyJob::Stays { .. } => Some(Self::Stays),
            KeyJob::Other => None,
        }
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
    /// The next click in the drawing is that key.
    pub picking: bool,
    /// How long a tap is at most, in milliseconds.
    pub within: u16,
}

impl JobDraft {
    /// Of `key`, with `kind` open.
    #[must_use]
    pub fn new(key: KeyPosition, kind: JobKind) -> Self {
        Self {
            key,
            kind,
            other: None,
            picking: false,
            within: USUAL,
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
    /// What it does: title and line, where there is no other key to choose.
    pub what: Option<(&'static str, String)>,
    /// The other key.
    pub second: Option<SecondKey>,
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
    /// The keys that can be the other one.
    can_be_other: Vec<KeyPosition>,
}

impl JobsView {
    /// What a click on the key at `position` does.
    #[must_use]
    pub fn click(&self, position: KeyPosition) -> Option<JobClick> {
        match self.draft.filter(|d| d.picking) {
            None => Some(JobClick::Open(position)),
            Some(draft) => self
                .can_be_other
                .contains(&position)
                .then_some(JobClick::Draft(JobDraft {
                    other: Some(position),
                    picking: false,
                    ..draft
                })),
        }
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
    let has = |d: &&super::KeyDepth| d.job.is_some_and(|j| j != KeyJob::None);
    keys.depths.iter().filter(has).map(|d| d.position)
}

/// A job in a word, below the name of its key.
fn tag(job: KeyJob) -> &'static str {
    match job {
        KeyJob::None => "",
        KeyJob::LastWins { .. } => "last",
        KeyJob::TapHold { .. } => "hold",
        KeyJob::Stays { .. } => "on",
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

impl Told<'_> {
    pub(super) fn job(&self, position: KeyPosition) -> Option<KeyJob> {
        self.depth(position)?.job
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
        let kept = if self.keys.jobs.repeats {
            format!(
                "{kept} A key with a second job has no other changes on the pages about keys and depth until you take the job off."
            )
        } else {
            kept
        };
        let picking = draft.is_some_and(|d| d.picking);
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
                _ if picking => "Click the second key.",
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
                with(kept, self.s.jobs_not_tried())
            },
            can_be_other: draft.map_or_else(Vec::new, |d| {
                let all = offers.iter().map(|o| o.position);
                all.filter(|p| self.can_be_other(d, *p)).collect()
            }),
            draft,
        }
    }

    /// What is open for `offer`: what the person chose, or what the keyboard has.
    fn draft(&self, offer: &KeyOffer, draft: Option<JobDraft>) -> JobDraft {
        let key = offer.position;
        let has = self.job(key).unwrap_or(KeyJob::None);
        let now = JobKind::of(has).unwrap_or(JobKind::Nothing);
        match draft.filter(|d| d.key == key) {
            // Another job is chosen only once it has none.
            Some(draft) if has == KeyJob::None => draft,
            Some(_) | None => JobDraft {
                other: match has {
                    KeyJob::LastWins { with } => Some(with),
                    KeyJob::None
                    | KeyJob::TapHold { .. }
                    | KeyJob::Stays { .. }
                    | KeyJob::Other => None,
                },
                ..JobDraft::new(key, now)
            },
        }
    }

    /// Whether the key at `position` can be the other one of `draft`. One that has a job can be clicked: the page then says why not.
    fn can_be_other(&self, draft: JobDraft, position: KeyPosition) -> bool {
        let offer = self.keys.offers.iter().find(|o| o.position == position);
        let free = offer.is_some_and(|o| o.read_only.is_none()) && position != draft.key;
        match draft.kind {
            JobKind::LastWins => free,
            JobKind::TapHold => self.types(position).is_some() && position != draft.key,
            JobKind::Nothing | JobKind::Stays => false,
        }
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
        let says = match JobKind::of(job) {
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
                    | KeyRequest::Keep,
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
        match job {
            KeyJob::LastWins { with } => Some(with),
            KeyJob::None | KeyJob::TapHold { .. } | KeyJob::Stays { .. } | KeyJob::Other => None,
        }
    }

    fn chosen_job(&self, offer: &KeyOffer, draft: JobDraft) -> ChosenJob {
        let (key, name) = (offer.position, names::plain_name(offer));
        let has = self.job(key).unwrap_or(KeyJob::None);
        let is_set = has != KeyJob::None;
        let fixed = match (&offer.read_only, has) {
            (Some(why), _) => Some(format!(
                "It gets no second job here: {}.",
                why.trim_end_matches('.')
            )),
            (None, KeyJob::Other) => Some(
                "It has a job that Device Center does not know well enough, and leaves alone."
                    .to_owned(),
            ),
            (None, _) => None,
        };
        let free = self.enabled && self.chose();
        let jobs = self.keys.jobs;
        let kinds = [
            (true, JobKind::Nothing),
            (jobs.last_wins, JobKind::LastWins),
            (jobs.tap_hold, JobKind::TapHold),
            (jobs.stays, JobKind::Stays),
        ];
        let kinds = kinds.into_iter().filter(|k| k.0 || draft.kind == k.1);
        let kinds = kinds.map(|(_, kind)| (kind, JobDraft::new(key, kind)));
        let nothing = fixed.is_some();
        ChosenJob {
            kinds: if nothing { Vec::new() } else { kinds.collect() },
            kind: draft.kind,
            what: if nothing {
                None
            } else {
                self.what(&name, draft.kind, has)
            },
            second: if nothing {
                None
            } else {
                self.second(&name, draft, has, free)
            },
            time: (!nothing && draft.kind == JobKind::TapHold).then(|| {
                let within = match has {
                    KeyJob::TapHold { within, .. } => within,
                    KeyJob::None
                    | KeyJob::LastWins { .. }
                    | KeyJob::Stays { .. }
                    | KeyJob::Other => draft.within,
                };
                let (first, last) = TapTime::ENDS;
                let at = within.checked_div(10).and_then(|w| i8::try_from(w).ok());
                TapTime {
                    at: at.unwrap_or(last).clamp(first, last),
                    draft: (free && !is_set).then_some(draft),
                }
            }),
            warns: !nothing && draft.kind == JobKind::LastWins,
            use_it: (!nothing && !is_set && draft.kind != JobKind::Nothing)
                .then(|| self.use_it(draft, free)),
            off: (is_set && !nothing).then_some((free, KeyRequest::Job(key, JobChange::Off))),
            name,
            fixed,
        }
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
            JobKind::Stays if !self.keys.jobs.repeats => Some((
                "One press turns it on, the next one off",
                "However long you hold it, it stays pressed until you press it again.".to_owned(),
            )),
            JobKind::Stays => Some((
                "One press turns it on, the next one off",
                "Held a little longer, it works as usual and ends when you let go.".to_owned(),
            )),
            JobKind::LastWins | JobKind::TapHold => None,
        }
    }

    fn second(&self, name: &str, draft: JobDraft, has: KeyJob, free: bool) -> Option<SecondKey> {
        let (title, sub) = match draft.kind {
            JobKind::LastWins => (
                "Together with",
                "While both are held, only the one pressed last counts. When it is let go, the other one counts again if it is still held."
                    .to_owned(),
            ),
            JobKind::TapHold => (
                "When it is only tapped",
                match self.does(draft.key) {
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
                },
            ),
            JobKind::Nothing | JobKind::Stays => return None,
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

    /// What "Use it" asks for, or why not.
    fn use_it(&self, draft: JobDraft, free: bool) -> (Option<KeyRequest>, String) {
        let job = match draft.kind {
            JobKind::Nothing => None,
            JobKind::LastWins => draft.other.map(|with| KeyJob::LastWins { with }),
            JobKind::TapHold => {
                draft
                    .other
                    .and_then(|o| self.types(o))
                    .map(|tap| KeyJob::TapHold {
                        tap,
                        within: draft.within,
                    })
            }
            JobKind::Stays => Some(KeyJob::Stays { repeats: false }),
        };
        let Some(job) = job else {
            return (None, String::new());
        };
        let change = JobChange::Use(job);
        match self.keys.can_get(draft.key, change) {
            Ok(()) => (
                free.then_some(KeyRequest::Job(draft.key, change)),
                String::new(),
            ),
            Err(_)
                if let Some(other) = draft.other
                    && draft.kind == JobKind::LastWins
                    && self.job(other).is_some_and(|j| j != KeyJob::None) =>
            {
                let other = self.switch(other);
                (
                    None,
                    format!("{other} has another job. Take that off first."),
                )
            }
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
        let label = JobKind::of(job).map_or("another job", JobKind::label);
        match job {
            KeyJob::LastWins { with } => {
                format!(
                    "\u{201c}{label}\u{201d} for {key} and {}",
                    self.switch(with)
                )
            }
            KeyJob::None | KeyJob::TapHold { .. } | KeyJob::Stays { .. } | KeyJob::Other => {
                format!("\u{201c}{label}\u{201d} for {key}")
            }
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
    let has = match job.map(JobKind::of) {
        None => "what second job it has now is not known",
        Some(Some(JobKind::Nothing)) => "still without a second job",
        Some(_) => "still with a second job",
    };
    format!("{}: {has}", told.switch(position))
}
