//! What `dcx` prints for Galaxy Buds readings: every value with its freshness, or a dash and the
//! reason it has none (rules A1, A2). Labels are stable so `watch` can print only what changed.

use dc_api::{
    AmbientCustom, ConversationTimeout, CycleSet, GalaxyCurve, GalaxyEq, GalaxyReadings,
    GalaxySetting, GalaxySwitch, NoiseControl, NoiseCycle, TouchAction, TouchHold, WearState,
    galaxy_switch_key,
};
use dc_core::{Freshness, Part, PartReading, Reading, WriteState};

use crate::render::{freshness, reading, switch, unrecognised, write_state};

/// The Galaxy lines of a status block, as (label, text).
pub(crate) fn lines(g: &GalaxyReadings) -> Vec<(String, String)> {
    let setting = |label: &str, text: String| (label.to_owned(), text);
    let switch_line =
        |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    let level = |r: &Reading<WriteState<u8>>| reading(r, |w| write_state(w, ToString::to_string));
    let mut lines = vec![
        setting("Wear", wear(&g.wear)),
        setting(
            "Noise control",
            reading(&g.noise_control, |w| write_state(w, |v| noise_control(*v))),
        ),
        setting("Ambient level", level(&g.ambient_level)),
        setting("Noise reduction level", level(&g.anc_level)),
        setting(
            "Noise control cycle",
            reading(&g.noise_cycle, |w| write_state(w, |v| noise_cycle(*v))),
        ),
        setting("Detect conversations", switch_line(&g.detect_conversations)),
        setting(
            "Conversation timeout",
            reading(&g.conversation_timeout, |w| {
                write_state(w, |v| conversation_timeout(*v))
            }),
        ),
        setting("Equalizer", reading(&g.eq, |w| write_state(w, |v| eq(*v)))),
        setting(
            "Stereo balance",
            reading(&g.stereo_balance, |w| {
                write_state(w, |v| format!("{v} of 32"))
            }),
        ),
        setting("Touch lock", switch_line(&g.touch_lock)),
        setting(
            "Touch and hold",
            reading(&g.touch_and_hold, |w| write_state(w, |v| touch_hold(*v))),
        ),
        setting("Sidetone", switch_line(&g.sidetone)),
        setting("Noise control with one earbud", switch_line(&g.one_earbud)),
        setting("Double tap volume", switch_line(&g.outside_double_tap)),
        setting(
            "Ambient customization",
            reading(&g.ambient_custom, |w| {
                write_state(w, |v| ambient_custom(*v))
            }),
        ),
        setting("Low latency", switch_line(&g.low_latency)),
    ];
    for (which, state) in &g.more.switches {
        lines.push((switch_label(*which), switch_line(state)));
    }
    if let Some(own) = &g.more.curve {
        let text = reading(own, |w| write_state(w, |v| curve(*v)));
        lines.push(setting("Own equalizer curve", text));
    }
    lines
}

