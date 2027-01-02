//! [`Kit`]: builds a [`Page`] row by row and settles the page's state at the end.

use dc_api::{DeviceSnapshot, Setting};
use dc_core::{DeviceClass, Freshness, Reading, Timestamp, WriteState};

use super::{
    CONFIRMED_NOTE, CONFIRMED_NOTE_HEADPHONES, Choice, Field, Group, ModeStrip, Opt, Page, Range,
    Row, SETTINGS_GROUP, SWITCH_SKELETON, Segment, Skeleton, Slider, Switch, VALUE_SKELETON, Value,
    on_off, sentence, unrecognised,
};
use crate::view::device::{can_write, display_name, link_is_connected};
use crate::view::galaxy::WriteLine;
use crate::view::labels::{ModeBlock, ModeButton, ModeStatus, earlier_status};
use crate::view::oppo::{EARLIER_NOTE, READING_NOTE};
use crate::view::skeleton::reading_in_flight;
use crate::view::sony_touch::OFF_NOTE;
use crate::view::time::{Now, day_time};
use crate::writes::Writes;

/// The most steps a slider can have (the widget counts them in an `i8`).
const MAX_STEPS: usize = 128;

/// What the page needs to know of the reading behind a row.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts of one reading"
)]
#[derive(Debug, Clone)]
struct Facts {
    in_flight: bool,
    has_value: bool,
    /// The device sent a value this app cannot name: it answered.
    unreadable: bool,
    waits: bool,
    /// When the value is from, if it is not current.
    old: Option<Timestamp>,
}

/// A row being built. Its methods change the row just added.
#[derive(Debug, Clone)]
pub struct Draft {
    row: Row,
    title: String,
    /// The value in words, as a read-only row shows it.
    words: Option<String>,
    skeleton: Option<Skeleton>,
    facts: Option<Facts>,
}

impl Draft {
    /// The line under the title. A row without a value keeps the line that says why.
    pub fn sub(&mut self, text: impl Into<String>) -> &mut Self {
        let text = Some(text.into());
        match &mut self.row {
            Row::Choice(c) => c.sub = text,
            Row::Switch(s) => s.sub = text,
            Row::Slider(s) => s.sub = text,
            Row::Value(v) if v.value.is_some() => v.sub = text,
            Row::Value(_) | Row::ModeStrip(_) | Row::Reason(_) => {}
        }
        self
    }

    /// A chip that offers something else for a value another row shows, such as what it was before. None of its chips
    /// is ever on, so nothing says so, and what became of a change is said by the row of the value. A refusal stays.
    pub fn offer(&mut self) -> &mut Self {
        if let Row::Choice(c) = &mut self.row {
            c.notes.clear();
            if !matches!(c.line, WriteLine::Refused(_)) {
                (c.line, c.retry) = (WriteLine::None, None);
            }
        }
        self
    }

    /// What a change that was not confirmed says here, where "Still …" would claim more than is known.
    pub fn not_confirmed_says(&mut self, text: impl Into<String>) -> &mut Self {
        let line = match &mut self.row {
            Row::Choice(c) => &mut c.line,
            Row::Switch(s) => &mut s.line,
            Row::Slider(s) => &mut s.line,
            Row::Value(_) | Row::ModeStrip(_) | Row::Reason(_) => return self,
        };
        if let WriteLine::NotConfirmed { text: said } = line {
            *said = text.into();
        }
        self
    }

    /// The control cannot be used now, for this reason (`None`: it can). It stays drawn, off,
    /// with the reason under its title, as a [`sentence`].
    pub fn locked(&mut self, reason: Option<impl Into<String>>) -> &mut Self {
        if let Some(reason) = reason {
            self.switch_off();
            let reason: String = reason.into();
            let reason = sentence(&reason);
            match &mut self.row {
                Row::ModeStrip(m) => m.notes.push(reason),
                Row::Choice(_)
                | Row::Switch(_)
                | Row::Slider(_)
                | Row::Value(_)
                | Row::Reason(_) => {
                    self.sub(reason);
                }
            }
        }
        self
    }

    /// The setting is never changed on this model or link, for this reason (`None`: it is). The
    /// row shows its value and the reason, as a [`sentence`], and no control.
    pub fn read_only(&mut self, reason: Option<impl Into<String>>) -> &mut Self {
        if let Some(reason) = reason {
            self.show_value_only();
            let reason: String = reason.into();
            self.sub(sentence(&reason));
        }
        self
    }

