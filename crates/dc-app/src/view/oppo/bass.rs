//! The bass rows of an OPPO-family page: one level (`opBass`) or three, one for the low, middle and high tones each
//! (design/mock/index.html `opTones`; approved 2026-12-29 by the coordinator, under the owner's delegation). The earbuds keep
//! the bass together with the equalizer in use, so it moves only while a ready-made preset is in use, and between the lowest
//! and highest step the earbuds themselves report.

use dc_api::Setting;
use dc_api::oppo::{
    BASS_NO_RANGE, Bass, Feature, OppoReadings, OppoSetting, Tone, bass_locked, changes_bass,
    may_change,
};
use dc_core::{Reading, WriteState};

use super::{Control, Ctx, Fact, WriteLine, can_write, no_value_line, refused_write, sentence};

/// The bass level row.
pub const BASS_ROW: &str = "Bass level";
/// The row over the three levels.
pub(super) const TONES_ROW: &str = "Dynamic bass levels";
/// The line under [`TONES_ROW`] while the levels can be changed.
pub(super) const TONES_FOLLOW_EQ: &str = "Changing the EQ preset sets these three, too.";

/// One bass level and its slider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BassRow {
    /// The row's title: [`BASS_ROW`], or the tones the level is for.
    pub title: &'static str,
    /// The tones the level is for, on a model with three.
    pub tone: Option<Tone>,
    /// The lowest and highest level the earbuds report.
    pub range: (i8, i8),
    /// What the earbuds confirmed.
    pub level: i8,
    /// A change waits for the earbuds.
    pub pending: bool,
    /// Whether the slider can be moved: a ready-made preset is in use, dynamic bass is confirmed on and nothing waits.
    pub enabled: bool,
    /// Why it cannot be moved. On a model with three levels the row over them says it.
    pub note: Option<String>,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<Setting>,
}

impl BassRow {
    /// The write a slider let go at `level` makes. `None` while it cannot be used, or at the
    /// level the earbuds confirmed.
    pub fn write(&self, level: i8) -> Option<Setting> {
        (self.enabled && !self.pending && level != self.level).then(|| setting(self.tone, level))
    }
}

const fn setting(tone: Option<Tone>, level: i8) -> Setting {
    Setting::Oppo(match tone {
        Some(tone) => OppoSetting::BassTone(tone, level),
        None => OppoSetting::BassLevel(level),
    })
}

/// A bass level's words: "+2", "0", "-3".
pub fn bass_words(level: i8) -> String {
    if level > 0 {
        format!("+{level}")
    } else {
        level.to_string()
    }
}

/// The row of one of the three levels.
pub(super) const fn tone_title(tone: Tone) -> &'static str {
    match tone {
        Tone::Low => "Low tones",
        Tone::Middle => "Middle tones",
        Tone::High => "High tones",
    }
}

/// The title of the bass on the model of `form`: its row, or the row over its three levels.
pub(super) const fn title(form: Bass) -> &'static str {
    match form {
        Bass::Level => BASS_ROW,
        Bass::Tones => TONES_ROW,
    }
}

/// The rows of the bass where they stand in "Sound": one level right after the equalizer, three after the switches.
pub(super) fn placed<R>(form: Option<Bass>, rows: impl FnOnce(Bass) -> Vec<R>) -> (Vec<R>, Vec<R>) {
    match form {
        Some(Bass::Level) => (rows(Bass::Level), Vec::new()),
        Some(Bass::Tones) => (Vec::new(), rows(Bass::Tones)),
        None => (Vec::new(), Vec::new()),
    }
}

/// The reading of the bass in the form the model has it.
pub(super) fn fact(o: &OppoReadings, form: Bass) -> &dyn Fact {
    match form {
        Bass::Level => &o.bass_level,
        Bass::Tones => &o.bass_tones,
    }
}

/// Whether dc-api reads the bass at all.
pub(super) fn is_read(o: &OppoReadings, form: Bass) -> bool {
    match form {
        Bass::Level => !matches!(o.bass_level, Reading::Unsupported { .. }),
        Bass::Tones => !matches!(o.bass_tones, Reading::Unsupported { .. }),
    }
}

/// Each level the earbuds reported, with the reading it is part of: one, or three in the order of the tones.
fn levels(o: &OppoReadings, form: Bass) -> Vec<(Option<Tone>, Reading<WriteState<i8>>)> {
    match form {
        Bass::Level => vec![(None, o.bass_level.clone())],
        Bass::Tones => Tone::ALL
            .into_iter()
            .map(|tone| (Some(tone), of_tone(&o.bass_tones, tone)))
            .collect(),
    }
}

/// The level of `tone`. A change of another tone is nothing this one waits for.
fn of_tone(r: &Reading<WriteState<dc_api::oppo::Tones>>, tone: Tone) -> Reading<WriteState<i8>> {
    let (value, freshness) = match r {
        Reading::Value { value, freshness } => (value, *freshness),
        Reading::Unsupported { reason } => {
            return Reading::Unsupported {
                reason: reason.clone(),
            };
        }
        Reading::Error(error) => return Reading::Error(error.clone()),
    };
    let last = value.shown().of(tone);
    let value = match value {
        WriteState::Pending {
            requested, since, ..
        } if requested.of(tone) != last => WriteState::Pending {
            requested: requested.of(tone),
            last_confirmed: last,
            since: *since,
        },
        WriteState::NotConfirmed { requested, .. } if requested.of(tone) != last => {
            WriteState::NotConfirmed {
                requested: requested.of(tone),
                last_confirmed: last,
            }
        }
        WriteState::Pending { .. } | WriteState::NotConfirmed { .. } | WriteState::Confirmed(_) => {
            WriteState::Confirmed(last)
        }
    };
    Reading::Value { value, freshness }
}

