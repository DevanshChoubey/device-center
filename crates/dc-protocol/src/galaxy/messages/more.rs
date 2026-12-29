// derived-doc: Samsung's own apps as two public readings give them, facts only, no code: Omega-Destroyer/PairFree (GPL-3.0)
// 67877f47ebce79ce2893799384f36ee48eb0e36e, `docs/samsung/PROTOCOL.md` sections 7, 12 and 13 and `data/samsung/devices.json`
// (`samsung_app`); shu-vro/openbuds (GPL-3.0) db6d2ca3c7af44f338b02e59b01de439dbe02b14, `re/vendors/samsung/PROTOCOL.md`
// sections 4 and 5 (the Buds3 Pro app, `paranmgr`). Read 2026-12-28. Three projects that tried a real pair, read 2026-12-29:
// memoliertorerr/MacBuds f0df28ad8eee02c4594a80fe1f6bc12c1fec6a29 (Buds2), furkanisikay/BudsSwitch
// 4e6f679ef82f657dde0de072bab57f4639e6a72d (Buds2 Pro), Mr-L3gne/buds-studio a0ef0a265663c2ecdeba3f529a808fc1dc22f0b5 (Buds Core).

//! The settings of the newer models that only Samsung's own apps show: on/off switches, a switch for each touch gesture, the
//! long forms of the custom ambient sound and of touch and hold, and the own equalizer curve.
//!
//! Three of the messages carry several settings at once (`6A` the two voice settings, `82` the custom ambient sound with the
//! conversation boost, `90` every touch gesture). Such a frame is built from what the earbuds last reported, with the one
//! change in it ([`Beside`]); a byte that was never reported is a refusal ([`MessageError::NotRead`]), never a guess.
//!
//! A setting is offered on a model only when [`BASES`] has the message for it.

use serde::{Deserialize, Serialize};

use super::{AmbientCustom, ExtendedStatus, Field, MessageError, Request, TouchAndHold, id};
use crate::galaxy::models::{GalaxyModel, GalaxyModelId};
use crate::wire::{Basis, Source};

/// How many [`GalaxySwitch`]es there are.
const SWITCHES: usize = GalaxySwitch::ALL.len();
/// Bands of the own equalizer curve.
pub const CURVE_BANDS: usize = 9;
/// The highest gain of a band, up and down, in the app's own steps. What a step is in dB is not known.
pub const CURVE_LIMIT: i8 = 10;
/// The centre of each band in Hz (`PairFree`, section 6).
pub const CURVE_HZ: [u16; CURVE_BANDS] = [63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
/// The highest custom ambient volume of an earbud: 0 to 4 in `BudsLink` and `GalaxyBudsClient`; neither reading of Samsung's
/// apps gives the range.
const AMBIENT_MAX: u8 = 4;

/// An on/off setting of the newer models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GalaxySwitch {
    /// The earbuds pause the music when one is taken out (message 108).
    PauseMedia,
    /// A call moves to the earbuds when they go into the ears (message 110, where 0 is on).
    CallsInEar,
    /// Ambient sound comes on when the earbuds hear a siren (message 222).
    Siren,
    /// The volume follows the noise around (message 217).
    AdaptiveVolume,
    /// The sound is adjusted to how the earbuds sit (message 218).
    SoundFit,
    /// Voices are made clearer (message 106, first byte).
    VoiceBoost,
    /// Quiet and loud parts are brought closer together (message 106, second byte).
    EvenVolume,
    /// Voices in front are made louder in the custom ambient sound (message 130, fourth byte).
    ConversationBoost,
    /// One tap or pinch (message 144).
    SingleTap,
    /// Two taps or pinches.
    DoubleTap,
    /// Three taps or pinches.
    TripleTap,
    /// Touch or pinch and hold.
    TouchHold,
    /// Two taps or pinches during a call.
    DoubleTapCalls,
    /// Touch or pinch and hold during a call.
    TouchHoldCalls,
    /// A swipe on the stem, for the volume.
    Swipe,
    /// The other side is heard more clearly in a call (message 72).
    ClearCalls,
}

impl GalaxySwitch {
    /// Every one, in the order of the pages.
    pub const ALL: [Self; 16] = [
        Self::PauseMedia,
        Self::CallsInEar,
        Self::ClearCalls,
        Self::Siren,
        Self::AdaptiveVolume,
        Self::SoundFit,
        Self::VoiceBoost,
        Self::EvenVolume,
        Self::ConversationBoost,
        Self::SingleTap,
        Self::DoubleTap,
        Self::TripleTap,
        Self::TouchHold,
        Self::DoubleTapCalls,
        Self::TouchHoldCalls,
        Self::Swipe,
    ];

    /// The message that sets it.
    #[must_use]
    pub const fn message(self) -> u8 {
        match self {
            Self::PauseMedia => id::PAUSE_MEDIA,
            Self::CallsInEar => id::CALLS_IN_EAR,
            Self::ClearCalls => id::CLEAR_CALLS,
            Self::Siren => id::SIREN,
            Self::AdaptiveVolume => id::ADAPTIVE_VOLUME,
            Self::SoundFit => id::SOUND_FIT,
            Self::VoiceBoost | Self::EvenVolume => id::VOICE,
            Self::ConversationBoost => id::AMBIENT_CUSTOM,
            Self::SingleTap
            | Self::DoubleTap
            | Self::TripleTap
            | Self::TouchHold
            | Self::DoubleTapCalls
            | Self::TouchHoldCalls
            | Self::Swipe => id::TOUCH_LOCK,
        }
    }