    fn show_value_only(&mut self) {
        match &self.row {
            Row::Value(_) | Row::Reason(_) => {}
            Row::ModeStrip(_) | Row::Choice(_) | Row::Switch(_) | Row::Slider(_) => {
                self.row = Row::Value(Value {
                    title: self.title.clone(),
                    sub: None,
                    value: self.words.clone(),
                });
            }
        }
    }

    fn switch_off(&mut self) {
        match &mut self.row {
            Row::ModeStrip(m) => {
                m.block.retry_enabled = false;
                m.retry = None;
                for b in &mut m.block.buttons {
                    b.enabled = false;
                }
            }
            Row::Choice(c) => (c.enabled, c.retry) = (false, None),
            Row::Switch(s) => (s.enabled, s.retry) = (false, None),
            Row::Slider(s) => (s.enabled, s.retry) = (false, None),
            Row::Value(_) | Row::Reason(_) => {}
        }
    }

    /// Says when this one value is from, on a page whose other values are current.
    fn date(&mut self, from: &str) {
        let text = format!("Value from {from}");
        match &mut self.row {
            // The strip's status line dates it.
            Row::ModeStrip(_) | Row::Reason(_) => {}
            Row::Choice(c) => c.notes.push(text),
            Row::Switch(s) => s.notes.push(text),
            Row::Slider(s) => s.notes.push(text),
            Row::Value(v) => {
                v.sub = Some(match v.sub.take() {
                    Some(sub) => format!("{sub} {text}"),
                    None => text,
                });
            }
        }
    }

    fn is(&self, fact: impl Fn(&Facts) -> bool) -> bool {
        self.facts.as_ref().is_some_and(fact)
    }
}

/// What a write of a row is doing: the line, and what "Try again" sends.
struct Line {
    line: WriteLine,
    retry: Option<Setting>,
}

struct GroupDraft {
    title: String,
    rows: Vec<Draft>,
    note: Option<String>,
}

/// Builds a [`Page`]. See the module docs for an example.
pub struct Kit<'a> {
    s: &'a DeviceSnapshot,
    writes: &'a Writes,
    now: &'a Now,
    name: String,
    groups: Vec<GroupDraft>,
    footnote: Option<String>,
    values_only: Option<String>,
    /// The refusal was given to a row: it is said once.
    refusal_said: bool,
}

impl<'a> Kit<'a> {
    /// An empty page of `s`.
    pub fn new(s: &'a DeviceSnapshot, writes: &'a Writes, now: &'a Now) -> Self {
        Self {
            s,
            writes,
            now,
            name: display_name(s),
            groups: Vec::new(),
            footnote: None,
            values_only: None,
            refusal_said: false,
        }
    }

    /// Starts a group: the rows added next are its rows. A group without rows is not drawn.
    pub fn group(&mut self, title: impl Into<String>) {
        self.groups.push(GroupDraft {
            title: title.into(),
            rows: Vec::new(),
            note: None,
        });
    }

    /// The footnote under the current group's card.
    pub fn group_note(&mut self, text: impl Into<String>) {
        if let Some(group) = self.groups.last_mut() {
            group.note = Some(text.into());
        }
    }

    /// The page's footnote while its values are current, in place of [`CONFIRMED_NOTE`]. Headphones are named as such.
    pub fn footnote(&mut self, text: impl Into<String>) {
        self.footnote = Some(worded(self.s, &text.into()));
    }

    /// Nothing can be changed on this model: every row shows its value, and `reason` is the
    /// footnote.
    pub fn values_only(&mut self, reason: impl Into<String>) {
        let reason: String = reason.into();
        self.values_only = Some(sentence(&reason));
    }

