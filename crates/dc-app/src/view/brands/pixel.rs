//! The settings of Pixel Buds devices on their device page (gap G134): noise control, sound, the
//! five-band equalizer with its presets and the bands the buds last saved, controls and multipoint.
//!
//! What a page has comes from what the buds report, and what can be changed from
//! `dc_api::pixel::refusal`, which knows the models; no model is named here. Adaptive is a segment
//! only where the buds have shown it, a setting they refuse to report is a dash with their answer,
//! and one that is never changed is a value with the reason.

use dc_api::pixel::{
    AncState, EqBands, GestureLoop, HoldAction, NOT_CONFIRMED, NoiseMode, PixelEqPreset,
    PixelReadings, PixelSetting, PixelSide, PixelSwitch, preset_of, refusal, with_gain,
};
use dc_api::{ApiError, DeviceSnapshot, Setting};
use dc_core::{Reading, WriteState};

use crate::view::device::link_is_connected;
use crate::view::kit::{Face, Field, Kit, Page, Range, Segment, on_off, sentence};
use crate::view::skeleton::reading_in_flight;
use crate::view::time::Now;
use crate::writes::Writes;

#[cfg(test)]
mod tests;

/// The noise control group's title and its row's.
const NOISE: &str = "Noise control";
/// The preset row.
const PRESET_ROW: &str = "EQ preset";
/// The last saved bands' row.
const SAVED_ROW: &str = "Last saved equalizer";
/// The bands, lowest first.
const BANDS: [&str; 5] = ["Low bass", "Bass", "Mid", "Treble", "Upper treble"];
/// A band's range in tenths of a decibel, one whole decibel a step: the buds report tenths that
/// the phone's app set, and this app sets whole decibels.
const GAINS: Range = Range::new(-60, 60).step(10);

/// The presets with bands of their own.
const PRESETS: [PixelEqPreset; 6] = [
    PixelEqPreset::Default,
    PixelEqPreset::BassBoost,
    PixelEqPreset::BassReducer,
    PixelEqPreset::Balanced,
    PixelEqPreset::VocalBoost,
    PixelEqPreset::Clarity,
];

/// The balance, from only the left bud to only the right one. Five a step: the kit's slider has
/// room for 128 stops, and a balance between two is still shown as it is.
const BALANCE: Range = Range::new(-100, 100).step(5);

/// Under multipoint: what turning it off does, and what off means (the Nothing page's words).
const MULTIPOINT_ON: &str = "Turning it off disconnects the other device.";
const MULTIPOINT_OFF: &str = "The earbuds keep one connection at a time.";
/// The press-and-hold modes: one row where they are only shown, a group of switches where they
/// can be changed.
const HOLD_MODES: &str = "Press-and-hold modes";
/// Under the switches of the press-and-hold modes.
const HOLD_MODES_NOTE: &str =
    "Press and hold, when set to Noise control, steps through the modes that are on.";
/// On a mode whose change would leave fewer modes than dc-api takes.
const TWO_MODES: &str = "At least two modes must stay on.";
/// Under Adaptive: dc-api offers it as a mode only while it is in this list or is the mode in use.
const ADAPTIVE_HOLD: &str =
    "When this is off, Noise control offers Adaptive only while it is in use.";

/// The page's footnote where most settings are only shown for lack of proof, in place of the reason
/// on every row.
const ONLY_SHOWN: &str = "Device Center only shows the settings without a control on this model. \
    Change them in the Pixel Buds app.";

/// The settings of `s`, or `None` for a device that is not a Pixel Buds.
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let buds = Buds {
        s,
        p: s.pixel.as_ref()?,
        now,
        said_once: false,
    };
    if buds.mostly_not_confirmed() {
        let page = settings(
            &Buds {
                said_once: true,
                ..buds
            },
            writes,
        );
        // Old values and a lost link have a footnote of their own: the rows keep the reason then.
        if matches!(&page, Page::Groups { footnote: Some(note), .. } if note == ONLY_SHOWN) {
            return Some(page);
        }
    }
    Some(settings(&buds, writes))
}