    /// Its name inside a sentence.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::PauseMedia => "pause when an earbud is taken out",
            Self::CallsInEar => "calls in the earbuds when worn",
            Self::ClearCalls => "clearer calls",
            Self::Siren => "siren detection",
            Self::AdaptiveVolume => "adaptive volume",
            Self::SoundFit => "sound fitted to the ear",
            Self::VoiceBoost => "voice boost",
            Self::EvenVolume => "even volume",
            Self::ConversationBoost => "conversation boost",
            Self::SingleTap => "single tap",
            Self::DoubleTap => "double tap",
            Self::TripleTap => "triple tap",
            Self::TouchHold => "touch and hold gesture",
            Self::DoubleTapCalls => "double tap in calls",
            Self::TouchHoldCalls => "touch and hold in calls",
            Self::Swipe => "swipe",
        }
    }

    /// Whether the model has this setting and it may be changed on it.
    #[must_use]
    pub fn on_model(self, model: GalaxyModelId) -> bool {
        basis(model, self.message()).is_some() && place(model, self).is_some()
    }

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|s| *s == self)
            .unwrap_or_default()
    }
}

/// What the status says about each [`GalaxySwitch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches([Field<bool>; SWITCHES]);

impl Switches {
    /// Nothing is reported.
    pub(super) const NONE: Self = Self([Field::NotInLayout; SWITCHES]);

    /// What the status says about `switch`; [`Field::NotInLayout`] on a model without it.
    #[must_use]
    pub fn get(&self, switch: GalaxySwitch) -> Field<bool> {
        self.0
            .get(switch.index())
            .copied()
            .unwrap_or(Field::NotInLayout)
    }
}

/// Bytes of the state this app does not set but must send back as they are with a setting beside them. `None`: not reported.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kept {
    /// The style of the lights on the stems (Buds3 Pro).
    lights: Option<u8>,
    /// What a double pinch and hold does (Buds3 Pro).
    long_pinch: Option<u8>,
    /// The conversation boost of the custom ambient sound, on the models whose app only sends it back.
    boost: Option<u8>,
    /// The noise reduction of the custom ambient sound, on or off.
    amplify: Option<u8>,
    /// Its level.
    amplify_level: Option<u8>,
    /// The assistant of each side: the left one in the high four bits.
    assistants: Option<u8>,
}

/// What the earbuds last reported about the settings that travel together in one message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beside {
    switches: [Option<bool>; SWITCHES],
    /// Whether touch works at all (the reverse of the touch lock).
    touch_on: Option<bool>,
    custom: Option<AmbientCustom>,
    kept: Kept,
}

impl Beside {
    /// Nothing is known yet but the bytes kept.
    #[must_use]
    pub const fn new(touch_on: Option<bool>, custom: Option<AmbientCustom>, kept: Kept) -> Self {
        Self {
            switches: [None; SWITCHES],
            touch_on,
            custom,
            kept,
        }
    }

    /// With what the earbuds reported about `switch`.
    #[must_use]
    pub fn with(mut self, switch: GalaxySwitch, on: Option<bool>) -> Self {
        if let Some(slot) = self.switches.get_mut(switch.index()) {
            *slot = on;
        }
        self
    }

    /// Everything reported, all of it off: to ask whether a model takes a setting at all.
    #[must_use]
    pub const fn all_known() -> Self {
        Self {
            switches: [Some(false); SWITCHES],
            touch_on: Some(true),
            custom: Some(AmbientCustom {
                enabled: false,
                left: 0,
                right: 0,
                tone: 0,
            }),
            kept: Kept {
                lights: Some(1),
                long_pinch: Some(0),
                boost: Some(0),
                amplify: Some(0),
                amplify_level: Some(0),
                assistants: Some(0),
            },
        }
    }

    fn of(&self, switch: GalaxySwitch) -> Result<u8, MessageError> {
        self.switches
            .get(switch.index())
            .copied()
            .flatten()
            .map(u8::from)
            .ok_or(MessageError::NotRead {
                what: switch.name(),
            })
    }
}

/// A change that is sent together with what the earbuds last reported beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// One switch.
    Switch(GalaxySwitch, bool),
    /// Touch works at all (`true`), or is locked.
    TouchOn(bool),
    /// The custom ambient sound, in the six-byte form. Its tone is not sent: this form has none.
    AmbientCustom(AmbientCustom),
    /// The touch and hold options, in the four-byte form.
    Touch(TouchAndHold),
}

/// The own equalizer curve: a gain for each band of [`CURVE_HZ`], from minus [`CURVE_LIMIT`] to [`CURVE_LIMIT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalaxyCurve(pub [i8; CURVE_BANDS]);

impl GalaxyCurve {
    /// The payload of message 137: how many bands, then each gain.
    fn payload(self) -> Result<Vec<u8>, MessageError> {
        // nine bands: `CURVE_BANDS`
        let mut payload = vec![9];
        for gain in self.0 {
            if !(-CURVE_LIMIT..=CURVE_LIMIT).contains(&gain) {
                return Err(MessageError::OutOfRange {
                    what: "equalizer band",
                    raw: gain.cast_unsigned(),
                });
            }
            payload.push(gain.cast_unsigned());
        }
        Ok(payload)
    }