    /// A strip of 2 to 5 modes. `title` names it where it has no value to select. A mode the
    /// segments do not have selects none and is said in words.
    pub fn modes<T: Clone + PartialEq>(
        &mut self,
        title: &str,
        reading: impl Into<Field<T>>,
        segments: &[Segment<T>],
        words: impl Fn(&T) -> String,
        to: impl Fn(T) -> Setting,
    ) -> &mut Draft {
        let field = reading.into();
        let targets: Vec<Setting> = segments.iter().map(|g| to(g.value.clone())).collect();
        let (shown, asked) = (field.shown(), asked(&field));
        let row = if shown.is_none() && field.raw().is_none() {
            self.dash(title, &field)
        } else {
            let enabled = can_write(self.s, &field.reading);
            let buttons = segments
                .iter()
                .map(|g| {
                    let (mode, face) = g.face.drawn();
                    let on = shown == Some(&g.value);
                    ModeButton {
                        mode,
                        label: g.label,
                        short: g.short,
                        face,
                        on,
                        pending: asked == Some(&g.value) && !on,
                        enabled,
                    }
                })
                .collect();
            let known = shown.is_some_and(|v| segments.iter().any(|g| g.value == *v));
            let line = self.write_line(&field, &targets, enabled, &to, Some(&words), &words);
            let status = match line.line {
                WriteLine::Waiting(text) => ModeStatus::Line {
                    text,
                    failed: false,
                },
                WriteLine::NotConfirmed { text } => ModeStatus::Line { text, failed: true },
                WriteLine::Refused(text) => ModeStatus::Refused(text),
                WriteLine::NotOffered(text) => ModeStatus::Note(text),
                WriteLine::None => self.mode_status(title, &field, known, &words),
            };
            Row::ModeStrip(ModeStrip {
                block: ModeBlock {
                    buttons,
                    status,
                    retry_enabled: enabled,
                    ambient: None,
                },
                notes: Vec::new(),
                targets,
                retry: line.retry,
            })
        };
        let said = shown.map(&words);
        self.push(
            title,
            row,
            said,
            Skeleton::Strip(segments.len()),
            Some(&field),
        )
    }

    /// A title with its options as chips; they wrap, so any number and length fits. A value that
    /// is none of the options selects none and is said in words under them.
    pub fn choice<T: Clone + PartialEq, L: AsRef<str>>(
        &mut self,
        title: &str,
        reading: impl Into<Field<T>>,
        options: &[(L, T)],
        words: impl Fn(&T) -> String,
        to: impl Fn(T) -> Setting,
    ) -> &mut Draft {
        let field = reading.into();
        let (shown, asked) = (field.shown(), asked(&field));
        let row = if shown.is_none() && field.raw().is_none() {
            self.dash(title, &field)
        } else {
            let enabled = can_write(self.s, &field.reading);
            let targets: Vec<Setting> = options.iter().map(|(_, v)| to(v.clone())).collect();
            let known = shown.is_some_and(|v| options.iter().any(|(_, o)| o == v));
            let line = self.write_line(&field, &targets, enabled, &to, None, &words);
            let opts = options
                .iter()
                .zip(targets)
                .map(|((label, value), target)| {
                    let on = shown == Some(value);
                    Opt {
                        label: label.as_ref().to_owned(),
                        on,
                        pending: asked == Some(value) && !on,
                        target,
                    }
                })
                .collect();
            Row::Choice(Choice {
                title: title.to_owned(),
                sub: None,
                options: opts,
                enabled,
                notes: if known {
                    Vec::new()
                } else {
                    vec![none_selected(title, &field, &words)]
                },
                line: line.line,
                retry: line.retry,
            })
        };
        let said = shown.map(&words);
        let skeleton = Skeleton::Row(title.to_owned(), VALUE_SKELETON);
        self.push(title, row, said, skeleton, Some(&field))
    }

    /// A switch.
    pub fn switch(
        &mut self,
        title: &str,
        reading: impl Into<Field<bool>>,
        to: impl Fn(bool) -> Setting,
    ) -> &mut Draft {
        let field = reading.into();
        let row = match field.shown().copied() {
            None => self.dash(title, &field),
            Some(on) => {
                let enabled = can_write(self.s, &field.reading);
                let targets = [to(false), to(true)];
                let line = self.write_line(&field, &targets, enabled, &to, None, &|v| {
                    if *v { "on" } else { "off" }.to_owned()
                });
                Row::Switch(Switch {
                    title: title.to_owned(),
                    sub: None,
                    on,
                    pending: asked(&field).is_some(),
                    enabled,
                    notes: Vec::new(),
                    target: to(!on),
                    line: line.line,
                    retry: line.retry,
                })
            }
        };
        let said = field.shown().map(|on| on_off(*on));
        let skeleton = Skeleton::Row(title.to_owned(), SWITCH_SKELETON);
        self.push(title, row, said, skeleton, Some(&field))
    }