fn settings(buds: &Buds<'_>, writes: &Writes) -> Page {
    let p = buds.p;
    let mut k = Kit::new(buds.s, writes, buds.now);
    if buds.said_once {
        k.footnote(ONLY_SHOWN);
    }
    buds.noise(&mut k);
    k.group("Sound");
    k.switch("Volume EQ", row(&p.volume_eq), |on| {
        Setting::Pixel(PixelSetting::VolumeEq(on))
    });
    let rest = buds.rest_not_read();
    if rest.is_none() {
        buds.sound(&mut k);
    }
    buds.equalizer_group(&mut k);
    k.group("Controls");
    if rest.is_none() {
        buds.controls(&mut k);
    }
    if buds.hold_modes_change() {
        buds.hold_modes_switches(&mut k);
    } else {
        buds.hold_modes_shown(&mut k);
    }
    if rest.is_none() {
        let on = p.multipoint.value().map(|state| *state.shown());
        k.group("Connection");
        buds.switch(
            &mut k,
            PixelSwitch::Multipoint,
            Some(if on == Some(false) {
                MULTIPOINT_OFF
            } else {
                MULTIPOINT_ON
            }),
        );
    }
    if let Some(why) = rest {
        k.group("Other settings");
        k.reason(why);
    }
    k.finish()
}

/// What the rows are built from.
#[derive(Clone, Copy)]
struct Buds<'a> {
    s: &'a DeviceSnapshot,
    p: &'a PixelReadings,
    now: &'a Now,
    /// The footnote says [`NOT_CONFIRMED`] for the rows.
    said_once: bool,
}

/// The reading as a row shows it. dc-api's raw number of a reply that did not decode is the length
/// of the reply, not a code of the buds.
fn row<T: Clone>(reading: &Reading<WriteState<T>>) -> Field<T> {
    Field::from(reading).codeless()
}

