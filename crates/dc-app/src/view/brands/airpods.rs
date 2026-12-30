//! The settings of AirPods and Beats devices on their device page: the noise control strip, and
//! what else the model reports (design/mock/brands/airpods.js, scenes `airpods`…; gap G135).
//!
//! Which modes a model has, which of them can be asked for and why not the others comes from
//! `dc_api::airpods::mode_choices`. A mode that cannot be asked for has no segment: a line under
//! the strip says why, as on the Galaxy page, and while the device is in it none is selected. A
//! model whose settings this app cannot read or change has its battery and one footnote. What the
//! earbuds never say back has its own rows under the page ([`sends`]).

use dc_api::airpods::{
    AirpodsModel, AirpodsReadings, AirpodsSetting, AppleLink, Cycle, ModeRefusal, NoiseMode,
    OneWay, OneWayKind, Placement, PressSpeed, SwipeLength, Tune, TuneKind, mode_choices, model_of,
};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{DeviceClass, LinkState, ReadError, Reading};

use crate::view::input::Banner;
use crate::view::input::unread::{UnreadLine, UnreadPage, UnreadRow};
use crate::view::kit::{Face, Field, Kit, Page, Segment};
use crate::view::time::{Now, clock_time};
use crate::writes::Writes;

/// The noise control group's title and its row's.
const NOISE: &str = "Noise control";
/// The group of the settings the earbuds report when the link opens.
const SETTINGS: &str = "Settings";
/// What is said under that group, before anything is chosen.
const DATED_NOTE: &str = "Device Center reads these when it opens its link to the earbuds, so a change made elsewhere shows after the next connection. To check a change it may close and reopen that link once. Your audio stays connected.";
/// The group of what the earbuds only report.
const CONTROLS: &str = "Controls";
/// The ear detection row.
const EAR_DETECTION: &str = "Ear detection";
/// Why off has no segment: this app cannot know whether the earbuds accept it.
const NO_OFF: &str = "Off works only while Off Listening Mode is on in the earbuds' settings, which Device Center cannot read. Turn noise control off on an iPhone, iPad or Mac.";
/// Why adaptive has no segment.
const NO_ADAPTIVE: &str = "Device Center shows Adaptive but cannot turn it on yet. Turn it on with an iPhone, iPad or Mac.";
/// The footnote of a model that reports only its battery to this app.
const BATTERY_ONLY: &str = "Device Center only shows the battery of this model. Change its settings on an iPhone, iPad or Mac.";
/// The group of what is only sent.
const SENT_ONLY: &str = "Sent only";
/// The banner over it.
const SENT_TITLE: &str = "The earbuds can't confirm these";
/// What the banner says.
const SENT_TEXT: &str = "Device Center sends your choice once. The earbuds never say how these are set, so nothing is shown as their setting.";
/// The row of the press-and-hold cycle, and what is said before a choice.
const CYCLE: &str = "Press and hold steps through";
const CYCLE_SUB: &str =
    "At least two modes. It applies when press and hold is set to noise control.";
/// The row of automatic ear detection, and what is said before a choice.
const EAR_SWITCH: &str = "Automatic ear detection";
const EAR_SWITCH_SUB: &str = "Off: music won't pause when you take an earbud out.";
/// The ear detection row before the first report of this link: the earbuds owe none until one
/// moves, so this is not "did not answer".
const EAR_NOT_YET: &str = "The earbuds report this when one is put in or taken out";

/// The banner of a link that is chosen (on a Mac), before and after its bold words.
const OWN_TITLE: &str = "AirPods on a Mac: new, and not tried by us.";
const OWN_TEXT: &str = "Device Center opens its own link to the earbuds beside the one of macOS. If your AirPods act strangely, turn this off.";

/// The banner over the page where Device Center's link to the earbuds is opened only when chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnLink {
    /// The words in bold.
    pub title: &'static str,
    /// The rest, with why the link was given up.
    pub text: String,
    /// Whether "Connect" is offered.
    pub connect: bool,
    /// Whether "Turn off" is offered.
    pub turn_off: bool,
}

/// The banner of `s`; `None` where the link opens by itself, or the device is not connected.
pub fn own_link(s: &DeviceSnapshot) -> Option<OwnLink> {
    let link = s.airpods.as_ref()?.link.as_ref()?;
    if !matches!(s.link, LinkState::Connected { .. }) {
        return None;
    }
    let (why, connect, turn_off) = match link {
        AppleLink::Off => (None, true, false),
        AppleLink::On => (None, false, true),
        AppleLink::Stopped(why) => (Some(why), true, true),
    };
    let text = why.map_or_else(|| OWN_TEXT.to_owned(), |why| format!("{OWN_TEXT} {why}"));
    Some(OwnLink {
        title: OWN_TITLE,
        text,
        connect,
        turn_off,
    })
}