    /// The own curve in the reply to message 105: the preset count, the band count, the presets' curves, the own curve last.
    /// Whether the count includes the own curve is not the same in both readings, so both lengths are taken and no other.
    pub(super) fn from_reply(payload: &[u8]) -> Result<Self, MessageError> {
        let short = MessageError::TooShort {
            id: id::CURVES,
            len: payload.len(),
        };
        let (&[presets, bands], curves) = payload.split_first_chunk().ok_or(short)?;
        if usize::from(bands) != CURVE_BANDS {
            return Err(MessageError::OutOfRange {
                what: "equalizer band count",
                raw: bands,
            });
        }
        let (all, rest) = curves.as_chunks::<CURVE_BANDS>();
        let presets = usize::from(presets);
        let adds_up = all.len() == presets || all.len() == presets.saturating_add(1);
        let own = all.last().filter(|_| adds_up && rest.is_empty());
        let own = own.ok_or(short)?.map(u8::cast_signed);
        Self(own).payload().map(|_| Self(own))
    }
}

/// Whether the model has an own curve this app may set.
#[must_use]
pub fn has_curve(model: GalaxyModelId) -> bool {
    basis(model, id::CURVE).is_some()
}

/// The own curve goes out before it is chosen (`86 06`) on the Buds3 Pro, and after it on the Buds4 family, as each app does.
#[must_use]
pub fn curve_first(model: GalaxyModelId) -> bool {
    model == GalaxyModelId::Buds3Pro
}

/// Where a switch is in the state.
struct Place {
    at: usize,
    form: Form,
    /// The first revision that has it.
    since: u8,
}

#[derive(Clone, Copy)]
enum Form {
    /// 1 is on, 0 off.
    On,
    /// 0 is on, 1 off.
    Inverted,
    /// Any value but 0 is on.
    NotZero,
    /// This bit of the byte.
    Bit(u8),
}

/// The byte of `switch` in the state of `model`; `None` when it has none.
fn place(model: GalaxyModelId, switch: GalaxySwitch) -> Option<Place> {
    use GalaxyModelId as M;
    // MacBuds L526: on the Buds2 the gestures are there from revision 4, those for calls from 7.
    let from = |on_buds2| if model == M::Buds2 { on_buds2 } else { 0 };
    let since = |at, form, since| Some(Place { at, form, since });
    let at = |at, form| since(at, form, 0);
    // openbuds L154: on the Buds3 Pro behind the version of the voice commands, from revision 3
    let voice = |even: usize| {
        let pro = model == M::Buds3Pro;
        Some(Place {
            at: 57_usize
                .saturating_add(usize::from(pro))
                .saturating_add(even),
            form: Form::On,
            since: if pro { 3 } else { 0 },
        })
    };
    match switch {
        GalaxySwitch::CallsInEar => at(34, Form::Inverted),
        // PairFree L413: from revision 13
        GalaxySwitch::ClearCalls => since(44, Form::On, 13),
        GalaxySwitch::ConversationBoost if ambient_has_tone(model) => None,
        GalaxySwitch::ConversationBoost => at(36, Form::On),
        GalaxySwitch::PauseMedia => at(46, Form::On),
        GalaxySwitch::SoundFit => at(49, Form::NotZero),
        GalaxySwitch::AdaptiveVolume => at(50, Form::On),
        GalaxySwitch::Siren if model == M::Buds3Pro => at(53, Form::On),
        GalaxySwitch::Siren => at(52, Form::On),
        GalaxySwitch::VoiceBoost => voice(0),
        GalaxySwitch::EvenVolume => voice(1),
        GalaxySwitch::SingleTap => since(10, Form::Bit(3), from(4)),
        GalaxySwitch::DoubleTap => since(10, Form::Bit(2), from(4)),
        GalaxySwitch::TripleTap => since(10, Form::Bit(1), from(4)),
        GalaxySwitch::TouchHold => since(10, Form::Bit(0), from(4)),
        GalaxySwitch::DoubleTapCalls => since(10, Form::Bit(4), from(7)),
        GalaxySwitch::TouchHoldCalls => since(10, Form::Bit(5), from(7)),
        GalaxySwitch::Swipe if touch_form(model) == Some(TouchForm::Seven) => None,
        GalaxySwitch::Swipe => at(10, Form::Bit(6)),
    }
}

/// Bit 7 of byte 10: touch works.
const TOUCH_ON_BIT: u8 = 7;

const fn bit(byte: u8, bit: u8) -> bool {
    byte & (1 << bit) != 0
}

fn read(p: &[u8], place: &Place) -> Field<bool> {
    super::byte(p, place.at).and_then(|b| match place.form {
        Form::On => super::on_off(b),
        Form::Inverted => super::on_off(b).map(|off| !off),
        Form::NotZero => Field::Present(b != 0),
        Form::Bit(n) => Field::Present(bit(b, n)),
    })
}