/// The label of a setting of the newer models: the words of its key.
fn switch_label(which: GalaxySwitch) -> String {
    let words = galaxy_switch_key(which).replace('_', " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The nine gains, "+3, 0, -2, ...", lowest band first.
fn curve(own: GalaxyCurve) -> String {
    let gains = own.0.iter().map(|gain| match gain {
        1.. => format!("+{gain}"),
        ..=0 => gain.to_string(),
    });
    gains.collect::<Vec<_>>().join(", ")
}

/// The last value the device confirmed for the setting asked for, as `dcx set` words it, with its
/// freshness, or why the reading has none.
pub(crate) fn confirmed_value(
    g: &GalaxyReadings,
    setting: GalaxySetting,
) -> Result<(String, Freshness), String> {
    use crate::confirmed;
    match setting {
        GalaxySetting::NoiseControl(_) => confirmed(&g.noise_control, |v| noise_control(*v)),
        GalaxySetting::AmbientLevel(_) => confirmed(&g.ambient_level, u8::to_string),
        GalaxySetting::AncLevel(_) => confirmed(&g.anc_level, u8::to_string),
        GalaxySetting::NoiseCycle(_) => confirmed(&g.noise_cycle, |v| noise_cycle(*v)),
        GalaxySetting::DetectConversations(_) => confirmed(&g.detect_conversations, |v| switch(*v)),
        GalaxySetting::ConversationTimeout(_) => {
            confirmed(&g.conversation_timeout, |v| conversation_timeout(*v))
        }
        GalaxySetting::Eq(_) => confirmed(&g.eq, |v| eq(*v)),
        GalaxySetting::StereoBalance(_) => confirmed(&g.stereo_balance, |v| format!("{v} of 32")),
        GalaxySetting::TouchLock(_) => confirmed(&g.touch_lock, |v| switch(*v)),
        GalaxySetting::TouchAndHold { .. } => confirmed(&g.touch_and_hold, |v| touch_hold(*v)),
        GalaxySetting::Sidetone(_) => confirmed(&g.sidetone, |v| switch(*v)),
        GalaxySetting::OneEarbud(_) => confirmed(&g.one_earbud, |v| switch(*v)),
        GalaxySetting::OutsideDoubleTap(_) => confirmed(&g.outside_double_tap, |v| switch(*v)),
        GalaxySetting::AmbientCustom(_) => confirmed(&g.ambient_custom, |v| ambient_custom(*v)),
        GalaxySetting::LowLatency(_) => confirmed(&g.low_latency, |v| switch(*v)),
        GalaxySetting::Switch(which, _) => match g.more.switches.get(&which) {
            Some(state) => confirmed(state, |v| switch(*v)),
            None => Err(NOT_ON_MODEL.to_owned()),
        },
        GalaxySetting::Curve(_) => match &g.more.curve {
            Some(own) => confirmed(own, |v| curve(*v)),
            None => Err(NOT_ON_MODEL.to_owned()),
        },
        GalaxySetting::Find(_) => Err(FIND_NO_READING.to_owned()),
    }
}

/// Why there is no value of a setting the model does not have.
const NOT_ON_MODEL: &str = "this model does not have the setting";

/// Why `dcx set` cannot show a value of find my earbuds after a stop that was not confirmed.
const FIND_NO_READING: &str =
    "the earbuds did not say that they stopped; if they still beep, run the stop again";

fn noise_control(m: NoiseControl) -> String {
    match m {
        NoiseControl::Off => "Off".to_owned(),
        NoiseControl::NoiseReduction => "Noise Cancelling".to_owned(),
        NoiseControl::Ambient => "Ambient Sound".to_owned(),
        NoiseControl::Adaptive => "Adaptive".to_owned(),
        NoiseControl::Unknown(raw) => unrecognised(raw),
    }
}

/// The modes of one earbud's cycle, "Off, Ambient Sound, Noise Cancelling" for those in it.
fn cycle_set(c: CycleSet) -> String {
    let modes: Vec<&str> = [
        (c.off, "Off"),
        (c.ambient, "Ambient Sound"),
        (c.anc, "Noise Cancelling"),
        (c.adaptive, "Adaptive"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    if modes.is_empty() {
        "none".to_owned()
    } else {
        modes.join(", ")
    }
}

fn noise_cycle(c: NoiseCycle) -> String {
    format!("Left {}; right {}", cycle_set(c.left), cycle_set(c.right))
}

fn conversation_timeout(t: ConversationTimeout) -> String {
    match t {
        ConversationTimeout::Seconds5 => "5 seconds".to_owned(),
        ConversationTimeout::Seconds10 => "10 seconds".to_owned(),
        ConversationTimeout::Seconds15 => "15 seconds".to_owned(),
        ConversationTimeout::Unknown(raw) => unrecognised(raw),
    }
}

fn eq(e: GalaxyEq) -> String {
    match e {
        GalaxyEq::Off => "Off (flat)".to_owned(),
        GalaxyEq::BassBoost => "Bass Boost".to_owned(),
        GalaxyEq::Soft => "Soft".to_owned(),
        GalaxyEq::Dynamic => "Dynamic".to_owned(),
        GalaxyEq::Clear => "Clear".to_owned(),
        GalaxyEq::TrebleBoost => "Treble Boost".to_owned(),
        GalaxyEq::Custom => "Own curve".to_owned(),
        GalaxyEq::Unknown(raw) => unrecognised(raw),
    }
}

fn touch_action(a: TouchAction) -> String {
    match a {
        TouchAction::VoiceAssistant => "voice assistant".to_owned(),
        TouchAction::NoiseControl => "noise control".to_owned(),
        TouchAction::Volume => "volume".to_owned(),
        TouchAction::SpotifySpotOn => "Spotify".to_owned(),
        TouchAction::OtherLeft | TouchAction::OtherRight => "other".to_owned(),
        TouchAction::Unknown(raw) => unrecognised(raw),
    }
}

fn touch_hold(t: TouchHold) -> String {
    format!(
        "Left {}, right {}",
        touch_action(t.left),
        touch_action(t.right)
    )
}

fn ambient_custom(a: AmbientCustom) -> String {
    format!(
        "{}, left {}, right {}, tone {}",
        switch(a.enabled),
        a.left,
        a.right,
        a.tone
    )
}

fn wear_state(w: WearState) -> String {
    match w {
        WearState::Disconnected => "not connected".to_owned(),
        WearState::Wearing => "in ear".to_owned(),
        WearState::Idle => "out of the case, not worn".to_owned(),
        WearState::Case => "in case".to_owned(),
        WearState::ClosedCase => "in closed case".to_owned(),
        // The 2019 Buds send one code for an earbud that is not worn: not known to be in the ear
        // and not known to be in the case.
        WearState::Unknown(0) => "not worn (not known whether in the case)".to_owned(),
        WearState::Unknown(raw) => unrecognised(raw),
    }
}

/// Why an earbud has no wear reading, or `None` if it has one.
fn missing(r: &Reading<WearState>) -> Option<String> {
    match r {
        Reading::Value { .. } => None,
        Reading::Unsupported { reason } => Some(reason.clone()),
        Reading::Error(e) => Some(e.to_string()),
    }
}

/// "Left in ear, right in case  read 12:00:00" when both earbuds were read together; otherwise
/// each earbud with its own freshness or reason (one reason when both have the same).
fn wear(parts: &[PartReading<WearState>]) -> String {
    let side = |part: Part| parts.iter().find(|p| p.part == part).map(|p| &p.reading);
    let (Some(left), Some(right)) = (side(Part::Left), side(Part::Right)) else {
        return "—  not read yet".to_owned();
    };
    if let (
        Reading::Value {
            value: l,
            freshness: l_at,
        },
        Reading::Value {
            value: r,
            freshness: r_at,
        },
    ) = (left, right)
        && l_at == r_at
    {
        return format!(
            "Left {}, right {}  {}",
            wear_state(*l),
            wear_state(*r),
            freshness(*l_at)
        );
    }
    if let (Some(l), Some(r)) = (missing(left), missing(right))
        && l == r
    {
        return format!("—  {l}");
    }
    let one = |name: &str, r: &Reading<WearState>| match r {
        Reading::Value {
            value,
            freshness: f,
        } => {
            format!("{name} {}  {}", wear_state(*value), freshness(*f))
        }
        Reading::Unsupported { .. } | Reading::Error(_) => {
            format!("{name}: —  {}", missing(r).unwrap_or_default())
        }
    };
    format!("{}; {}", one("Left", left), one("Right", right))
}