impl Buds<'_> {
    /// Why `setting` is never changed on these buds, in dc-api's words. What stands in the way
    /// only now (a value not read yet, a write that waits) is the kit's to say.
    fn never(&self, setting: PixelSetting) -> Option<&'static str> {
        if let Some(ApiError::NotSupported { reason }) = refusal(self.s, setting) {
            Some(reason)
        } else {
            None
        }
    }

    /// Whether the row of `setting` is a bare value, since the footnote has its reason.
    fn bare(&self, setting: PixelSetting) -> bool {
        self.said_once && self.never(setting) == Some(NOT_CONFIRMED)
    }

    /// Whether [`NOT_CONFIRMED`] is why most of the settings that differ between models are only
    /// shown.
    fn mostly_not_confirmed(&self) -> bool {
        let every_mode = GestureLoop {
            active: true,
            off: true,
            aware: true,
            adaptive: true,
        };
        let (not_confirmed, other): (Vec<_>, Vec<_>) = PixelSwitch::ALL
            .iter()
            .map(|switch| PixelSetting::Switch(*switch, true))
            .chain([
                PixelSetting::Balance(0),
                PixelSetting::HoldAction(PixelSide::Left, HoldAction::NoiseControl),
                PixelSetting::HoldAction(PixelSide::Right, HoldAction::NoiseControl),
                PixelSetting::HoldModes(every_mode),
            ])
            .partition(|setting| self.never(*setting) == Some(NOT_CONFIRMED));
        not_confirmed.len() > other.len()
    }

    /// The one reason none of the settings that differ between models was read, if there is one.
    fn rest_not_read(&self) -> Option<&str> {
        fn why<T>(reading: &Reading<T>) -> Option<&str> {
            match reading {
                Reading::Unsupported { reason } => Some(reason),
                Reading::Value { .. } | Reading::Error(_) => None,
            }
        }
        let first = why(&self.p.hold_actions)?;
        let same = why(&self.p.balance) == Some(first)
            && PixelSwitch::ALL
                .iter()
                .all(|switch| why(self.p.switch(*switch)) == Some(first));
        same.then_some(first)
    }

    fn switch(&self, k: &mut Kit<'_>, switch: PixelSwitch, sub: Option<&str>) {
        let (title, reading) = (switch_label(switch), self.p.switch(switch));
        if self.bare(PixelSetting::Switch(switch, true)) {
            k.value(title, row(reading), |on| on_off(*on));
            return;
        }
        let row = k.switch(title, row(reading), |on| {
            Setting::Pixel(PixelSetting::Switch(switch, on))
        });
        if let Some(sub) = sub {
            row.sub(sub);
        }
        row.read_only(self.never(PixelSetting::Switch(switch, true)));
    }

    fn sound(&self, k: &mut Kit<'_>) {
        let balance = &self.p.balance;
        if self.bare(PixelSetting::Balance(0)) {
            k.value("Balance", row(balance), |side| {
                balance_words(i32::from(*side))
            });
        } else {
            k.slider(
                "Balance",
                row(balance),
                BALANCE,
                |side| balance_words(*side),
                // Every stop is -100 to 100; dc-api refuses anything else.
                |side| Setting::Pixel(PixelSetting::Balance(i8::try_from(side).unwrap_or(i8::MAX))),
            )
            .read_only(self.never(PixelSetting::Balance(0)));
        }
        for (switch, sub) in [
            (PixelSwitch::Mono, Some("The same sound in both earbuds")),
            (
                PixelSwitch::ConversationDetection,
                Some("Pauses and lets sound in when you speak"),
            ),
            (PixelSwitch::CaseAlerts, None),
            (
                PixelSwitch::CaseReturnSound,
                Some("When an earbud goes back in the case"),
            ),
            (PixelSwitch::VolumeNotifications, None),
        ] {
            self.switch(k, switch, sub);
        }
    }

    fn controls(&self, k: &mut Kit<'_>) {
        self.switch(
            k,
            PixelSwitch::InEarDetection,
            Some("The earbuds pause music when one comes out"),
        );
        self.switch(k, PixelSwitch::TouchControls, None);
        self.hold_actions(k);
        self.switch(
            k,
            PixelSwitch::HeadGestures,
            Some("Nod or shake your head to answer"),
        );
    }

    /// What pressing and holding each bud does: one reading, a row per bud.
    fn hold_actions(&self, k: &mut Kit<'_>) {
        let both = &self.p.hold_actions;
        if both.value().is_none() && !reading_in_flight(self.s, &self.p.hold_actions, self.now) {
            k.value("Press and hold", row(both), |_| String::new());
            return;
        }
        for (title, side) in [
            ("Press and hold, left", PixelSide::Left),
            ("Press and hold, right", PixelSide::Right),
        ] {
            let set = |action| PixelSetting::HoldAction(side, action);
            let bud = row(both).map(|both| match side {
                PixelSide::Left => both.left,
                PixelSide::Right => both.right,
            });
            if self.bare(set(HoldAction::NoiseControl)) {
                k.value(title, bud, |action| action_words(*action));
                continue;
            }
            k.choice(
                title,
                bud,
                &[
                    ("Noise control", HoldAction::NoiseControl),
                    ("Voice assistant", HoldAction::VoiceAssistant),
                ],
                |action| action_words(*action),
                |action| Setting::Pixel(set(action)),
            )
            .read_only(self.never(set(HoldAction::NoiseControl)));
        }
    }

    /// Whether the modes press and hold goes through have switches: they were read, and dc-api
    /// changes them on these buds.
    fn hold_modes_change(&self) -> bool {
        self.p.hold_modes.value().is_some_and(|state| {
            self.never(PixelSetting::HoldModes(*state.shown()))
                .is_none()
        })
    }

    /// The modes press and hold goes through, only shown.
    fn hold_modes_shown(&self, k: &mut Kit<'_>) {
        let modes = &self.p.hold_modes;
        let why = modes.value().and_then(|state| {
            let same = PixelSetting::HoldModes(*state.shown());
            self.never(same).filter(|_| !self.bare(same))
        });
        k.value(HOLD_MODES, row(modes), |modes| modes_words(*modes))
            .read_only(why);
    }

    /// The modes press and hold goes through, one switch each. The buds take the whole set, so a
    /// switch sends the set they last confirmed with its one mode changed; a set dc-api refuses for
    /// having too few modes is not offered, and the row says why.
    fn hold_modes_switches(&self, k: &mut Kit<'_>) {
        let Some(held) = self.p.hold_modes.value().map(|state| *state.shown()) else {
            return;
        };
        k.group(HOLD_MODES);
        for mode in HoldMode::ALL {
            let to = |on| PixelSetting::HoldModes(mode.set(held, on));
            let too_few = matches!(
                refusal(self.s, to(!mode.is_on(held))),
                Some(ApiError::InvalidValue { .. })
            );
            let row = k.switch(
                mode.title(),
                row(&self.p.hold_modes).map(|modes| mode.is_on(modes)),
                |on| Setting::Pixel(to(on)),
            );
            if mode == HoldMode::Adaptive {
                row.sub(ADAPTIVE_HOLD);
            }
            row.locked(too_few.then_some(TWO_MODES));
        }
        k.group_note(HOLD_MODES_NOTE);
    }

    fn noise(&self, k: &mut Kit<'_>) {
        let p = self.p;
        let mode = |face, label, mode| Segment::new(face, label, AncState::Known(mode));
        let mut segments = vec![
            mode(Face::Off, "Off", NoiseMode::Off),
            mode(Face::Transparency, "Transparency", NoiseMode::Transparency),
            mode(
                Face::NoiseCancelling,
                "Noise Cancelling",
                NoiseMode::NoiseCancelling,
            ),
        ];
        let adaptive = p
            .noise_modes
            .value()
            .is_some_and(|modes| modes.contains(&NoiseMode::Adaptive));
        if adaptive {
            segments.push(mode(Face::Adaptive, "Adaptive", NoiseMode::Adaptive));
        }
        k.group(NOISE);
        k.modes(
            NOISE,
            row(&p.noise_control),
            &segments,
            |state| noise_words(*state),
            |state| Setting::Pixel(PixelSetting::NoiseControl(asked_mode(state))),
        );
        if link_is_connected(self.s)
            && p.noise_control.value().is_some()
            && let Some(note) = no_adaptive(self.s, p)
        {
            k.group_note(note);
        }
    }

    fn equalizer_group(&self, k: &mut Kit<'_>) {
        let p = self.p;
        k.group("Equalizer");
        let eq = &p.eq;
        if eq.value().is_some() || reading_in_flight(self.s, &p.eq, self.now) {
            equalizer(k, p, eq);
        } else {
            // One reading is behind the preset and the bands: why it has no value is said once.
            k.value("Equalizer", row(eq), |b| bands_words(*b));
        }
        k.value(
            SAVED_ROW,
            Field::reported(&p.last_saved_eq).codeless(),
            |b| saved_words(*b),
        );
    }
}