    /// A slider over whole numbers. `words` name a value: "+2", "45%", "Level 3". A value outside
    /// the range, or a range of more than 128 steps, is shown as a value without a slider.
    pub fn slider<T: Copy + Into<i32> + PartialEq>(
        &mut self,
        title: &str,
        reading: impl Into<Field<T>>,
        range: Range,
        words: impl Fn(&i32) -> String,
        to: impl Fn(i32) -> Setting,
    ) -> &mut Draft {
        let field: Field<i32> = reading.into().map(Into::into);
        let stops = stops(range);
        let row = match field.shown().copied() {
            None => self.dash(title, &field),
            Some(value) if stops.len() > MAX_STEPS || !(range.min..=range.max).contains(&value) => {
                Row::Value(Value {
                    title: title.to_owned(),
                    sub: None,
                    value: Some(words(&value)),
                })
            }
            Some(value) => {
                let enabled = can_write(self.s, &field.reading);
                let targets: Vec<Setting> = stops.into_iter().map(&to).collect();
                let line = self.write_line(&field, &targets, enabled, &to, Some(&words), &words);
                Row::Slider(Slider {
                    title: title.to_owned(),
                    sub: None,
                    value,
                    words: words(&value),
                    range,
                    enabled,
                    notes: Vec::new(),
                    targets,
                    line: slider_words(line.line, &self.name, &words(&value)),
                    retry: line.retry,
                })
            }
        };
        let said = field.shown().map(&words);
        let skeleton = Skeleton::Row(title.to_owned(), VALUE_SKELETON);
        self.push(title, row, said, skeleton, Some(&field))
    }

    /// A reading that is only shown: a `&Reading<WriteState<T>>`, or [`Field::reported`].
    pub fn value<T: Clone>(
        &mut self,
        title: &str,
        reading: impl Into<Field<T>>,
        words: impl Fn(&T) -> String,
    ) -> &mut Draft {
        let field = reading.into();
        let said = field
            .shown()
            .map(words)
            .or_else(|| field.raw().map(unrecognised));
        let row = match &said {
            None => self.dash(title, &field),
            Some(value) => Row::Value(Value {
                title: title.to_owned(),
                sub: None,
                value: Some(value.clone()),
            }),
        };
        let skeleton = Skeleton::Row(title.to_owned(), VALUE_SKELETON);
        self.push(title, row, said, skeleton, Some(&field))
    }

    /// A row whose text does not come from a reading; `value: None` draws a dash.
    pub fn fixed(&mut self, title: &str, value: Option<String>) -> &mut Draft {
        let row = Row::Value(Value {
            title: title.to_owned(),
            sub: None,
            value: value.clone(),
        });
        let skeleton = Skeleton::Row(title.to_owned(), VALUE_SKELETON);
        self.push::<bool>(title, row, value, skeleton, None)
    }

    /// A line of text in the card, as a [`sentence`].
    pub fn reason(&mut self, text: impl Into<String>) {
        let text: String = text.into();
        let draft = Draft {
            row: Row::Reason(sentence(&text)),
            title: String::new(),
            words: None,
            skeleton: None,
            facts: None,
        };
        self.rows().push(draft);
    }

    /// The page, with its state settled over all the rows.
    pub fn finish(mut self) -> Page {
        self.groups.retain(|g| !g.rows.is_empty());
        if self.any(|f| f.in_flight) {
            return self.loading();
        }
        let up = link_is_connected(self.s);
        let has_facts = self.any(|_| true);
        if has_facts && !self.any(|f| f.has_value || f.unreadable) {
            return self.nothing_read(up);
        }
        let lock = !up || self.writes.pending(self.s.id) || self.any(|f| f.waits);
        let old: Option<Timestamp> = self
            .drafts()
            .filter_map(|d| d.facts.as_ref()?.old)
            .min_by_key(|t| t.as_millis());
        let all_old = !self.any(|f| f.has_value && f.old.is_none());
        let (values_only, now) = (self.values_only.take(), self.now);
        // Nothing can be changed on a page of values only, and not while the link is down.
        let not_tried = (up && values_only.is_none())
            .then(|| self.s.settings_not_tried())
            .flatten();
        for draft in self.groups.iter_mut().flat_map(|g| &mut g.rows) {
            if lock {
                draft.switch_off();
            }
            if values_only.is_some() {
                draft.show_value_only();
            }
            if !all_old && let Some(from) = draft.facts.as_ref().and_then(|f| f.old) {
                draft.date(&day_time(from, now));
            }
        }
        let plain = values_only.unwrap_or_else(|| match (up, old) {
            (false, _) => OFF_NOTE.to_owned(),
            (true, Some(_)) => worded(self.s, EARLIER_NOTE),
            (true, None) => self.footnote.take().unwrap_or_else(|| confirmed(self.s)),
        });
        let footnote = match old.filter(|_| all_old) {
            Some(from) => format!("Values from {}. {plain}", day_time(from, now)),
            None => plain,
        };
        let footnote = match not_tried {
            Some(more) => format!("{footnote} {more}"),
            None => footnote,
        };
        Page::Groups {
            groups: self
                .groups
                .into_iter()
                .map(|g| Group {
                    title: g.title,
                    rows: g.rows.into_iter().map(|d| d.row).collect(),
                    note: g.note,
                })
                .collect(),
            footnote: Some(footnote),
        }
    }

