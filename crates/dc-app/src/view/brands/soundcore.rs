//! The settings of Soundcore devices on their device page (design/mock/brands/soundcore.js, G131).
//!
//! What a model takes, and why not, is [`SoundcoreOffer`]'s: the session's own answer. Nothing here
//! names a model. A setting that is not changed is its value and the reason; a reason that several
//! rows share is said once, under their group, or under the page when it is about the model.

mod words;

#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod tests;

use dc_api::soundcore::{
    AmbientMode, CycleSet, EQ_BAND_HZ, EQ_RANGE_DB, EqPreset, EqState, Flag, GestureAction,
    Immersive, NcMode, SoundcoreAutoPowerOff, SoundcoreOffer, SoundcoreReadings, SoundcoreSetting,
    TransparencyMode, TransportMode, preset_curve, whole_db,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{DeviceClass, Reading, WriteState};

use crate::view::kit::{
    CONFIRMED_NOTE, CONFIRMED_NOTE_HEADPHONES, Face, Field, Group, Kit, Page, Range, Row, Segment,
    has, on_off, sentence,
};
use crate::view::time::Now;
use crate::writes::Writes;

/// The settings of `s`, or `None` for a device this module does not draw: another brand's, or a
/// Soundcore model that is sent nothing, whose page keeps its notice.
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let r = s.soundcore.as_ref()?;
    let offer = SoundcoreOffer::of(s).filter(|o| o.not_read().is_none())?;
    // Which rows share a reason is known only once every row is: the first pass finds out.
    let first = Rows::new(Kit::new(s, writes, now), &offer, Found::default()).all(r);
    if let (0, Some(gap)) = (first.found.readable, first.found.gaps.first()) {
        return Some(Page::Notice(sentence(&gap.reason)));
    }
    let mut rows = Rows::new(Kit::new(s, writes, now), &offer, first.found).all(r);
    if let Some(reason) = offer.read_only() {
        rows.kit.values_only(format!(
            "{} Change them in the Soundcore app.",
            sentence(reason)
        ));
    } else if let Some(reason) = offer.only_the_mode() {
        let confirmed = if s.class == Some(DeviceClass::Headphones) {
            CONFIRMED_NOTE_HEADPHONES
        } else {
            CONFIRMED_NOTE
        };
        let note = format!("{confirmed} {}", sentence(reason));
        rows.kit.footnote(note);
    } else if let Some(untried) = offer.not_tried() {
        rows.kit.footnote(format!("{CONFIRMED_NOTE} {untried}"));
    }
    let mut page = rows.kit.finish();
    if let Page::Groups { groups, .. } = &mut page {
        groups.iter_mut().for_each(name_what_changes);
    }
    Some(page)
}

/// Said of rows that are only shown, where no row of their group is changed.
const ONLY_SHOWN: &str = "Not confirmed on this model yet, so Device Center only shows it.";

/// Under a group that also has rows that are changed, names those: `ONLY_SHOWN` alone would be untrue of them.
fn name_what_changes(group: &mut Group) {
    let Some(note) = group.note.as_mut().filter(|n| n.contains(ONLY_SHOWN)) else {
        return;
    };
    let changed: Vec<String> = group
        .rows
        .iter()
        .filter_map(|row| match row {
            Row::ModeStrip(_) => Some("noise control mode"),
            Row::Choice(c) => Some(c.title.as_str()),
            Row::Switch(s) => Some(s.title.as_str()),
            Row::Slider(s) => Some(s.title.as_str()),
            Row::Value(_) | Row::Reason(_) => None,
        })
        .map(|title| format!("the {}", lower_first(title)))
        .collect();
    let named = match changed.split_last() {
        None => return,
        Some((last, [])) => last.clone(),
        Some((last, others)) => format!("{} and {last}", others.join(", ")),
    };
    let said = format!(
        "Only {named} can be changed here. The rest is not confirmed on this model yet, so Device Center only \
         shows it."
    );
    *note = note.replace(ONLY_SHOWN, &said);
}