/// A mode press and hold can go through, in the strip's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HoldMode {
    Off,
    Transparency,
    NoiseCancelling,
    Adaptive,
}

impl HoldMode {
    const ALL: [Self; 4] = [
        Self::Off,
        Self::Transparency,
        Self::NoiseCancelling,
        Self::Adaptive,
    ];

    /// The switch's title. A switch named "Off" that is on would say two things.
    fn title(self) -> &'static str {
        match self {
            Self::Off => "Noise control off",
            Self::Transparency => "Transparency",
            Self::NoiseCancelling => "Noise cancelling",
            Self::Adaptive => "Adaptive",
        }
    }

    fn is_on(self, modes: GestureLoop) -> bool {
        match self {
            Self::Off => modes.off,
            Self::Transparency => modes.aware,
            Self::NoiseCancelling => modes.active,
            Self::Adaptive => modes.adaptive,
        }
    }

    fn set(self, mut modes: GestureLoop, on: bool) -> GestureLoop {
        match self {
            Self::Off => modes.off = on,
            Self::Transparency => modes.aware = on,
            Self::NoiseCancelling => modes.active = on,
            Self::Adaptive => modes.adaptive = on,
        }
        modes
    }
}

fn switch_label(switch: PixelSwitch) -> &'static str {
    match switch {
        PixelSwitch::InEarDetection => "In-ear detection",
        PixelSwitch::TouchControls => "Touch controls",
        PixelSwitch::Multipoint => "Multipoint",
        PixelSwitch::Mono => "Mono audio",
        PixelSwitch::VolumeNotifications => "Volume notifications",
        PixelSwitch::ConversationDetection => "Conversation detection",
        PixelSwitch::CaseAlerts => "Case alerts",
        PixelSwitch::CaseReturnSound => "Case return sound",
        PixelSwitch::HeadGestures => "Head gestures",
    }
}