/// Why the bass is only shown: another equalizer than a ready-made preset is in use, or dynamic bass is not on.
fn why_not(ctx: &Ctx<'_>, o: &OppoReadings, form: Bass) -> Option<String> {
    if let Some(reason) = bass_locked(o) {
        return Some(sentence(reason));
    }
    let on = matches!(
        o.dynamic_bass,
        Reading::Value {
            value: WriteState::Confirmed(true)
                | WriteState::NotConfirmed {
                    last_confirmed: true,
                    ..
                },
            ..
        }
    );
    // dc-api asks for the switch only where the model has one.
    if on || !ctx.model.has(Feature::DynamicBass) {
        return None;
    }
    let what = match form {
        Bass::Level => "the level",
        Bass::Tones => "the levels",
    };
    // Where this app only shows the switch, its row says so; the maker's app turns it on.
    let switch = OppoSetting::Switch(Feature::DynamicBass, true);
    let place = if may_change(ctx.model, switch) {
        String::new()
    } else {
        format!(" in the {} app", ctx.brand)
    };
    Some(format!("Turn on Dynamic bass{place} to change {what}."))
}

/// The bass of a model this app changes it on, as rows.
pub(super) fn controls(ctx: &Ctx<'_>, o: &OppoReadings, form: Bass) -> Vec<Control> {
    if !fact(o, form).has_value() {
        return shown(ctx, o, form);
    }
    let Some(range) = o.bass_range.filter(|_| changes_bass(ctx.model)) else {
        return only_shown(ctx, o, form);
    };
    let why = why_not(ctx, o, form);
    let free = ctx.free && why.is_none();
    let head = (form == Bass::Tones).then(|| Control::Heading {
        title: TONES_ROW,
        line: Some(why.clone().unwrap_or_else(|| TONES_FOLLOW_EQ.to_owned())),
    });
    let rows = levels(o, form).into_iter().map(|(tone, r)| {
        let note = why.clone().filter(|_| tone.is_none());
        row(ctx, (range.min(), range.max()), tone, &r, free, note)
    });
    head.into_iter().chain(rows).collect()
}

fn row(
    ctx: &Ctx<'_>,
    range: (i8, i8),
    tone: Option<Tone>,
    r: &Reading<WriteState<i8>>,
    free: bool,
    note: Option<String>,
) -> Control {
    let (s, name) = (ctx.s, &ctx.name);
    let title = tone.map_or(BASS_ROW, tone_title);
    let Reading::Value { value, .. } = r else {
        return Control::Dash {
            title,
            line: no_value_line(s, r),
        };
    };
    let enabled = free && can_write(s, r);
    let level = *value.shown();
    let refused = refused_write(s, ctx.writes, |o| match tone {
        Some(tone) => matches!(o, OppoSetting::BassTone(asked, _) if *asked == tone),
        None => matches!(o, OppoSetting::BassLevel(_)),
    });
    let (line, retry) = refused.unwrap_or_else(|| match value {
        WriteState::Pending { requested, .. } => (
            WriteLine::Waiting(format!(
                "Waiting for {name} to confirm {}\u{2026}",
                bass_words(*requested)
            )),
            None,
        ),
        WriteState::NotConfirmed { requested, .. } => (
            WriteLine::NotConfirmed {
                text: format!(
                    "{name} did not confirm the change. Still {}.",
                    bass_words(level)
                ),
            },
            enabled.then(|| setting(tone, *requested)),
        ),
        WriteState::Confirmed(_) => (WriteLine::None, None),
    });
    Control::Bass(BassRow {
        title,
        tone,
        range,
        level,
        pending: matches!(value, WriteState::Pending { .. }),
        enabled,
        note,
        line,
        retry,
    })
}

/// The bass as values, with why on a link whose earbuds named no range that makes sense.
fn only_shown(ctx: &Ctx<'_>, o: &OppoReadings, form: Bass) -> Vec<Control> {
    let current = !fact(o, form).stale() && changes_bass(ctx.model);
    let mut rows = shown(ctx, o, form);
    if let (true, Some(Control::ReadOnly { line, .. } | Control::Heading { line, .. })) =
        (current, rows.first_mut())
    {
        *line = Some(sentence(BASS_NO_RANGE));
    }
    rows
}

/// The bass as values without a control: its level, or the three under their row. One dash where there is none.
pub(super) fn shown(ctx: &Ctx<'_>, o: &OppoReadings, form: Bass) -> Vec<Control> {
    let dash = |line| {
        vec![Control::Dash {
            title: title(form),
            line,
        }]
    };
    match form {
        Bass::Level if o.bass_level.value().is_none() => {
            return dash(no_value_line(ctx.s, &o.bass_level));
        }
        Bass::Tones if o.bass_tones.value().is_none() => {
            return dash(no_value_line(ctx.s, &o.bass_tones));
        }
        Bass::Level | Bass::Tones => {}
    }
    let head = (form == Bass::Tones).then_some(Control::Heading {
        title: TONES_ROW,
        line: None,
    });
    let rows = levels(o, form).into_iter().filter_map(|(tone, r)| {
        Some(Control::ReadOnly {
            title: tone.map_or(BASS_ROW, tone_title),
            line: None,
            value: bass_words(*r.value()?.shown()),
        })
    });
    head.into_iter().chain(rows).collect()
}