/// A row's title inside a sentence: an initialism keeps its capitals.
fn lower_first(title: &str) -> String {
    let mut letters = title.chars();
    match (letters.next(), letters.clone().next()) {
        (Some(first), Some(second)) if !second.is_uppercase() => {
            first.to_lowercase().chain(letters).collect()
        }
        _ => title.to_owned(),
    }
}

/// The mode and its strength are one scale on this model, and this app sets the ends of it.
const MODE_MOVES_STRENGTH: &str = "Changing the mode also changes how strong it is: noise cancelling and transparency go to their end of the \
     scale. Set another strength in the Soundcore app.";

/// Something a row could not offer, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Because {
    group: usize,
    reason: String,
}

/// What one pass over the rows found.
#[derive(Debug, Clone, Default)]
struct Found {
    /// Rows whose setting is not changed.
    refused: Vec<Because>,
    /// Readings this app cannot read on the model or its firmware.
    gaps: Vec<Because>,
    /// Rows with a reading that can have a value.
    readable: usize,
}

fn in_group(list: &[Because], group: usize, reason: &str) -> usize {
    list.iter()
        .filter(|b| b.group == group && b.reason == reason)
        .count()
}

/// The rows of the page, group by group.
struct Rows<'a, 'b> {
    kit: Kit<'a>,
    offer: &'b SoundcoreOffer,
    /// What the pass before found.
    plan: Found,
    /// What this pass finds.
    found: Found,
    group: usize,
    /// The current group has a row.
    drawn: bool,
    /// The lines under the current group.
    notes: Vec<String>,
    /// Values the model has that this app does not set, in the current group: name and reason.
    left_out: Vec<(String, String)>,
}

fn setting(s: SoundcoreSetting) -> Setting {
    Setting::Soundcore(s)
}

impl<'a, 'b> Rows<'a, 'b> {
    fn new(kit: Kit<'a>, offer: &'b SoundcoreOffer, plan: Found) -> Self {
        Self {
            kit,
            offer,
            plan,
            found: Found::default(),
            group: 0,
            drawn: false,
            notes: Vec::new(),
            left_out: Vec::new(),
        }
    }

    fn all(mut self, r: &SoundcoreReadings) -> Self {
        self.noise_control(r);
        self.equalizer(r);
        self.curve(r);
        self.touch(r);
        self.settings(r);
        self.connection(r);
        self.end_group();
        self
    }

    fn start_group(&mut self, title: &str) {
        self.end_group();
        self.group = self.group.saturating_add(1);
        self.drawn = false;
        self.kit.group(title);
    }