fn action_words(action: HoldAction) -> String {
    match action {
        HoldAction::NoiseControl => "Noise control".to_owned(),
        HoldAction::VoiceAssistant => "Voice assistant".to_owned(),
        HoldAction::Unknown(raw) => format!("unrecognised value (0x{raw:02X})"),
    }
}

/// "Middle", "30 to the left", "30 to the right", as `dcx` words it.
fn balance_words(side: i32) -> String {
    let amount = side.unsigned_abs();
    match side.signum() {
        -1 => format!("{amount} to the left"),
        1 => format!("{amount} to the right"),
        _ => "Middle".to_owned(),
    }
}

/// The modes in the strip's order.
fn modes_words(modes: GestureLoop) -> String {
    let on: Vec<String> = [
        (modes.off, NoiseMode::Off),
        (modes.aware, NoiseMode::Transparency),
        (modes.active, NoiseMode::NoiseCancelling),
        (modes.adaptive, NoiseMode::Adaptive),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, mode)| noise_words(AncState::Known(mode)))
    .collect();
    if on.is_empty() {
        "None".to_owned()
    } else {
        on.join(", ")
    }
}

/// The mode a segment stands for. Every segment is a known one; Off is never sent for another
/// state because no segment holds one.
fn asked_mode(state: AncState) -> NoiseMode {
    match state {
        AncState::Known(mode) => mode,
        AncState::Unavailable | AncState::Unknown(_) => NoiseMode::Off,
    }
}

/// Why there is no Adaptive segment: dc-api's reason where the buds reported their modes.
fn no_adaptive(s: &DeviceSnapshot, p: &PixelReadings) -> Option<String> {
    let modes = p.noise_modes.value();
    if modes.is_some_and(|modes| modes.contains(&NoiseMode::Adaptive)) {
        return None;
    }
    let refusal = refusal(s, PixelSetting::NoiseControl(NoiseMode::Adaptive))?;
    Some(match (modes, refusal) {
        (Some(_), ApiError::NotSupported { reason }) => sentence(reason),
        (Some(_) | None, _) => {
            "Adaptive is offered once the buds report their noise control modes.".to_owned()
        }
    })
}

fn noise_words(state: AncState) -> String {
    match state {
        AncState::Known(NoiseMode::Off) => "Off".to_owned(),
        AncState::Known(NoiseMode::Transparency) => "Transparency".to_owned(),
        AncState::Known(NoiseMode::NoiseCancelling) => "Noise cancelling".to_owned(),
        AncState::Known(NoiseMode::Adaptive) => "Adaptive".to_owned(),
        AncState::Unavailable => "not available right now".to_owned(),
        AncState::Unknown(raw) => format!("unrecognised value (0x{raw:02X})"),
    }
}

/// The preset chips and one slider per band: one reading, and one write behind them. A write
/// speaks on one row only: its band's when it moves one band, else the preset's.
fn equalizer(k: &mut Kit<'_>, p: &PixelReadings, eq: &Reading<WriteState<EqBands>>) {
    let name = |bands: EqBands| preset_of(bands, &p.last_saved_eq).ok();
    let write = eq.value().and_then(asked);
    let moved = write.and_then(|(want, held)| moved_band(want, held));
    let by_band = moved.is_some() && write.is_some_and(|(want, _)| !is_preset(name(want)));

    let mut options: Vec<(&str, Option<PixelEqPreset>)> = PRESETS
        .iter()
        .map(|preset| (preset_label(*preset), Some(*preset)))
        .collect();
    // Last saved bands that are a preset's are that preset's chip already.
    if let Some(saved) = p.last_saved_eq.value()
        && name(*saved) == Some(PixelEqPreset::LastSaved)
    {
        let last = PixelEqPreset::LastSaved;
        options.push((preset_label(last), Some(last)));
    }
    let held = eq.value().map(|state| *state.shown());
    k.choice(
        PRESET_ROW,
        Field::from(eq).map(|bands| match held {
            Some(held) if by_band => name(held),
            Some(_) | None => name(bands),
        }),
        &options,
        |preset| preset_words(*preset),
        |preset| {
            Setting::Pixel(match (preset, write) {
                (Some(PixelEqPreset::Custom) | None, Some((want, _))) => {
                    PixelSetting::EqBands(want)
                }
                (preset, _) => PixelSetting::EqPreset(preset.unwrap_or(PixelEqPreset::Custom)),
            })
        },
    );
    for (index, title) in BANDS.into_iter().enumerate() {
        k.slider(
            title,
            Field::from(eq).map(|bands| match held {
                Some(held) if !by_band => tenths(held, index),
                Some(_) | None => tenths(bands, index),
            }),
            GAINS,
            |gain| gain_words(*gain),
            |gain| Setting::Pixel(band_setting(held, index, gain)),
        );
    }
}

