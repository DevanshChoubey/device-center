//! The settings of the earbuds that `dc_api::earbuds` lists on their device page: noise control, sound, touch and what is
//! left, each a row of the page kit, made from the list that the model has (`dc_api::earbuds`).
//!
//! Which settings and values a model has, their names and why something cannot be changed are dc-api's. A model with no
//! settings, and one that reports another model than its name says, have no page here: the device page shows the batteries.
//! The mock is `design/mock/brands/earbuds.js`.

use dc_api::earbuds::{
    Choice, Curve, EarbudsReadings, EarbudsSetting, Model, Offer, OwnCurve, Side, What,
    change_refused, model_of, settings_not_tried,
};
use dc_api::{DeviceSnapshot, Setting, SettingsSupport};
use dc_core::{DeviceClass, Freshness, LinkState, ReadError, Reading, WriteState};

use crate::view::galaxy::WriteLine;
use crate::view::input::unread::{SEND, UnreadLine};
use crate::view::kit::{
    CONFIRMED_NOTE, CONFIRMED_NOTE_HEADPHONES, Face, Field, Group as Card, Kit, Page, Range, Row,
    Segment, Slider, unrecognised,
};
use crate::view::time::{Now, clock_time};
use crate::writes::Writes;

/// The line under the game mode switch (the approved one of the OPPO page).
const GAME_LINE: &str = "Less audio delay, for games";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let readings = s.earbuds.as_ref()?;
    if s.settings != SettingsSupport::CliOnly {
        return None;
    }
    let model = model_of(s)?;
    let mut k = Kit::new(s, writes, now);
    if let Some(not_tried) = settings_not_tried(model) {
        let confirmed = if s.class == Some(DeviceClass::Headphones) {
            CONFIRMED_NOTE_HEADPHONES
        } else {
            CONFIRMED_NOTE
        };
        k.footnote(format!("{confirmed} {not_tried}"));
    }
    for group in [
        Group::Noise,
        Group::Sound,
        Group::Controls,
        Group::Alerts,
        Group::Left,
        Group::Right,
        Group::Device,
    ] {
        rows(&mut k, model, readings, group);
    }
    Some(k.finish())
}

/// The line under a switch.
const fn line(what: What) -> Option<&'static str> {
    match what {
        What::GameMode => Some(GAME_LINE),
        What::AdaptiveSound => Some("The volume follows the noise around you"),
        What::Sharing => {
            Some("Each earbud keeps its own volume while two people listen. Needs in-ear detection")
        }
        What::Alerts => Some("The earbuds listen for the sounds below"),
        What::VoiceAware => Some("You hear your own voice in a call"),
        // Google's app sends the two together.
        What::AlertBaby | What::AlertDog | What::AlertSiren => {
            Some("Changing it also turns attention alerts on")
        }
        What::Noise
        | What::Cancelling
        | What::Ambient
        | What::MovieMode
        | What::SpatialAudio
        | What::DynamicEq
        | What::Bass
        | What::TwoDevices
        | What::InEar
        | What::Touch
        | What::Microphone
        | What::AutoOff
        | What::Equalizer
        | What::Curve
        | What::Connection
        | What::TakenOut
        | What::AdaptiveCancelling
        | What::Delay
        | What::WindNoise
        | What::Loudness
        | What::BassLevel
        | What::OneEarbud
        | What::CaseTones
        | What::Prompts
        | What::CallNoise
        | What::Mistouch
        | What::HoldVolume
        | What::SwapSides
        | What::DropAlert
        | What::OneEarStereo
        | What::ButtonSounds
        | What::BusyLight
        | What::RefuseCalls
        | What::MuteReminder
        | What::LiftToMute
        | What::Key(_) => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Noise,
    Sound,
    Controls,
    Alerts,
    Left,
    Right,
    Device,
}