    fn end_group(&mut self) {
        let mut reasons: Vec<String> = Vec::new();
        for (_, reason) in &self.left_out {
            if !reasons.contains(reason) {
                reasons.push(reason.clone());
            }
        }
        for reason in reasons {
            let mut names: Vec<&str> = Vec::new();
            for (name, _) in self.left_out.iter().filter(|(_, why)| *why == reason) {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
            let line = format!("Not offered: {}. {}", names.join(", "), sentence(&reason));
            self.notes.push(line);
        }
        self.left_out.clear();
        let notes = std::mem::take(&mut self.notes).join(" ");
        if notes.is_empty() {
            return;
        }
        if self.drawn {
            self.kit.group_note(notes);
        } else {
            // A group without rows is not drawn, and its reason would go with it.
            self.kit.reason(notes);
        }
    }

    /// A line under the current group, once.
    fn note(&mut self, line: String) {
        if !self.notes.contains(&line) {
            self.notes.push(line);
        }
    }

    /// Whether the reading gets a row of its own. One the model lacks has none; a reason that several
    /// readings of the group share is one line under it.
    fn has_row<T>(&mut self, reading: &Reading<T>) -> bool {
        let Reading::Unsupported { reason } = reading else {
            self.found.readable = self.found.readable.saturating_add(1);
            self.drawn = true;
            return true;
        };
        if self.offer.lacks(reading) {
            return false;
        }
        self.found.gaps.push(Because {
            group: self.group,
            reason: reason.clone(),
        });
        if in_group(&self.plan.gaps, self.group, reason) < 2 {
            self.drawn = true;
            return true;
        }
        self.note(sentence(reason));
        false
    }

    /// What a row that is not changed says under its title: its reason, unless that is said once for
    /// the group or the page.
    fn said(&mut self, reason: &str) -> Option<String> {
        self.found.refused.push(Because {
            group: self.group,
            reason: reason.to_owned(),
        });
        let whole_page = self
            .offer
            .read_only()
            .or_else(|| self.offer.only_the_mode());
        if whole_page == Some(reason) {
            return None;
        }
        if in_group(&self.plan.refused, self.group, reason) < 2 {
            return Some(sentence(reason));
        }
        self.note(sentence(reason));
        None
    }

    /// A setting as its value, with the reason it is not changed.
    fn shown_only<T: Clone>(
        &mut self,
        title: &str,
        reading: impl Into<Field<T>>,
        words: impl Fn(&T) -> String,
        reason: &str,
    ) {
        let said = self.said(reason);
        let row = self.kit.value(title, reading, words);
        if let Some(said) = said {
            row.sub(said);
        }
    }

    /// Options as chips, or the value when the device takes none of them.
    fn choice<T: Copy + PartialEq>(
        &mut self,
        title: &str,
        sub: Option<&str>,
        reading: &Reading<WriteState<T>>,
        (options, otherwise): (Vec<T>, T),
        words: impl Fn(&T) -> String,
        to: impl Fn(T) -> SoundcoreSetting,
    ) {
        if !self.has_row(reading) {
            return;
        }
        let asked = options.first().copied().unwrap_or(otherwise);
        if let Some(reason) = self.offer.refusal(to(asked)) {
            self.shown_only(title, reading, words, &reason);
            return;
        }
        let options: Vec<(String, T)> = options.iter().map(|v| (words(v), *v)).collect();
        let row = self
            .kit
            .choice(title, reading, &options, words, |v| setting(to(v)));
        if let Some(sub) = sub {
            row.sub(sub);
        }
        row.locked(self.offer.off_in_this_mode(to(asked)));
    }

    fn switch(
        &mut self,
        title: &str,
        reading: &Reading<WriteState<bool>>,
        to: impl Fn(bool) -> SoundcoreSetting,
    ) {
        if !self.has_row(reading) {
            return;
        }
        if let Some(reason) = self.offer.refusal(to(true)) {
            self.shown_only(title, reading, |on| on_off(*on), &reason);
        } else {
            self.kit
                .switch(title, reading, |on| setting(to(on)))
                .locked(self.offer.off_in_this_mode(to(true)));
        }
    }

    fn noise_control(&mut self, r: &SoundcoreReadings) {
        self.start_group("Noise control");
        self.strip(r);
        let modes = (self.offer.nc_modes(), NcMode::Manual);
        self.choice(
            "Noise cancelling type",
            None,
            &r.nc_mode,
            modes,
            words::nc_mode,
            SoundcoreSetting::NcMode,
        );
        let levels = (self.offer.manual_levels(), 1);
        self.choice(
            "Noise cancelling level",
            Some("Used by the Manual type"),
            &r.manual_level,
            levels,
            u8::to_string,
            SoundcoreSetting::ManualLevel,
        );
        if self.has_row(&r.adaptive_level) {
            self.kit
                .value("Adaptive level", &r.adaptive_level, u8::to_string)
                .sub("Set by the earbuds in the Adaptive type");
        }
        let (title, sub) = if self.offer.has_kinds_of_place() {
            ("Scene", "Used by the Multi scene type")
        } else {
            ("Transport", "Used by the Transportation type")
        };
        // Where nothing is offered, the row is asked about a value that the model's own scale has.
        let otherwise = if self.offer.has_kinds_of_place() {
            TransportMode::Transport
        } else {
            TransportMode::Plane
        };
        let transport = (self.offer.transport_modes(), otherwise);
        self.choice(
            title,
            Some(sub),
            &r.transport,
            transport,
            words::transport,
            SoundcoreSetting::Transport,
        );
        let kinds = (self.offer.transparency_modes(), TransparencyMode::Fully);
        self.choice(
            "Transparency type",
            None,
            &r.transparency,
            kinds,
            words::transparency,
            SoundcoreSetting::Transparency,
        );
        self.switch(
            "Wind noise reduction",
            &r.wind_noise,
            SoundcoreSetting::WindNoise,
        );
        if self.offer.mode_moves_strength() {
            self.note(MODE_MOVES_STRENGTH.to_owned());
        }
        self.switch(
            "Environment detection",
            &r.environment_detection,
            SoundcoreSetting::EnvironmentDetection,
        );
    }

    fn strip(&mut self, r: &SoundcoreReadings) {
        const TITLE: &str = "Noise control";
        if !self.has_row(&r.ambient) {
            return;
        }
        let modes = self.offer.ambient_modes();
        let asked = modes.first().copied().unwrap_or(AmbientMode::Normal);
        if let Some(reason) = self.offer.refusal(SoundcoreSetting::Ambient(asked)) {
            self.shown_only(TITLE, &r.ambient, words::ambient, &reason);
            return;
        }
        let mut segments = vec![
            Segment::new(Face::Off, "Normal", AmbientMode::Normal),
            Segment::new(
                Face::Transparency,
                "Transparency",
                AmbientMode::Transparency,
            ),
            Segment::new(
                Face::NoiseCancelling,
                "Noise Cancelling",
                AmbientMode::NoiseCancelling,
            ),
        ];
        segments.retain(|s| modes.contains(&s.value));
        self.kit
            .modes(TITLE, &r.ambient, &segments, words::ambient, |m| {
                setting(SoundcoreSetting::Ambient(m))
            });
    }

    fn equalizer(&mut self, r: &SoundcoreReadings) {
        const TITLE: &str = "Equalizer";
        self.start_group(TITLE);
        if !self.has_row(&r.equalizer) {
            return;
        }
        let field = Field::from(&r.equalizer).map(Pick::of);
        let presets = self.offer.eq_presets();
        let asked = presets.first().copied().unwrap_or(EqPreset::Flat);
        if let Some(reason) = self.offer.refusal(SoundcoreSetting::EqPreset(asked)) {
            self.shown_only(TITLE, field, |p| p.words(), &reason);
            return;
        }
        let every = words::PRESETS.map(SoundcoreSetting::EqPreset);
        for (left, reason) in self.offer.left_out(&every) {
            if let SoundcoreSetting::EqPreset(p) = left {
                self.left_out.push((words::preset(p).to_owned(), reason));
            }
        }
        let start = custom_start(&r.equalizer, self.offer);
        let custom = self.offer.refusal(SoundcoreSetting::EqCustom(start));
        let mut options: Vec<(String, Pick)> = presets
            .iter()
            .map(|p| (words::preset(*p).to_owned(), Pick::Preset(*p)))
            .collect();
        if custom.is_none() {
            options.push(("Custom".to_owned(), Pick::Custom));
        }
        let hearing = matches!(field.shown(), Some(Pick::Hearing));
        let row = self.kit.choice(
            TITLE,
            field,
            &options,
            |p| p.words(),
            |pick| {
                setting(match pick {
                    Pick::Preset(p) => SoundcoreSetting::EqPreset(p),
                    Pick::Custom | Pick::Hearing => SoundcoreSetting::EqCustom(start),
                })
            },
        );
        if hearing {
            row.sub("Choosing one turns HearID off");
        }
    }

    /// The eight bands, while a custom curve is set: sliders in whole dB, or values where a write could
    /// not carry the curve.
    fn curve(&mut self, r: &SoundcoreReadings) {
        self.start_group("Custom curve");
        let Some(EqState::Custom(bands)) = r.equalizer.value().map(|w| *w.shown()) else {
            return;
        };
        self.drawn = true;
        let whole = whole_curve(&bands);
        let refused = whole.map(|c| self.offer.refusal(SoundcoreSetting::EqCustom(c)));
        for ((i, hz), now) in EQ_BAND_HZ.into_iter().enumerate().zip(bands) {
            // A write of a preset, or of another band, is not this row's.
            let band = move |e: EqState| match e {
                EqState::Custom(all) => all.get(i).copied().unwrap_or(now),
                EqState::Preset(_) | EqState::HearId { .. } => now,
            };
            let field = Field::from(&r.equalizer).map(band);
            let title = words::hertz(hz);
            let (Some(curve), Some(None)) = (whole, &refused) else {
                self.kit.value(&title, field, |t| words::decibels(*t));
                continue;
            };
            let range = i32::from(EQ_RANGE_DB);
            self.kit.slider(
                &title,
                field.map(|tenths| tenths / 10),
                Range::new(range.saturating_neg(), range),
                |db| format!("{} dB", crate::view::kit::signed(db)),
                |db| {
                    let mut next = curve;
                    if let (Some(slot), Ok(db)) = (next.get_mut(i), i8::try_from(db)) {
                        *slot = db;
                    }
                    setting(SoundcoreSetting::EqCustom(next))
                },
            );
        }
        let flat = SoundcoreSetting::EqCustom([0; 8]);
        match refused {
            Some(None) => {
                self.note("A band is sent when you let go of it, with the other seven.".to_owned());
            }
            None if self.offer.refusal(flat).is_none() => self.note(
                "This curve has gains between whole decibels, which this app cannot send. Choose a preset, then Custom, to make a new one."
                    .to_owned(),
            ),
            // The Equalizer row says why nothing of it is changed.
            Some(Some(_)) | None => {}
        }
    }

    fn touch(&mut self, r: &SoundcoreReadings) {
        self.start_group("Touch controls");
        for g in &r.gestures {
            let title = words::gesture(g.button);
            let button = g.button;
            let to = |action| SoundcoreSetting::Gesture { button, action };
            if !self.has_row(&g.reading) {
                continue;
            }
            let field = Field::from(&g.reading).map(|g| g.action);
            let actions = self.offer.gesture_actions(button);
            let asked = actions.first().copied().unwrap_or(GestureAction::PlayPause);
            if let Some(reason) = self.offer.refusal(to(asked)) {
                self.shown_only(&title, field, words::action, &reason);
                continue;
            }
            for (left, reason) in self.offer.left_out(&words::ACTIONS.map(to)) {
                if let SoundcoreSetting::Gesture { action, .. } = left {
                    self.left_out.push((words::action(&action), reason));
                }
            }
            let options: Vec<_> = actions.iter().map(|a| (words::action(a), *a)).collect();
            self.kit
                .choice(&title, field, &options, words::action, |a| setting(to(a)));
        }
        let set = |noise_cancelling, transparency, normal| CycleSet {
            noise_cancelling,
            transparency,
            normal,
        };
        let cycles = vec![
            set(true, true, true),
            set(true, true, false),
            set(true, false, true),
            set(false, true, true),
        ];
        self.choice(
            "Noise control cycle",
            Some("What a touch control set to Noise control steps through"),
            &r.cycle,
            (cycles, set(true, true, true)),
            words::cycle,
            SoundcoreSetting::NoiseCycle,
        );
    }

    fn settings(&mut self, r: &SoundcoreReadings) {
        self.start_group("Settings");
        for f in &r.flags {
            let flag: Flag = f.flag;
            self.switch(words::flag(flag), &f.reading, |on| {
                SoundcoreSetting::Flag(flag, on)
            });
        }
        let immersive = self.offer.immersive_modes();
        self.choice(
            "Immersive experience",
            None,
            &r.immersive,
            (immersive, Immersive::Off),
            words::immersive,
            SoundcoreSetting::Immersive,
        );
        let times = self.offer.power_off_times();
        // What is left out is said of a setting that is changed, not of one that is only shown.
        let left_out = if times.is_empty() {
            Vec::new()
        } else {
            self.offer
                .left_out(&words::POWER_OFF.map(SoundcoreSetting::AutoPowerOff))
        };
        for (left, reason) in left_out {
            if let SoundcoreSetting::AutoPowerOff(time) = left {
                let name = format!("Auto power off after {}", words::power_off(&time));
                self.left_out.push((name, reason));
            }
        }
        self.choice(
            "Auto power off",
            None,
            &r.auto_power_off,
            (times, SoundcoreAutoPowerOff::Off),
            words::power_off,
            SoundcoreSetting::AutoPowerOff,
        );
        if self.has_row(&r.volume_limit) {
            self.kit
                .value(
                    "Volume limit",
                    Field::reported(&r.volume_limit),
                    words::volume_limit,
                )
                .sub("Hearing protection: change it in the Soundcore app");
        }
    }

    fn connection(&mut self, r: &SoundcoreReadings) {
        const APP: &str = "Change it in the Soundcore app";
        self.start_group("Connection");
        if self.has_row(&r.ldac) {
            self.kit
                .value("LDAC", Field::reported(&r.ldac), |on| on_off(*on))
                .sub(APP);
        }
        if self.has_row(&r.multipoint) {
            self.kit
                .value("Dual connection", Field::reported(&r.multipoint), |on| {
                    on_off(*on)
                })
                .sub(APP);
        }
        // A list this app does not ask for is no row: the dual connection row says that there is one.
        if has(&r.hosts) && self.has_row(&r.hosts) {
            self.kit
                .value("Connected devices", Field::reported(&r.hosts), |h| {
                    words::hosts(h)
                });
        }
    }
}

/// What the equalizer row selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Preset(EqPreset),
    Custom,
    /// `HearID` plays; it is shown and never set.
    Hearing,
}