/// Whether nothing is read from the earbuds because our link to them is not open.
fn closed(r: &AirpodsReadings) -> bool {
    matches!(r.link, Some(AppleLink::Off | AppleLink::Stopped(_)))
}

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let (model, r) = (model_of(s)?, s.airpods.as_ref()?);
    let choices = mode_choices(model);
    let mut k = Kit::new(s, writes, now);
    // Nothing is read: only the banner of [`own_link`] is shown.
    if closed(r) {
        return Some(k.finish());
    }
    if choices.is_empty() {
        if !has_settings(model) {
            k.values_only(BATTERY_ONLY);
        }
        // It has noise control and does not report it to this app: dc-api's reason, not silence.
        if model.unread_noise_control() {
            k.value(NOISE, &sentence(s, &r.noise_control), |m| {
                words(*m).to_owned()
            });
        }
    } else {
        k.group(NOISE);
        let segments: Vec<_> = choices
            .iter()
            .filter(|c| c.refused.is_none())
            .map(|c| segment(c.mode))
            .collect();
        k.modes(
            NOISE,
            &r.noise_control,
            &segments,
            |m| words(*m).to_owned(),
            |m| Setting::Airpods(AirpodsSetting::NoiseControl(m)),
        );
        // Without a mode the row says why there is none, and nothing about choosing one.
        let answered = matches!(
            r.noise_control,
            Reading::Value { .. } | Reading::Error(ReadError::InvalidValue { .. })
        );
        for refused in choices
            .iter()
            .filter_map(|c| c.refused)
            .filter(|_| answered)
        {
            k.reason(match refused {
                ModeRefusal::OffNeedsListeningMode => NO_OFF,
                ModeRefusal::AdaptiveNotSent => NO_ADAPTIVE,
            });
        }
    }
    settings(&mut k, model, r);
    k.group(CONTROLS);
    if model.ear_detection {
        k.value(EAR_DETECTION, Field::reported(&ear_detection(r)), |v| {
            worn(*v)
        });
    }
    Some(k.finish())
}

/// Whether the model has any setting this app changes or sends, apart from its noise control.
fn has_settings(model: &AirpodsModel) -> bool {
    TuneKind::ALL.into_iter().any(|kind| model.has(kind))
        || model.has_one_way(OneWayKind::PressAndHold)
        || model.has_one_way(OneWayKind::EarDetection)
}

const fn set(tune: Tune) -> Setting {
    Setting::Airpods(AirpodsSetting::Tune(tune))
}

/// Whether the earbuds said this setting when their link opened. One they did not say is not
/// offered, and does not hold the page back.
fn reported(model: &AirpodsModel, r: &AirpodsReadings, kind: TuneKind) -> bool {
    model.has(kind)
        && matches!(
            r.tune(kind),
            Reading::Value { .. } | Reading::Error(ReadError::InvalidValue { .. })
        )
}

/// The settings the earbuds report when the link opens, on the models that have them.
fn settings(k: &mut Kit<'_>, model: &AirpodsModel, r: &AirpodsReadings) {
    if !(TuneKind::ALL.into_iter()).any(|kind| reported(model, r, kind)) {
        return;
    }
    k.group(SETTINGS);
    k.group_note(DATED_NOTE);
    switches(k, model, r);
    choices(k, model, r);
}

/// Whether a setting that is a switch is on.
const fn is_on(tune: Tune) -> bool {
    matches!(
        tune,
        Tune::ConversationalAwareness(true)
            | Tune::OneBudNoiseCancelling(true)
            | Tune::PersonalizedVolume(true)
            | Tune::VolumeSwipe(true)
    )
}