impl Group {
    const fn of(what: What) -> Self {
        match what {
            What::Noise
            | What::AdaptiveCancelling
            | What::Cancelling
            | What::Ambient
            | What::WindNoise
            | What::OneEarbud => Self::Noise,
            What::GameMode
            | What::MovieMode
            | What::SpatialAudio
            | What::DynamicEq
            | What::Bass
            | What::Equalizer
            | What::Curve
            | What::Connection
            | What::Delay
            | What::Microphone
            | What::AdaptiveSound
            | What::Loudness
            | What::BassLevel
            | What::VoiceAware
            | What::CallNoise
            | What::OneEarStereo => Self::Sound,
            What::Touch
            | What::InEar
            | What::TakenOut
            | What::Sharing
            | What::Mistouch
            | What::HoldVolume
            | What::SwapSides => Self::Controls,
            What::Alerts | What::AlertBaby | What::AlertDog | What::AlertSiren => Self::Alerts,
            What::Key(key) => match key.side {
                Side::Left => Self::Left,
                Side::Right => Self::Right,
            },
            What::TwoDevices
            | What::AutoOff
            | What::CaseTones
            | What::Prompts
            | What::DropAlert
            | What::ButtonSounds
            | What::BusyLight
            | What::RefuseCalls
            | What::MuteReminder
            | What::LiftToMute => Self::Device,
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Noise => "Noise control",
            Self::Sound => "Sound",
            Self::Controls => "Controls",
            Self::Alerts => "Sounds around you",
            Self::Left => "Left earbud",
            Self::Right => "Right earbud",
            Self::Device => "Device",
        }
    }
}

fn rows(k: &mut Kit<'_>, model: &Model, readings: &EarbudsReadings, group: Group) {
    let drawn: Vec<_> = model
        .offers()
        .filter(|offer| Group::of(offer.what) == group)
        .filter_map(|offer| Some((offer, readings.get(offer.what)?)))
        // A gesture that the earbuds leave out of their list is one they do not have.
        .filter(|(offer, reading)| {
            !(matches!(offer.what, What::Key(_))
                && matches!(reading, Reading::Error(ReadError::NotReported)))
        })
        .collect();
    if drawn.is_empty() {
        return;
    }
    k.group(group.title());
    for (offer, reading) in drawn {
        row(k, offer, Field::from(reading));
    }
}

fn row(k: &mut Kit<'_>, offer: &'static Offer, field: Field<Choice>) {
    let what = offer.what;
    let title = what.label();
    let shown = field.shown().copied();
    let lock = shown.and_then(|current| change_refused(offer, current));
    let to = |choice| Setting::Earbuds(EarbudsSetting { what, choice });
    let switch = offer
        .values
        .iter()
        .all(|(c, _)| matches!(c, Choice::On | Choice::Off))
        && !matches!(shown, Some(Choice::Unknown(_)));
    // A strip has room for five.
    let strip = segments(offer);
    if what == What::Noise && strip.len() == offer.values.len() && strip.len() <= 5 {
        k.modes(&title, field, &strip, |c| words(*c), to)
            .locked(lock);
        return;
    }
    if switch {
        let row = k.switch(&title, field.map(|c| c == Choice::On), |on| {
            to(if on { Choice::On } else { Choice::Off })
        });
        if let Some(line) = line(what) {
            row.sub(line);
        }
        row.read_only(lock);
        return;
    }
    let options: Vec<(String, Choice)> =
        offer.values.iter().map(|(c, _)| (words(*c), *c)).collect();
    let row = k.choice(&title, field, &options, |c| words(*c), to);
    if offer.only_shown.is_some() {
        row.read_only(lock);
    } else {
        row.locked(lock);
    }
}

/// Every noise control mode, in the order of the page.
const MODES: [(Choice, Face, &str, &str); 9] = [
    (Choice::Off, Face::Off, "Off", "Off"),
    (
        Choice::Transparency,
        Face::Transparency,
        "Transparency",
        "Transparency",
    ),
    // The words of JBL's app, as on the page of the other JBL models.
    (Choice::TalkThru, Face::Transparency, "TalkThru", "TalkThru"),
    (
        Choice::AmbientAware,
        Face::Transparency,
        "Ambient Aware",
        "Ambient",
    ),
    (
        Choice::NoiseCancelling,
        Face::NoiseCancelling,
        "Noise Cancelling",
        "Noise Canc.",
    ),
    (
        Choice::Level(1),
        Face::NoiseCancelling,
        "Level 1",
        "Level 1",
    ),
    (
        Choice::Level(2),
        Face::NoiseCancelling,
        "Level 2",
        "Level 2",
    ),
    (Choice::Adaptive, Face::Adaptive, "Adaptive", "Adaptive"),
    (Choice::Wind, Face::Wind, "Against wind", "Wind"),
];

/// A fifth of the strip is too narrow for the whole word.
const TRANSPARENCY_OF_FIVE: &str = "Transp.";