/// Adds the settings of this module to `status`, the state `p` of `model`.
pub(super) fn fill(status: &mut ExtendedStatus, p: &[u8], model: &GalaxyModel) {
    for switch in GalaxySwitch::ALL {
        if !switch.on_model(model.id) {
            continue;
        }
        if let (Some(place), Some(slot)) = (
            place(model.id, switch),
            status.switches.0.get_mut(switch.index()),
        ) {
            *slot = super::since(status.revision, place.since, read(p, &place));
        }
    }
    if touch_form(model.id).is_some() {
        // before revision 4 the Buds2 have the lock alone, the other way round, in a message of one byte
        let since = if model.id == GalaxyModelId::Buds2 {
            4
        } else {
            0
        };
        status.touch_lock = super::since(
            status.revision,
            since,
            super::byte(p, 10).map(|b| !bit(b, TOUCH_ON_BIT)),
        );
    }
    let raw = |at: usize| p.get(at).copied();
    let assistants = match model.id {
        GalaxyModelId::Buds3Pro if matches!(status.revision, Field::Present(4..)) => raw(60),
        GalaxyModelId::Buds3 => raw(57),
        GalaxyModelId::Buds3Fe
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro
        | GalaxyModelId::T1 => raw(59),
        GalaxyModelId::Buds3Pro
        | GalaxyModelId::Buds
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsFe
        | GalaxyModelId::BudsCore => None,
    };
    let pro = model.id == GalaxyModelId::Buds3Pro;
    let ambient = basis(model.id, id::AMBIENT_CUSTOM).is_some();
    status.kept = Kept {
        lights: raw(51).filter(|_| pro),
        long_pinch: raw(52).filter(|_| pro),
        boost: raw(36).filter(|_| ambient),
        amplify: raw(40).filter(|_| ambient),
        amplify_level: raw(37).filter(|_| ambient),
        assistants,
    };
}

/// The forms of the touch message with one byte for each gesture.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TouchForm {
    /// Seven bytes, no swipe (Buds2, Buds2 Pro, Buds FE, Buds Core); five, without the calls, on Buds2 before revision 7.
    Seven,
    /// Ten bytes: the lights and the longer pinch last (Buds3 Pro).
    Lights,
    /// Ten bytes: `01 01` last (Buds4 family).
    Ones,
}

fn touch_form(model: GalaxyModelId) -> Option<TouchForm> {
    basis(model, id::TOUCH_LOCK)?;
    Some(match model {
        GalaxyModelId::Buds3Pro => TouchForm::Lights,
        GalaxyModelId::Buds4 | GalaxyModelId::Buds4Pro | GalaxyModelId::T1 => TouchForm::Ones,
        GalaxyModelId::Buds
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsFe
        | GalaxyModelId::BudsCore
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Fe => TouchForm::Seven,
    })
}

/// Whether the model has a switch for each touch gesture this app reads and sets, and with them the touch lock.
#[must_use]
pub fn gestures_known(model: GalaxyModelId) -> bool {
    touch_form(model).is_some()
}

/// Whether touch and hold has the four-byte form on the model.
fn long_touch(model: GalaxyModelId) -> bool {
    basis(model, id::TOUCH).is_some()
}

impl Request {
    /// The request in the form `model` takes, with what the earbuds reported `beside` it where the message carries more than
    /// one setting. Every other request is returned as it is.
    #[must_use]
    pub fn beside(self, model: &GalaxyModel, beside: Beside) -> Self {
        let change = match self {
            Request::SetTouchLock(locked) if touch_form(model.id).is_some() => {
                Change::TouchOn(!locked)
            }
            Request::SetAmbientCustom(custom) if basis(model.id, id::AMBIENT_CUSTOM).is_some() => {
                Change::AmbientCustom(custom)
            }
            // The Buds3 Pro before revision 4 has no assistant byte and takes two bytes.
            Request::SetTouch(touch)
                if long_touch(model.id)
                    && (model.id != GalaxyModelId::Buds3Pro
                        || beside.kept.assistants.is_some()) =>
            {
                Change::Touch(touch)
            }
            Request::SetBeside(change, _) => change,
            Request::ExtendedStatus
            | Request::ManagerInfo
            | Request::AllData
            | Request::SetNoiseControl(_)
            | Request::SetAmbientLevel(_)
            | Request::SetAncLevel(_)
            | Request::SetEq(_)
            | Request::SetTouchLock(_)
            | Request::SetTouch(_)
            | Request::SetNoiseCycle(_)
            | Request::SetDetectConversations(_)
            | Request::SetConversationTimeout(_)
            | Request::SetStereoBalance(_)
            | Request::SetSidetone(_)
            | Request::SetOneEarbud(_)
            | Request::SetOutsideDoubleTap(_)
            | Request::SetAmbientCustom(_)
            | Request::SetLowLatency(_)
            | Request::Find(_)
            | Request::SetCurve(_)
            | Request::Curves => return self,
        };
        Request::SetBeside(change, beside)
    }
}

/// The frame of a [`Request::SetBeside`].
pub(super) fn frame(
    model: &GalaxyModel,
    change: Change,
    beside: &Beside,
) -> Result<(u8, Vec<u8>), MessageError> {
    match change {
        Change::Switch(switch, on) => {
            if !switch.on_model(model.id) {
                return Err(MessageError::NotOnModel {
                    what: switch.name(),
                });
            }
            let beside = beside.with(switch, Some(on));
            let payload = match switch {
                GalaxySwitch::CallsInEar => vec![u8::from(!on)],
                GalaxySwitch::VoiceBoost | GalaxySwitch::EvenVolume => vec![
                    beside.of(GalaxySwitch::VoiceBoost)?,
                    beside.of(GalaxySwitch::EvenVolume)?,
                ],
                GalaxySwitch::ConversationBoost => {
                    ambient(model, &beside, beside.custom.ok_or(CUSTOM_NOT_READ)?)?
                }
                GalaxySwitch::SingleTap
                | GalaxySwitch::DoubleTap
                | GalaxySwitch::TripleTap
                | GalaxySwitch::TouchHold
                | GalaxySwitch::DoubleTapCalls
                | GalaxySwitch::TouchHoldCalls
                | GalaxySwitch::Swipe => touch(model.id, &beside)?,
                GalaxySwitch::PauseMedia
                | GalaxySwitch::Siren
                | GalaxySwitch::AdaptiveVolume
                | GalaxySwitch::ClearCalls
                | GalaxySwitch::SoundFit => vec![beside.of(switch)?],
            };
            Ok((switch.message(), payload))
        }
        Change::TouchOn(_) if model.id == GalaxyModelId::Buds3Pro => Err(MessageError::Unproven {
            what: "touch lock",
            reason: LOCK_DID_NOTHING,
        }),
        Change::TouchOn(on) => {
            let beside = Beside {
                touch_on: Some(on),
                ..*beside
            };
            Ok((id::TOUCH_LOCK, touch(model.id, &beside)?))
        }
        Change::AmbientCustom(custom) => {
            super::needs(
                basis(model.id, id::AMBIENT_CUSTOM).is_some(),
                "custom ambient sound",
            )?;
            Ok((id::AMBIENT_CUSTOM, ambient(model, beside, custom)?))
        }
        Change::Touch(options) => {
            super::needs(long_touch(model.id), "touch and hold options")?;
            Ok((id::TOUCH, touch_and_hold(model, options, &beside.kept)?))
        }
    }
}