fn switches(k: &mut Kit<'_>, model: &AirpodsModel, r: &AirpodsReadings) {
    type Make = fn(bool) -> Tune;
    let rows: [(TuneKind, &str, &str, Make); 4] = [
        (
            TuneKind::ConversationalAwareness,
            "Conversational awareness",
            "Lowers what is playing when you talk",
            Tune::ConversationalAwareness,
        ),
        (
            TuneKind::OneBudNoiseCancelling,
            "Noise cancelling with one earbud",
            "Keeps noise cancelling on with only one earbud in",
            Tune::OneBudNoiseCancelling,
        ),
        (
            TuneKind::PersonalizedVolume,
            "Personalized volume",
            "The volume follows your surroundings and your habits",
            Tune::PersonalizedVolume,
        ),
        (
            TuneKind::VolumeSwipe,
            "Volume swipe",
            "Swipe up or down on a stem to change the volume",
            Tune::VolumeSwipe,
        ),
    ];
    for (kind, title, sub, make) in rows {
        if reported(model, r, kind) {
            let field = Field::from(r.tune(kind)).map(is_on);
            k.switch(title, field, move |on| set(make(on))).sub(sub);
        }
    }
}

fn choices(k: &mut Kit<'_>, model: &AirpodsModel, r: &AirpodsReadings) {
    if reported(model, r, TuneKind::VolumeSwipeLength) {
        let length = Tune::VolumeSwipeLength;
        k.choice(
            "Time between swipes",
            &r.volume_swipe_length,
            &[
                ("Default", length(SwipeLength::Default)),
                ("Longer", length(SwipeLength::Longer)),
                ("Longest", length(SwipeLength::Longest)),
            ],
            |t| tune_words(*t).to_owned(),
            set,
        );
    }
    if reported(model, r, TuneKind::PressSpeed) {
        let speed = Tune::PressSpeed;
        k.choice(
            "Press speed",
            &r.press_speed,
            &[
                ("Default", speed(PressSpeed::Default)),
                ("Slower", speed(PressSpeed::Slower)),
                ("Slowest", speed(PressSpeed::Slowest)),
            ],
            |t| tune_words(*t).to_owned(),
            set,
        );
    }
}

/// The value of a choice inside a sentence.
const fn tune_words(tune: Tune) -> &'static str {
    match tune {
        Tune::VolumeSwipeLength(SwipeLength::Default) | Tune::PressSpeed(PressSpeed::Default) => {
            "Default"
        }
        Tune::VolumeSwipeLength(SwipeLength::Longer) => "Longer",
        Tune::VolumeSwipeLength(SwipeLength::Longest) => "Longest",
        Tune::PressSpeed(PressSpeed::Slower) => "Slower",
        Tune::PressSpeed(PressSpeed::Slowest) => "Slowest",
        Tune::ConversationalAwareness(_)
        | Tune::OneBudNoiseCancelling(_)
        | Tune::PersonalizedVolume(_)
        | Tune::VolumeSwipe(_) => "",
    }
}

/// Every choice of at least two of `modes`, the smaller first.
fn cycles(modes: &[NoiseMode]) -> Vec<(String, OneWay)> {
    let mut all: Vec<Vec<NoiseMode>> = vec![Vec::new()];
    for mode in modes {
        let with: Vec<_> = all
            .iter()
            .map(|s| [s.as_slice(), &[*mode]].concat())
            .collect();
        all.extend(with);
    }
    all.retain(|chosen| chosen.len() >= Cycle::MIN);
    all.sort_by_key(Vec::len);
    all.into_iter()
        .map(|chosen| {
            let cycle = Cycle::of(&chosen);
            (cycle_words(cycle), OneWay::PressAndHold(cycle))
        })
        .collect()
}

fn cycle_words(cycle: Cycle) -> String {
    let words: Vec<_> = cycle.modes().into_iter().map(words).collect();
    words.join(" + ")
}

fn one_way_words(what: OneWay) -> String {
    match what {
        OneWay::PressAndHold(cycle) => cycle_words(cycle),
        OneWay::EarDetection(true) => "On".to_owned(),
        OneWay::EarDetection(false) => "Off".to_owned(),
    }
}

/// The line under a row of [`sends`].
fn sent_line(
    s: &DeviceSnapshot,
    r: &AirpodsReadings,
    writes: &Writes,
    now: &Now,
    kind: OneWayKind,
) -> UnreadLine {
    let ours = |setting: &Setting| {
        if let Setting::Airpods(AirpodsSetting::Send(what)) = setting
            && what.kind() == kind
        {
            return Some(*what);
        }
        None
    };
    if let Some(what) = writes.outstanding(s.id).and_then(ours) {
        return UnreadLine::Waits(format!("Sending {}\u{2026}", one_way_words(what)));
    }
    if let Some((setting, error)) = writes.refusal_of(s.id)
        && ours(setting).is_some()
    {
        return UnreadLine::Failed(crate::view::kit::sentence(&error.to_string()), true);
    }
    r.sent
        .iter()
        .find(|sent| sent.what.kind() == kind)
        .map_or(UnreadLine::None, |sent| {
            let time = clock_time(sent.at, &now.tz);
            let what = one_way_words(sent.what);
            UnreadLine::Sent(format!(
                "Sent at {time}: {what}. The earbuds can't confirm it."
            ))
        })
}