/// The bands a write asks for, with those the buds hold, while it waits or was not confirmed.
fn asked(state: &WriteState<EqBands>) -> Option<(EqBands, EqBands)> {
    match state {
        WriteState::Confirmed(_) => None,
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        }
        | WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => Some((*requested, *last_confirmed)),
    }
}

/// The one band two equalizers differ in, if it is just one, and one a slider can set.
fn moved_band(want: EqBands, held: EqBands) -> Option<usize> {
    let mut differ = want
        .bits()
        .into_iter()
        .zip(held.bits())
        .enumerate()
        .filter(|(_, (want, held))| want != held);
    let (index, _) = differ.next()?;
    let whole = tenths(want, index) % 10 == 0;
    (differ.next().is_none() && whole).then_some(index)
}

fn is_preset(name: Option<PixelEqPreset>) -> bool {
    name.is_some_and(|preset| preset != PixelEqPreset::Custom)
}

fn tenths(bands: EqBands, index: usize) -> i32 {
    bands.tenths().get(index).copied().map_or(0, i32::from)
}

/// Band `index` at `gain` tenths, which every stop of [`GAINS`] has as whole decibels; the others
/// as the buds hold them. Without held bands no slider is drawn, and dc-api refuses Custom.
fn band_setting(held: Option<EqBands>, index: usize, gain: i32) -> PixelSetting {
    held.zip(i8::try_from(gain / 10).ok())
        .and_then(|(held, whole)| with_gain(held, index, whole))
        .map_or(
            PixelSetting::EqPreset(PixelEqPreset::Custom),
            PixelSetting::EqBands,
        )
}

fn preset_label(preset: PixelEqPreset) -> &'static str {
    match preset {
        PixelEqPreset::Default => "Default",
        PixelEqPreset::BassBoost => "Bass boost",
        PixelEqPreset::BassReducer => "Bass reducer",
        PixelEqPreset::Balanced => "Balanced",
        PixelEqPreset::VocalBoost => "Vocal boost",
        PixelEqPreset::Clarity => "Clarity",
        PixelEqPreset::LastSaved => "Last saved",
        PixelEqPreset::Custom => "Custom",
    }
}

/// A preset inside a sentence. `None`: the last saved bands were not reported, so whether these
/// are those is not known.
fn preset_words(preset: Option<PixelEqPreset>) -> String {
    match preset {
        Some(preset) => preset_label(preset).to_owned(),
        None => "custom or last saved bands".to_owned(),
    }
}

/// "+5", "-0.3", "0".
fn signed_tenths(tenths: i32) -> String {
    let sign = match tenths.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let size = tenths.unsigned_abs();
    match size % 10 {
        0 => format!("{sign}{}", size / 10),
        tenth => format!("{sign}{}.{tenth}", size / 10),
    }
}

fn gain_words(tenths: i32) -> String {
    format!("{} dB", signed_tenths(tenths))
}

/// "+5 +0.3 0 0 -2 dB", as `dcx` words it.
fn bands_words(bands: EqBands) -> String {
    let gains = bands.tenths().map(|t| signed_tenths(i32::from(t)));
    format!("{} dB", gains.join(" "))
}

/// The bands, with the preset they are, if any.
fn saved_words(bands: EqBands) -> String {
    let none = Reading::Unsupported {
        reason: String::new(),
    };
    match preset_of(bands, &none) {
        Ok(preset) if preset != PixelEqPreset::Custom => {
            format!("{} ({})", preset_label(preset), bands_words(bands))
        }
        Ok(_) | Err(_) => bands_words(bands),
    }
}