// observed: ZASAonSK/Pinna 9c74af42c2f18a7dfed2fd22686e8a5dc97fe629, `docs/PROTOCOL.md` L75-L81, firmware R630XXU0AZG2, over
// Bluetooth LE. The single gestures did work.
/// Why the touch lock of the Buds3 Pro is only shown.
const LOCK_DID_NOTHING: &str = "locking all touch at once did nothing on a real pair of this model; the gestures \
    can be turned off one by one";

const CUSTOM_NOT_READ: MessageError = MessageError::NotRead {
    what: "custom ambient sound",
};

/// Whether the fourth byte of the custom ambient sound is its tone (Buds Core) and not the conversation boost.
#[must_use]
pub fn ambient_has_tone(model: GalaxyModelId) -> bool {
    match model {
        GalaxyModelId::Buds3Pro | GalaxyModelId::Buds4Pro => false,
        GalaxyModelId::Buds
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsFe
        | GalaxyModelId::BudsCore
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::Buds4
        | GalaxyModelId::T1 => true,
    }
}

/// `[on, left, right, tone, conversation boost, noise reduction level]` on the Buds Core, else `[on, left, right,
/// conversation boost, noise reduction, its level]`. What is not the change goes back as the earbuds reported it: a real Buds2
/// Pro that got four bytes filled in the other two by itself (`BudsSwitch`, L142-L145).
fn ambient(
    model: &GalaxyModel,
    beside: &Beside,
    custom: AmbientCustom,
) -> Result<Vec<u8>, MessageError> {
    let max = model.caps.ambient_customize_volume.min(AMBIENT_MAX);
    let level = beside.kept.amplify_level.ok_or(CUSTOM_NOT_READ)?;
    let mut payload = vec![
        u8::from(custom.enabled),
        super::within("custom ambient left volume", custom.left, max)?,
        super::within("custom ambient right volume", custom.right, max)?,
    ];
    payload.extend(if ambient_has_tone(model.id) {
        [
            super::within("custom ambient tone", custom.tone, super::TONE_MAX)?,
            beside.kept.boost.ok_or(CUSTOM_NOT_READ)?,
            level,
        ]
    } else {
        [
            beside.of(GalaxySwitch::ConversationBoost)?,
            beside.kept.amplify.ok_or(CUSTOM_NOT_READ)?,
            level,
        ]
    });
    Ok(payload)
}

/// Touch at all, single, double, triple, hold, double and hold in calls, swipe, then the two bytes of the model's form.
fn touch(model: GalaxyModelId, beside: &Beside) -> Result<Vec<u8>, MessageError> {
    const WHAT: &str = "touch controls";
    let form = touch_form(model).ok_or(MessageError::NotOnModel { what: WHAT })?;
    let not_read = MessageError::NotRead { what: WHAT };
    let mut payload = vec![u8::from(beside.touch_on.ok_or(not_read)?)];
    for gesture in [
        GalaxySwitch::SingleTap,
        GalaxySwitch::DoubleTap,
        GalaxySwitch::TripleTap,
        GalaxySwitch::TouchHold,
    ] {
        payload.push(beside.of(gesture)?);
    }
    let calls = [GalaxySwitch::DoubleTapCalls, GalaxySwitch::TouchHoldCalls];
    let without_calls =
        model == GalaxyModelId::Buds2 && calls.into_iter().all(|g| beside.of(g).is_err());
    if without_calls {
        return Ok(payload);
    }
    for gesture in calls {
        payload.push(beside.of(gesture)?);
    }
    match form {
        TouchForm::Seven => {}
        TouchForm::Lights => payload.extend([
            beside.of(GalaxySwitch::Swipe)?,
            beside.kept.lights.ok_or(not_read)?,
            beside.kept.long_pinch.ok_or(not_read)?,
        ]),
        TouchForm::Ones => payload.extend([beside.of(GalaxySwitch::Swipe)?, 1, 1]),
    }
    Ok(payload)
}

/// The option of a side whose touch and hold is the digital assistant (Buds4 family).
const DIGITAL_ASSISTANT: u8 = 3;