/// The rows of what the earbuds never say back, under the page; `None` on a model without any.
pub fn sends(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<UnreadPage<OneWay>> {
    let (model, r) = (model_of(s)?, s.airpods.as_ref()?);
    if closed(r) {
        return None;
    }
    let enabled = matches!(s.link, LinkState::Connected { .. }) && !writes.pending(s.id);
    let row = |kind, title, sub, values: Vec<(String, OneWay)>| {
        let waits = writes.outstanding(s.id).and_then(|setting| {
            values
                .iter()
                .position(|(_, v)| *setting == Setting::Airpods(AirpodsSetting::Send(*v)))
        });
        UnreadRow {
            group: SENT_ONLY,
            title,
            sub,
            waits,
            values,
            enabled,
            line: sent_line(s, r, writes, now, kind),
        }
    };
    let mut rows = Vec::new();
    if model.has_one_way(OneWayKind::PressAndHold) {
        let values = cycles(&model.cycle_modes());
        rows.push(row(OneWayKind::PressAndHold, CYCLE, CYCLE_SUB, values));
    }
    if model.has_one_way(OneWayKind::EarDetection) {
        let values = [true, false].map(OneWay::EarDetection);
        let values = values.map(|v| (one_way_words(v), v)).to_vec();
        rows.push(row(
            OneWayKind::EarDetection,
            EAR_SWITCH,
            EAR_SWITCH_SUB,
            values,
        ));
    }
    (!rows.is_empty()).then(|| UnreadPage {
        banner: Banner {
            warn: false,
            title: SENT_TITLE.to_owned(),
            text: SENT_TEXT.to_owned(),
        },
        rows,
        footnote: String::new(),
        beside: true,
    })
}

fn segment(mode: NoiseMode) -> Segment<NoiseMode> {
    let (face, label) = match mode {
        NoiseMode::Off => (Face::Off, "Off"),
        NoiseMode::Transparency => (Face::Transparency, "Transparency"),
        NoiseMode::NoiseCancelling => (Face::NoiseCancelling, "Noise Cancelling"),
        NoiseMode::Adaptive => (Face::Adaptive, "Adaptive"),
    };
    Segment::new(face, label, mode)
}

/// A mode inside a sentence.
const fn words(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::Off => "Off",
        NoiseMode::Transparency => "Transparency",
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Adaptive => "Adaptive",
    }
}

/// Where the earbuds are, without saying which is which: the device does not.
fn worn([first, second]: [Placement; 2]) -> String {
    if first == second {
        format!("Both {}", place(first))
    } else {
        format!("One {}, one {}", place(first), place(second))
    }
}

const fn place(placement: Placement) -> &'static str {
    match placement {
        Placement::InEar => "in the ear",
        Placement::OutOfEar => "out of the ear",
        Placement::InCase => "in the case",
        Placement::NotConnected => "not connected",
    }
}

/// The ear detection reading; before the first report, [`EAR_NOT_YET`] in place of a value.
fn ear_detection(r: &AirpodsReadings) -> Reading<[Placement; 2]> {
    match &r.ear_detection {
        Reading::Error(ReadError::NotReadYet) => Reading::Unsupported {
            reason: EAR_NOT_YET.to_owned(),
        },
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
            r.ear_detection.clone()
        }
    }
}

/// dc-api's reasons start in lower case (`dcx` prints them after a colon) and say "the earbuds"; a
/// row's line starts in upper case and names headphones as such.
fn sentence<T: Clone>(s: &DeviceSnapshot, reading: &Reading<T>) -> Reading<T> {
    match reading {
        Reading::Unsupported { reason } => {
            let reason = if s.class == Some(DeviceClass::Headphones) {
                reason.replace("the earbuds", "the headphones")
            } else {
                reason.clone()
            };
            let mut rest = reason.chars();
            let first = rest.next().map(|c| c.to_uppercase().to_string());
            Reading::Unsupported {
                reason: format!("{}{}", first.unwrap_or_default(), rest.as_str()),
            }
        }
        Reading::Value { .. } | Reading::Error(_) => reading.clone(),
    }
}

#[cfg(test)]
mod tests;