    fn loading(self) -> Page {
        Page::Loading {
            groups: self
                .groups
                .into_iter()
                .map(|g| {
                    let rows: Vec<Skeleton> =
                        g.rows.into_iter().filter_map(|d| d.skeleton).collect();
                    (g.title, rows)
                })
                .filter(|(_, rows)| !rows.is_empty())
                .collect(),
            note: worded(self.s, READING_NOTE),
        }
    }

    /// No row has a value: one group whose rows say why, as the OPPO page.
    fn nothing_read(self, up: bool) -> Page {
        let rows = self
            .groups
            .into_iter()
            .flat_map(|g| g.rows)
            .map(|d| d.row)
            .collect();
        Page::Groups {
            groups: vec![Group {
                title: SETTINGS_GROUP.to_owned(),
                rows,
                note: None,
            }],
            footnote: self
                .values_only
                .or_else(|| (!up).then(|| OFF_NOTE.to_owned())),
        }
    }

    fn drafts(&self) -> impl Iterator<Item = &Draft> {
        self.groups.iter().flat_map(|g| &g.rows)
    }

    fn any(&self, fact: impl Fn(&Facts) -> bool) -> bool {
        self.drafts().any(|d| d.is(&fact))
    }

    fn dash<T>(&self, title: &str, field: &Field<T>) -> Row {
        Row::Value(Value {
            title: title.to_owned(),
            sub: Some(field.no_value(self.s)),
            value: None,
        })
    }