/// The left and right option, then the assistant of each side as the earbuds reported it. On the Buds4 family it is 0 on a side
/// whose option is another one.
fn touch_and_hold(
    model: &GalaxyModel,
    options: TouchAndHold,
    kept: &Kept,
) -> Result<Vec<u8>, MessageError> {
    let assistants = kept.assistants.ok_or(MessageError::NotRead {
        what: "touch and hold",
    })?;
    let family = matches!(
        model.id,
        GalaxyModelId::Buds4 | GalaxyModelId::Buds4Pro | GalaxyModelId::T1
    );
    let of = |option: u8, assistant: u8| {
        if family && option != DIGITAL_ASSISTANT {
            0
        } else {
            assistant
        }
    };
    Ok(vec![
        super::send_gate::touch_option(model, options.left)?,
        super::send_gate::touch_option(model, options.right)?,
        of(options.left, assistants >> 4),
        of(options.right, assistants & 0x0F),
    ])
}

/// The payload of the own curve on a model that has one.
pub(super) fn curve(model: &GalaxyModel, curve: GalaxyCurve) -> Result<Vec<u8>, MessageError> {
    super::needs(has_curve(model.id), "own equalizer curve")?;
    curve.payload()
}

/// What sending `message` to `model` rests on, or `None`: then nothing of this module is sent.
#[must_use]
pub fn basis(model: GalaxyModelId, message: u8) -> Option<&'static Basis> {
    BASES
        .iter()
        .find(|(m, id, _)| *m == model && *id == message)
        .map(|(_, _, basis)| basis)
}

/// The settings of [`BASES`] that nobody is known to have tried on a real one of the model, for the sentence that says so.
#[must_use]
pub fn more_not_tried(model: GalaxyModelId) -> Vec<&'static str> {
    BASES
        .iter()
        .filter(|(m, message, basis)| *m == model && !tried(model, *message, basis))
        .map(|(_, message, _)| match *message {
            id::VOICE => "voice boost and even volume",
            id::AMBIENT_CUSTOM => "custom ambient sound",
            id::TOUCH_LOCK => "touch gestures",
            id::TOUCH => "touch and hold",
            id::CURVE => "own equalizer curve",
            other => GalaxySwitch::ALL
                .into_iter()
                .find(|s| s.message() == other)
                .map_or("other settings", GalaxySwitch::name),
        })
        .collect()
}

/// A real one of the model was seen to take it: by the entry itself (the second of two sources is a run on a real pair), on the Buds Core all three (buds-studio, `docs/PROTOCOLO.md`
/// table 12.2), on the Buds3 Pro the gestures (Pinna 9c74af4, `docs/PROTOCOL.md` L75-L81).
fn tried(model: GalaxyModelId, message: u8, basis: &Basis) -> bool {
    matches!(basis, Basis::Separate(_))
        || model == GalaxyModelId::BudsCore
        || (model == GalaxyModelId::Buds3Pro && message == id::TOUCH_LOCK)
}

/// Samsung's app for the Buds3 Pro, read by openbuds.
const fn paran(at: &'static str, message: u8, url: &'static str) -> Basis {
    official(
        "Samsung's Galaxy Buds3 Pro app (`paranmgr`)",
        at,
        message,
        url,
    )
}

/// Samsung's app for the Buds4 family, read by `PairFree`.
const fn unit(at: &'static str, message: u8, url: &'static str) -> Basis {
    official(
        "Samsung's Galaxy Buds app (`budsunitemgr` 9.0.10)",
        at,
        message,
        url,
    )
}

/// `GalaxyBudsClient`'s own list of the model with the message it sends there, and another project that changed it on a real pair and
/// read it back. The second took the numbers from the first and checked them on its pair; the first takes nothing from the second.
const fn with_a_real_pair(
    name: &'static str,
    message: u8,
    client: &'static str,
    run: &'static str,
) -> Basis {
    Basis::Separate([
        Source::Command {
            name,
            id: message as u16,
            url: client,
            date: "2026-12-29",
        },
        Source::Command {
            name: "the change on a real pair",
            id: message as u16,
            url: run,
            date: "2026-12-29",
        },
    ])
}

const fn official(app: &'static str, place: &'static str, message: u8, url: &'static str) -> Basis {
    Basis::Official {
        app,
        place,
        read_in: Source::Command {
            name: place,
            id: message as u16,
            url,
            date: "2026-12-28",
        },
    }
}

/// A line of `PairFree`'s Samsung document.
macro_rules! pairfree {
    ($line:literal) => {
        concat!(
            "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/samsung/PROTOCOL.md#L",
            $line
        )
    };
}

/// A line of buds-studio's protocol document: Samsung's Buds Core app and a real pair.
macro_rules! buds_studio {
    ($line:literal) => {
        concat!(
            "https://github.com/Mr-L3gne/buds-studio/blob/a0ef0a265663c2ecdeba3f529a808fc1dc22f0b5/docs/PROTOCOLO.md#L",
            $line
        )
    };
}

/// A line of `GalaxyBudsClient`. The bytes of these messages: `AdvancedPageViewModel.cs` L99 (`6E`, the other way round) and L102
/// (`48`), `LockTouchpadEncoder.cs` L46-L61 (`90`).
macro_rules! client {
    ($line:literal) => {
        concat!(
            "https://github.com/timschneeb/GalaxyBudsClient/blob/b5906c4f0346f74a0c8ba65056c89c5225ae1d62/",
            $line
        )
    };
}

/// A line of `BudsSwitch`'s table of what a real Buds2 Pro took.
macro_rules! buds_switch {
    ($line:literal) => {
        concat!(
            "https://github.com/furkanisikay/BudsSwitch/blob/4e6f679ef82f657dde0de072bab57f4639e6a72d/docs/PROTOCOL.md#L",
            $line
        )
    };
}