fn segments(offer: &Offer) -> Vec<Segment<Choice>> {
    let modes: Vec<_> = MODES
        .iter()
        .filter(|(choice, ..)| offer.byte(*choice).is_some())
        .collect();
    let narrow = modes.len() == 5;
    modes
        .into_iter()
        .map(|(choice, face, label, short)| {
            let short = if narrow && *choice == Choice::Transparency {
                TRANSPARENCY_OF_FIVE
            } else {
                short
            };
            Segment::new(*face, label, *choice).short(short)
        })
        .collect()
}

/// The equalizer of the person's own: the sliders, and the button under them.
pub struct OwnEqualizer {
    /// A slider per band; each step is the whole curve.
    pub page: Page<Curve>,
    /// Whether a slider that is let go changes the earbuds. Where they cannot say their curve it only moves the draft.
    pub confirmed: bool,
    /// The button under the sliders: its title, its line and the curve it sends.
    pub button: Option<OwnButton>,
    /// The line beside the button.
    pub line: UnreadLine,
    /// What is said under the button.
    pub footnote: String,
}

/// The button under the sliders.
pub struct OwnButton {
    /// The row's title.
    pub title: &'static str,
    /// The line under it.
    pub sub: &'static str,
    /// The button's word.
    pub word: &'static str,
    /// What it sends.
    pub curve: Curve,
    /// Whether it can be pressed.
    pub enabled: bool,
    /// What "Flat" beside it moves the draft to: the maker's standard curve. `None` for no such button.
    pub flat: Option<Curve>,
}

/// What is said after the link dropped while a curve was going out.
const CUT_SHORT: &str = "The link dropped while the curve was going out, so only part of it may have been taken. Send it again.";

/// The equalizer of `s`; `None` for a device without one. Where the earbuds cannot say their curve, the sliders are at `draft`,
/// or at the maker's standard curve.
pub fn own_equalizer(
    s: &DeviceSnapshot,
    writes: &Writes,
    now: &Now,
    draft: Option<Curve>,
) -> Option<OwnEqualizer> {
    let readings = s.earbuds.as_ref()?;
    let own = readings.curve.as_ref()?;
    let connected = matches!(s.link, LinkState::Connected { .. });
    let idle = connected && !writes.pending(s.id);
    if let Some(reading) = &own.reading {
        return read_back(s, own, reading, writes, idle);
    }
    let bands = own.frequencies.len();
    // The sliders keep what was last sent, or what was being sent when the link dropped.
    let curve = draft
        .or(readings.cut_short)
        .or_else(|| own.sent.map(|sent| sent.curve))
        .filter(|c| c.steps().len() == bands)
        .or_else(|| Curve::flat(bands))?;
    Some(OwnEqualizer {
        page: sliders(own, curve, idle),
        confirmed: false,
        button: Some(OwnButton {
            title: "Send this curve",
            sub: "Nothing is sent until then",
            word: SEND,
            curve,
            enabled: idle,
            flat: Curve::flat(bands),
        }),
        line: readings.cut_short.map_or_else(
            || sent_line(s, own, writes, now),
            |_| UnreadLine::Failed(CUT_SHORT.to_owned(), true),
        ),
        footnote: footnote(
            own,
            "These earbuds do not say what their equalizer is, so Device Center shows no curve as theirs and \
                     cannot put an older one back. The sliders start at the maker's standard curve.",
        ),
    })
}

/// An equalizer that the earbuds say back: the sliders show what they said, and the curve they had before any change can be put
/// back.
fn read_back(
    s: &DeviceSnapshot,
    own: &OwnCurve,
    reading: &Reading<WriteState<Choice>>,
    writes: &Writes,
    idle: bool,
) -> Option<OwnEqualizer> {
    let field = Field::from(reading);
    let Some(Choice::Curve(shown)) = field.shown().copied() else {
        return None;
    };
    let state = reading.value();
    let live = !matches!(
        reading,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    );
    let enabled = idle && live && !matches!(state, Some(WriteState::Pending { .. }));
    let said = if let Some((Setting::Earbuds(setting), error)) = writes.refusal_of(s.id)
        && setting.what == What::Curve
    {
        UnreadLine::Failed(crate::view::kit::sentence(&error.to_string()), false)
    } else {
        match state {
            Some(WriteState::Pending { .. }) => UnreadLine::Waits(
                "Waiting for the earbuds to confirm your curve\u{2026}".to_owned(),
            ),
            Some(WriteState::NotConfirmed { .. }) => UnreadLine::Failed(
                "The earbuds did not confirm the change. The sliders show what they last said."
                    .to_owned(),
                false,
            ),
            Some(WriteState::Confirmed(_)) | None => UnreadLine::None,
        }
    };
    let button = own
        .before
        .filter(|before| *before != shown)
        .map(|before| OwnButton {
            title: "The curve from before",
            sub: "What it was before the first change",
            word: "Put back",
            curve: before,
            enabled,
            flat: None,
        });
    let mut footnote = footnote(own, "The sliders show what the earbuds last said.");
    if !live {
        footnote.push_str(" Changes are off until the earbuds send current values.");
    }
    Some(OwnEqualizer {
        page: sliders(own, shown, enabled),
        confirmed: true,
        button,
        line: said,
        footnote,
    })
}