    /// The rows of the current group; a page that starts without one has "Settings".
    fn rows(&mut self) -> &mut Vec<Draft> {
        if self.groups.is_empty() {
            self.group(SETTINGS_GROUP);
        }
        let last = self.groups.len().saturating_sub(1);
        #[expect(
            clippy::indexing_slicing,
            reason = "the list was just made non-empty, and `last` is its last index"
        )]
        &mut self.groups[last].rows
    }

    fn push<T>(
        &mut self,
        title: &str,
        row: Row,
        words: Option<String>,
        skeleton: Skeleton,
        field: Option<&Field<T>>,
    ) -> &mut Draft {
        let up = link_is_connected(self.s);
        let facts = field.map(|f| Facts {
            in_flight: reading_in_flight(self.s, &f.reading, self.now),
            has_value: f.shown().is_some(),
            unreadable: f.raw().is_some(),
            waits: f.waits,
            old: f.dated().filter(|_| !up || is_stale(&f.reading)),
        });
        let rows = self.rows();
        let at = rows.len();
        rows.push(Draft {
            row,
            title: title.to_owned(),
            words: words.or_else(|| field?.raw().map(unrecognised)),
            skeleton: Some(skeleton),
            facts,
        });
        #[expect(clippy::indexing_slicing, reason = "the row was just pushed at `at`")]
        &mut rows[at]
    }

    /// The strip's line when no write speaks: the mode, or why none is selected.
    fn mode_status<T>(
        &self,
        title: &str,
        field: &Field<T>,
        known: bool,
        words: &impl Fn(&T) -> String,
    ) -> ModeStatus {
        let (Some(shown), true) = (field.shown(), known) else {
            return ModeStatus::Note(none_selected(title, field, words));
        };
        if let Reading::Value { freshness, .. } = &field.reading {
            if !link_is_connected(self.s) {
                return earlier_status(self.s, freshness, self.now);
            }
            if let Freshness::Stale { since } = freshness {
                return ModeStatus::Note(format!("Mode from {}", day_time(*since, self.now)));
            }
        }
        ModeStatus::Line {
            text: format!("{} \u{b7} confirmed by the device", words(shown)),
            failed: false,
        }
    }

    /// The line about a write of this row. `named` names the value asked for (the strip and the
    /// slider do); without it the line says "the change". A refusal is this row's when the
    /// setting refused is one of its `targets`.
    fn write_line<T: Clone>(
        &mut self,
        field: &Field<T>,
        targets: &[Setting],
        enabled: bool,
        to: &impl Fn(T) -> Setting,
        named: Option<&dyn Fn(&T) -> String>,
        words: &dyn Fn(&T) -> String,
    ) -> Line {
        let name = &self.name;
        let none = Line {
            line: WriteLine::None,
            retry: None,
        };
        // A new request drops the refusal of the one before (`Writes::request`), so a refusal that is
        // there is newer than any change the reading tells of.
        if let Some((setting, error)) = self.writes.refusal_of(self.s.id)
            && !self.refusal_said
            && targets.contains(setting)
        {
            self.refusal_said = true;
            return Line {
                line: WriteLine::Refused(sentence(&error.to_string())),
                retry: None,
            };
        }
        let Reading::Value { value, .. } = &field.reading else {
            return none;
        };
        match value {
            WriteState::Pending { requested, .. } => Line {
                line: WriteLine::Waiting(match named {
                    Some(named) => {
                        format!("Waiting for {name} to confirm {}\u{2026}", named(requested))
                    }
                    None => format!("Waiting for {name} to confirm\u{2026}"),
                }),
                retry: None,
            },
            WriteState::NotConfirmed {
                requested,
                last_confirmed,
            } => Line {
                line: WriteLine::NotConfirmed {
                    text: match named {
                        Some(named) => format!(
                            "{name} did not confirm {}. Still on {}.",
                            named(requested),
                            named(last_confirmed)
                        ),
                        None => format!(
                            "{name} did not confirm the change. Still {}.",
                            words(last_confirmed)
                        ),
                    },
                },
                retry: enabled.then(|| to(requested.clone())),
            },
            WriteState::Confirmed(_) => none,
        }
    }
}

/// The value a pending write asks for.
fn asked<T>(field: &Field<T>) -> Option<&T> {
    match field.reading.value()? {
        WriteState::Pending { requested, .. } => Some(requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    }
}

fn is_stale<T>(reading: &Reading<T>) -> bool {
    match reading {
        Reading::Value { freshness, .. } => match freshness {
            Freshness::Stale { .. } => true,
            Freshness::Live { .. } | Freshness::Snapshot { .. } => false,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => false,
    }
}

/// "Noise control: unrecognised value (0x02). No option is selected."
fn none_selected<T>(title: &str, field: &Field<T>, words: &impl Fn(&T) -> String) -> String {
    let value = field
        .shown()
        .map(words)
        .or_else(|| field.raw().map(unrecognised))
        .unwrap_or_default();
    format!("{title}: {value}. No option is selected.")
}

/// The slider's approved "not confirmed" line says "the change", as a choice's does, though its
/// waiting line names the value.
fn slider_words(line: WriteLine, name: &str, still: &str) -> WriteLine {
    match line {
        WriteLine::NotConfirmed { .. } => WriteLine::NotConfirmed {
            text: format!("{name} did not confirm the change. Still {still}."),
        },
        WriteLine::None
        | WriteLine::Waiting(_)
        | WriteLine::Refused(_)
        | WriteLine::NotOffered(_) => line,
    }
}

/// Every value a slider can stop at, at most one more than [`MAX_STEPS`].
fn stops(range: Range) -> Vec<i32> {
    let step = usize::try_from(range.step.max(1)).unwrap_or(1);
    (range.min..=range.max)
        .step_by(step)
        .take(MAX_STEPS.saturating_add(1))
        .collect()
}

/// The approved lines say "the earbuds"; headphones are named as such.
fn worded(s: &DeviceSnapshot, text: &str) -> String {
    if s.class == Some(DeviceClass::Headphones) {
        text.replace("the earbuds", "the headphones")
    } else {
        text.to_owned()
    }
}

fn confirmed(s: &DeviceSnapshot) -> String {
    if s.class == Some(DeviceClass::Headphones) {
        CONFIRMED_NOTE_HEADPHONES.to_owned()
    } else {
        CONFIRMED_NOTE.to_owned()
    }
}