/// A line of `MacBuds`' table of what a real Buds2 took.
macro_rules! mac_buds {
    ($line:literal) => {
        concat!(
            "https://github.com/memoliertorerr/MacBuds/blob/f0df28ad8eee02c4594a80fe1f6bc12c1fec6a29/docs/PROTOCOL.md#L",
            $line
        )
    };
}

/// A line of openbuds' Samsung document.
macro_rules! openbuds {
    ($line:literal) => {
        concat!(
            "https://github.com/shu-vro/openbuds/blob/db6d2ca3c7af44f338b02e59b01de439dbe02b14/re/vendors/samsung/PROTOCOL.md#L",
            $line
        )
    };
}

/// A model, a message and what sending it to that model rests on. No model is here for a message its own app does not have:
/// the Buds2, which change the calls (`6E`) without a word (`MacBuds`, L416), so that no change could be confirmed, have only the
/// gestures; the Buds2 Pro have no custom ambient sound (`82`), because six bytes are known from one real pair alone (`BudsSwitch`, L128,
/// L144) and `GalaxyBudsClient` and Gadgetbridge send four; the Buds3 FE, whose app holds the code for the pause but shows no switch, has only the calls (`PairFree`, L445-L449).
pub const BASES: &[(GalaxyModelId, u8, Basis)] = &[
    (
        GalaxyModelId::Buds3Pro,
        id::PAUSE_MEDIA,
        paran(
            "Auto pause when bud removed",
            id::PAUSE_MEDIA,
            openbuds!("209"),
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::CALLS_IN_EAR,
        paran(
            "In-ear detection for calls, `InEarDetectionActivity`",
            id::CALLS_IN_EAR,
            openbuds!("208"),
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::SIREN,
        paran(
            "Siren detect, `AutoAmbientSoundActivity`",
            id::SIREN,
            openbuds!("192"),
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::ADAPTIVE_VOLUME,
        paran("Adaptive volume", id::ADAPTIVE_VOLUME, openbuds!("196")),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::VOICE,
        paran(
            "Voice boost + volume normalization",
            id::VOICE,
            openbuds!("197"),
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::AMBIENT_CUSTOM,
        paran(
            "Customize ambient, `CustomizeSoundActivity`",
            id::AMBIENT_CUSTOM,
            openbuds!("185"),
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::TOUCH_LOCK,
        paran(
            "Touch controls lock, `TouchControlsActivity`",
            id::TOUCH_LOCK,
            openbuds!("203"),
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::TOUCH,
        paran(
            "Touch & hold action, `TouchAndHoldActivity`",
            id::TOUCH,
            openbuds!("204"),
        ),
    ),
    (
        GalaxyModelId::Buds3Pro,
        id::CURVE,
        paran(
            "Custom EQ bands, `EqualizerActivity`",
            id::CURVE,
            openbuds!("194"),
        ),
    ),
    (
        GalaxyModelId::Buds4,
        id::CALLS_IN_EAR,
        unit(
            "the features of the Buds4 (`handel`): `call_path_control`",
            id::CALLS_IN_EAR,
            pairfree!("287"),
        ),
    ),
    (
        GalaxyModelId::Buds4,
        id::SOUND_FIT,
        unit("`ADJUST_SOUND_FIT`", id::SOUND_FIT, pairfree!("352")),
    ),
    (
        GalaxyModelId::Buds4,
        id::VOICE,
        unit("`BOOST_DIALOGUE`", id::VOICE, pairfree!("353")),
    ),
    (
        GalaxyModelId::Buds4,
        id::TOUCH_LOCK,
        unit(
            "the touch lock of the Buds4 family",
            id::TOUCH_LOCK,
            pairfree!("315"),
        ),
    ),
    (
        GalaxyModelId::Buds4,
        id::TOUCH,
        unit(
            "touch and hold of the Buds4 family",
            id::TOUCH,
            pairfree!("317"),
        ),
    ),
    (
        GalaxyModelId::Buds4,
        id::CURVE,
        unit(
            "the custom curve of the Buds4 family",
            id::CURVE,
            pairfree!("330"),
        ),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::PAUSE_MEDIA,
        unit(
            "pause when an earbud is taken out",
            id::PAUSE_MEDIA,
            pairfree!("342"),
        ),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::CALLS_IN_EAR,
        unit(
            "the features of the Buds4 Pro (`bach`): `call_path_control`",
            id::CALLS_IN_EAR,
            pairfree!("287"),
        ),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::SIREN,
        unit("siren detection", id::SIREN, pairfree!("343")),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::SOUND_FIT,
        unit("`ADJUST_SOUND_FIT`", id::SOUND_FIT, pairfree!("352")),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::VOICE,
        unit("`BOOST_DIALOGUE`", id::VOICE, pairfree!("353")),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::AMBIENT_CUSTOM,
        unit(
            "ambient sound per earbud",
            id::AMBIENT_CUSTOM,
            pairfree!("313"),
        ),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::TOUCH_LOCK,
        unit(
            "the touch lock of the Buds4 family",
            id::TOUCH_LOCK,
            pairfree!("315"),
        ),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::TOUCH,
        unit(
            "touch and hold of the Buds4 family",
            id::TOUCH,
            pairfree!("317"),
        ),
    ),
    (
        GalaxyModelId::Buds4Pro,
        id::CURVE,
        unit(
            "the custom curve of the Buds4 family",
            id::CURVE,
            pairfree!("330"),
        ),
    ),
    (
        GalaxyModelId::T1,
        id::SIREN,
        unit(
            "the features of the T1 (`t1`): `siren_detect`",
            id::SIREN,
            pairfree!("343"),
        ),
    ),
    (
        GalaxyModelId::T1,
        id::ADAPTIVE_VOLUME,
        unit(
            "the features of the T1 (`t1`): `adaptive_volume`",
            id::ADAPTIVE_VOLUME,
            pairfree!("343"),
        ),
    ),
    (
        GalaxyModelId::T1,
        id::TOUCH_LOCK,
        unit(
            "the touch lock of the Buds4 family",
            id::TOUCH_LOCK,
            pairfree!("315"),
        ),
    ),
    (
        GalaxyModelId::T1,
        id::TOUCH,
        unit(
            "touch and hold of the Buds4 family",
            id::TOUCH,
            pairfree!("317"),
        ),
    ),
    (
        GalaxyModelId::T1,
        id::CURVE,
        unit(
            "the custom curve of the Buds4 family",
            id::CURVE,
            pairfree!("330"),
        ),
    ),
    (
        GalaxyModelId::Buds3,
        id::PAUSE_MEDIA,
        official(
            "Samsung's Galaxy Buds3 app (`jellymgr`)",
            "`InEarDetection4Buds3Activity`, `switch_pause_media`",
            id::PAUSE_MEDIA,
            pairfree!("462"),
        ),
    ),
    (
        GalaxyModelId::Buds3Fe,
        id::CALLS_IN_EAR,
        official(
            "Samsung's Galaxy Buds3 FE app (`gemstonemgr`)",
            "`InEarDetection4Buds3Activity`: the call path alone",
            id::CALLS_IN_EAR,
            pairfree!("448"),
        ),
    ),
    (
        GalaxyModelId::Buds3,
        id::TOUCH,
        official(
            "Samsung's Galaxy Buds3 app (`jellymgr`)",
            "touch option message with the assistant of each side",
            id::TOUCH,
            pairfree!("450"),
        ),
    ),
    (
        GalaxyModelId::Buds3Fe,
        id::TOUCH,
        official(
            "Samsung's Galaxy Buds3 FE app (`gemstonemgr`)",
            "touch option message with the assistant of each side",
            id::TOUCH,
            pairfree!("450"),
        ),
    ),
    (
        GalaxyModelId::BudsFe,
        id::CALLS_IN_EAR,
        official(
            "Samsung's Galaxy Buds FE app (`pearlmgr` 8.5.26070351)",
            "its features: `call_path_control`",
            id::CALLS_IN_EAR,
            "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/samsung/devices.json#L402",
        ),
    ),
    (
        GalaxyModelId::BudsFe,
        id::TOUCH_LOCK,
        official(
            "Samsung's Galaxy Buds FE app (`pearlmgr` 8.5.26070351)",
            "its features: `advanced_touch_lock_for_calls`",
            id::TOUCH_LOCK,
            "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/samsung/devices.json#L402",
        ),
    ),
    (
        GalaxyModelId::BudsCore,
        id::CALLS_IN_EAR,
        official(
            "Samsung's Galaxy Buds Core app (`pianomgr` 8.5.26070351)",
            "`AdvancedFeatureActivity`; a real pair answered",
            id::CALLS_IN_EAR,
            buds_studio!("485"),
        ),
    ),
    (
        GalaxyModelId::BudsCore,
        id::TOUCH_LOCK,
        official(
            "Samsung's Galaxy Buds Core app (`pianomgr` 8.5.26070351)",
            "`TouchControlsActivity`; a real pair answered",
            id::TOUCH_LOCK,
            buds_studio!("492"),
        ),
    ),
    (
        GalaxyModelId::BudsCore,
        id::AMBIENT_CUSTOM,
        official(
            "Samsung's Galaxy Buds Core app (`pianomgr` 8.5.26070351)",
            "`EnhancementAmbientVolumeActivity`",
            id::AMBIENT_CUSTOM,
            buds_studio!("488"),
        ),
    ),
    (
        GalaxyModelId::Buds2Pro,
        id::CALLS_IN_EAR,
        with_a_real_pair(
            "CallPathControl",
            id::CALLS_IN_EAR,
            client!("GalaxyBudsClient/Model/Specifications/Buds2ProDeviceSpec.cs#L38"),
            buds_switch!("134"),
        ),
    ),
    (
        GalaxyModelId::Buds2Pro,
        id::CLEAR_CALLS,
        with_a_real_pair(
            "ExtraClearCallSound",
            id::CLEAR_CALLS,
            client!("GalaxyBudsClient/Model/Specifications/Buds2ProDeviceSpec.cs#L27"),
            buds_switch!("135"),
        ),
    ),
    (
        GalaxyModelId::Buds2Pro,
        id::TOUCH_LOCK,
        with_a_real_pair(
            "AdvancedTouchLock, AdvancedTouchLockForCalls",
            id::TOUCH_LOCK,
            client!("GalaxyBudsClient/Model/Specifications/Buds2ProDeviceSpec.cs#L35"),
            buds_switch!("129"),
        ),
    ),
    (
        GalaxyModelId::Buds2,
        id::TOUCH_LOCK,
        with_a_real_pair(
            "AdvancedTouchLock, AdvancedTouchLockForCalls",
            id::TOUCH_LOCK,
            client!("GalaxyBudsClient/Model/Specifications/Buds2DeviceSpec.cs#L26"),
            mac_buds!("411"),
        ),
    ),
];

#[cfg(test)]
mod tests;