fn footnote(own: &OwnCurve, start: &str) -> String {
    if own.untried {
        format!("{start} As far as we know, nobody has tried this on this model yet.")
    } else {
        start.to_owned()
    }
}

fn sliders(own: &OwnCurve, curve: Curve, enabled: bool) -> Page<Curve> {
    let rows = own
        .frequencies
        .iter()
        .zip(curve.steps())
        .enumerate()
        .map(|(at, (hz, step))| Row::Slider(band(own, curve, at, *hz, *step, enabled)))
        .collect();
    Page::Groups {
        groups: vec![Card {
            title: "Your own equalizer".to_owned(),
            rows,
            note: None,
        }],
        footnote: None,
    }
}

fn band(
    own: &OwnCurve,
    curve: Curve,
    at: usize,
    hz: u32,
    step: i8,
    enabled: bool,
) -> Slider<Curve> {
    let stride = usize::from(own.stride.max(1));
    let targets = (own.lowest..=own.highest)
        .step_by(stride)
        .map(|s| curve.with(at, s))
        .collect();
    let range = Range::new(i32::from(own.lowest), i32::from(own.highest));
    Slider {
        title: frequency(hz),
        sub: None,
        value: i32::from(step),
        words: gain(i32::from(step)),
        range: range.step(i32::from(own.stride)),
        enabled,
        notes: Vec::new(),
        targets,
        line: WriteLine::None,
        retry: None,
    }
}

/// `+3.5 dB`, `0 dB`, from tenths of a dB.
fn gain(tenths: i32) -> String {
    let sign = match tenths.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let size = tenths.unsigned_abs();
    match (size / 10, size % 10) {
        (whole, 0) => format!("{sign}{whole} dB"),
        (whole, part) => format!("{sign}{whole}.{part} dB"),
    }
}

/// `31.5 Hz`, `1 kHz`.
fn frequency(tenths: u32) -> String {
    let (hz, tenth) = (tenths / 10, tenths % 10);
    if hz >= 1000 {
        match (hz / 1000, hz % 1000 / 100) {
            (k, 0) => format!("{k} kHz"),
            (k, part) => format!("{k}.{part} kHz"),
        }
    } else if tenth == 0 {
        format!("{hz} Hz")
    } else {
        format!("{hz}.{tenth} Hz")
    }
}

fn sent_line(s: &DeviceSnapshot, own: &OwnCurve, writes: &Writes, now: &Now) -> UnreadLine {
    let curve = |setting: &Setting| {
        if let Setting::Earbuds(EarbudsSetting {
            what: What::Curve,
            choice: Choice::Curve(curve),
        }) = setting
        {
            return Some(*curve);
        }
        None
    };
    if writes.outstanding(s.id).and_then(curve).is_some() {
        return UnreadLine::Waits("Sending your curve\u{2026}".to_owned());
    }
    if let Some((setting, error)) = writes.refusal_of(s.id)
        && curve(setting).is_some()
    {
        return UnreadLine::Failed(crate::view::kit::sentence(&error.to_string()), true);
    }
    own.sent.map_or(UnreadLine::None, |sent| {
        let time = clock_time(sent.at, &now.tz);
        let what = Choice::Curve(sent.curve).label();
        UnreadLine::Sent(format!(
            "Sent at {time}: {what}. The earbuds can't confirm it."
        ))
    })
}

fn words(choice: Choice) -> String {
    if let Choice::Unknown(raw) = choice {
        unrecognised(u32::from(raw))
    } else {
        choice.label()
    }
}

#[cfg(test)]
mod tests;