impl Pick {
    fn of(state: EqState) -> Self {
        match state {
            EqState::Preset(p) => Pick::Preset(p),
            EqState::Custom(_) => Pick::Custom,
            EqState::HearId { .. } => Pick::Hearing,
        }
    }

    fn words(self) -> String {
        match self {
            Pick::Preset(EqPreset::Unknown(id)) => crate::view::kit::unrecognised(u32::from(id)),
            Pick::Preset(p) => words::preset(p).to_owned(),
            Pick::Custom => "Custom".to_owned(),
            Pick::Hearing => "HearID (set in the Soundcore app)".to_owned(),
        }
    }
}

fn whole_curve(bands: &[i16; 8]) -> Option<[i8; 8]> {
    let mut curve = [0; 8];
    for (slot, tenths) in curve.iter_mut().zip(bands) {
        *slot = whole_db(*tenths)?;
    }
    Some(curve)
}

/// The curve "Custom" starts from: the one a write asked for that was not confirmed, else the preset's
/// that plays, so the sound stays as it is; flat where the app does not set that preset's curve.
fn custom_start(reading: &Reading<WriteState<EqState>>, offer: &SoundcoreOffer) -> [i8; 8] {
    let asked = match reading.value() {
        Some(WriteState::NotConfirmed {
            requested: EqState::Custom(bands),
            ..
        }) => whole_curve(bands),
        Some(
            WriteState::Confirmed(_) | WriteState::Pending { .. } | WriteState::NotConfirmed { .. },
        )
        | None => None,
    };
    let preset = || match reading.value().map(WriteState::shown) {
        Some(EqState::Preset(p)) if offer.takes(SoundcoreSetting::EqPreset(*p)).is_ok() => {
            preset_curve(*p)
        }
        Some(EqState::Preset(_) | EqState::Custom(_) | EqState::HearId { .. }) | None => None,
    };
    asked.or_else(preset).unwrap_or_default()
}
