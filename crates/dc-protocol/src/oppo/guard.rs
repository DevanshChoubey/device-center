// The command numbers are derived from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsConfig.js
// (`Cmd` :19-101, `FeatureId` :118-129), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO-family wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds a request to send. It refuses a command that is not
//! on [`SENT`], and one whose payload is not a payload this app builds for it. [`encode_init`] adds
//! the init requests of the paced session ([`INIT_SENT`]): the event codes, the subscription to a
//! part of battery, wearing and noise control, and a batch of reads [`encode`] lets out.
//! [`encode_answer`] is the only way it builds an answer to a request of the earbuds: only the
//! answers on [`ANSWERED`], with the payloads listed there. [`write_off`] says which changes are
//! not made on a model: one is made where an owner of the model named it, where somebody's record of
//! a real pair shows it read back, where the maker's own list has it for the model ([`official`]), or
//! where two separate public sources agree on it for the model ([`TWO_SOURCES`]). All of them fail closed.

use thiserror::Error;

use super::bass::{BassRange, Tone};
use super::bitmap::{
    BASS_LEVEL, BUDS_RENDER_3D, Capabilities, FIND, GAME_SOUND, GAME_SOUND_DISPUTED, GESTURES,
    SPATIAL_TYPE, SWITCH_SET,
};
use super::frame;
use super::messages::Request;
use super::models::{BASS, Bass, Feature, NoiseMode, OppoModel, all_models};
use crate::wire::Source;

mod lists;
mod official;
mod two_sources;

pub use lists::{
    ANSWERED, BY_LINK, CURVE_CHANGE, CURVE_LIMIT, DUAL_WRITES, FIND_WRITES, FUNCTIONS,
    GAME_SHORT_BITMAP, GESTURE_WRITES, HEARING_WRITES, HEYMELODY_CURVE_SOURCE, HEYMELODY_CURVES,
    INIT_SENT, MORE_COMMANDS, MORE_SWITCHES, NEVER_SENT, OFF, PRESETS_BY_MODEL, PRESETS_READ_BACK,
    READ_BACK, REALME_CURVE_SOURCE, REALME_CURVES, REALME_PRO_BANDS, REALME_PRO_CURVES, SENT,
    SIX_BANDS, SWITCHES, TEN_BAND_CURVES, TEN_BANDS,
};
#[cfg(test)]
pub(in crate::oppo) use official::tests::presets_of as makers_presets;
pub use official::{Official, official};
pub use two_sources::{Evidence, Opened, PublicSource, Second, TWO_SOURCES, TwoSources};

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// The first source: BudsLink's name for it, or, for a command BudsLink does not send, the key
    /// of the private notes that give it (`PN-OPPO-<n>`).
    pub budslink: &'static str,
    /// The second source that gives the same number.
    pub second: Source,
}

/// A feature switch we change with command `0x0403`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switch {
    /// The switch.
    pub feature: Feature,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second source that gives the same number.
    pub second: Source,
}

/// Where a source has its facts from. Two sources of one origin are one source read twice: they show
/// that it was read correctly, not that it is right (`docs/oppo-id-audit.md`, "Extra sources").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The maker's app for OPPO and `OnePlus`, `HeyMelody` 117.6.6: its code or its own frames.
    HeyMelody,
    /// The maker's app for realme, realme Link 5.8.811: its code.
    RealmeLink,
    /// realme-buds-control, a client made against a real Buds Air 8; it does not say where its
    /// numbers come from.
    RealmeControl,
    /// A real realme Buds Air 7 Pro answered it, as its client's notes say (no frame published).
    Air7Pro,
}

/// What a source gives of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gives {
    /// The number and a payload of the shape we send.
    Payload,
    /// The number alone, or with another payload than ours.
    IdOnly,
}

/// One more source of a command or switch, besides the two its own row has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoreSource {
    /// The command or the switch.
    pub id: u16,
    /// Where the source has it from.
    pub origin: Origin,
    /// Whether it gives our payload too.
    pub gives: Gives,
    /// The file and line.
    pub source: Source,
}

/// A gesture function we write with command `0x0401`: the byte that says what a gesture does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Function {
    /// The function byte.
    pub function: u8,
    /// The first source: the key of the private notes that give it (`PN-OPPO-<n>`). BudsLink's
    /// bytes disagree for some functions (`docs/oppo-id-audit.md`).
    pub first: &'static str,
    /// The second source that gives the same byte.
    pub second: Source,
}

/// A request of the paced session's init that [`SENT`] does not have (`super::init`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InitSent {
    /// The command.
    pub command: u16,
    /// What it asks.
    pub what: &'static str,
    /// Where the command and its payload come from: a `derived-private` key.
    pub source: &'static str,
    /// A second source that gives the same id; every row has one. What it does not give (a payload,
    /// the batch layout) has one source, as `docs/oppo-id-audit.md` says. `None` is "one source".
    pub second: Option<Source>,
}

/// An answer to a request the earbuds send on their own (`super::answer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answered {
    /// The answer's command (the request's with bit 15 set); `None` for the answer `01` to every
    /// command outside groups `01`-`05` and `0F`.
    pub command: Option<u16>,
    /// What the earbuds ask.
    pub what: &'static str,
    /// Where the answer comes from: a `derived-private` key.
    pub source: &'static str,
    /// The second source, if one was found. `None` is "one source": the owner allowed these
    /// answers without one (ruling of 2026-12-17; `docs/oppo-id-audit.md`).
    pub second: Option<Source>,
}

/// The command groups (high byte) whose requests are not answered with `01`
/// (derived-private: PN-OPPO-400).
pub(crate) const KNOWN_GROUPS: [u16; 6] = [0x01, 0x02, 0x03, 0x04, 0x05, 0x0F];

/// Commands that must never be sent: `first` to `last`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The first command.
    pub first: u16,
    /// The last command.
    pub last: u16,
    /// What they are called.
    pub name: &'static str,
    /// What they do.
    pub what: &'static str,
}

/// A change that is not made on some models; the setting is still read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Off {
    /// The product ids; empty for every model.
    pub models: &'static [u32],
    /// What is not changed.
    pub what: Target,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// A switch that is read only on some models unless the command bitmap read on the link settles
/// it ([`write_off_on_link`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByLink {
    /// The product ids.
    pub models: &'static [u32],
    /// The switch.
    pub feature: Feature,
    /// The reason shown where no link is at hand (the app's page): the switch is read only.
    pub reason: &'static str,
}

/// The noise control modes of a model no owner has confirmed that were set on a real pair of it and read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadBack {
    /// The product id.
    pub model: u32,
    /// The modes.
    pub modes: &'static [NoiseMode],
    /// The record of the real pair, pinned to a commit.
    pub owner: &'static str,
    /// The maker's data for the same model, from another project.
    pub maker: &'static str,
}

/// The equalizer presets of a model no owner has confirmed: every one of its row was set on a real pair of it and read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetsReadBack {
    /// The product id.
    pub model: u32,
    /// The record of the real pair, pinned to a commit.
    pub owner: &'static str,
    /// The maker's names and numbers for the same model, from another project.
    pub maker: &'static str,
}

/// Whether [`READ_BACK`] has the mode this request sets, or [`PRESETS_READ_BACK`] the model whose preset it sets. The bytes
/// are the row's own.
fn read_back(model: &OppoModel, request: &Request) -> bool {
    if let Request::SetNoiseControl(set) = request {
        return READ_BACK
            .iter()
            .filter(|r| r.model == model.product_id)
            .flat_map(|r| r.modes)
            .any(|mode| model.noise_of(*mode).is_some_and(|n| n.set == *set));
    }
    let (Request::SetEqPreset(id) | Request::SetModelEqPreset(_, id)) = request else {
        return false;
    };
    let mut known = PRESETS_READ_BACK.iter();
    known.any(|r| r.model == model.product_id)
        && model.eq_presets.iter().any(|(_, listed)| listed == id)
}

/// The [`TWO_SOURCES`] row that opens the change `request` makes on `model`, if any.
fn agreed(model: &OppoModel, request: &Request) -> Option<&'static TwoSources> {
    let mut rows = TWO_SOURCES.iter().filter(|r| r.model == model.product_id);
    rows.find(|row| makes(row.what, model, request))
}

/// Whether the maker's own list ([`official`]) opens the change `request` makes on `model`.
fn listed_by_maker(model: &OppoModel, request: &Request) -> bool {
    let mut rows = official().filter(|r| r.model == model.product_id);
    rows.any(|row| makes(row.what, model, request))
}

/// Whether [`official`] or [`TWO_SOURCES`] opens the change `request` makes on `model`.
fn opened(model: &OppoModel, request: &Request) -> bool {
    listed_by_maker(model, request) || agreed(model, request).is_some()
}

/// Whether `request` makes a change of `what` on `model`.
fn makes(what: Opened, model: &OppoModel, request: &Request) -> bool {
    match (what, request) {
        (Opened::Noise(open), Request::SetNoiseControl(set)) => open
            .iter()
            .any(|mode| model.noise_of(*mode).is_some_and(|n| n.set == *set)),
        (Opened::Equalizer(ids), Request::SetEqPreset(id) | Request::SetModelEqPreset(_, id)) => {
            ids.contains(id) && model.eq_presets.iter().any(|(_, listed)| listed == id)
        }
        (Opened::Switch(switch), Request::SetFeatureSwitch(feature, _)) => switch == *feature,
        (Opened::Switches(switches), Request::SetFeatureSwitch(feature, _)) => {
            switches.contains(feature)
        }
        (
            Opened::Gestures(gestures, actions),
            Request::SetGesture {
                gesture, function, ..
            },
        ) => {
            gestures.contains(gesture)
                && actions
                    .iter()
                    .any(|a| a.byte(model.old_track_bytes()) == *function)
        }
        (
            Opened::Noise(_)
            | Opened::Equalizer(_)
            | Opened::Switch(_)
            | Opened::Switches(_)
            | Opened::Gestures(..),
            _,
        ) => false,
    }
}

/// Whether the change `request` makes is open on `model` though, as far as its sources say, nobody has
/// tried it on this model: every one that only the maker's list opens, and [`TwoSources::untried`]. The
/// app and `dcx` say so.
#[must_use]
pub fn untried(model: &OppoModel, request: &Request) -> bool {
    if let Request::SetBass { .. } = request {
        return model.bass_untried();
    }
    listed_by_maker(model, request) || agreed(model, request).is_some_and(TwoSources::untried)
}

/// What an [`Off`] row turns off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Every setting of the model.
    Every,
    /// One feature switch.
    Switch(Feature),
    /// The equalizer preset.
    Equalizer,
    /// The noise control mode.
    NoiseControl,
    /// Every gesture.
    Gestures,
    /// Find my earbuds, start and stop.
    Find,
}

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The command is on [`NEVER_SENT`].
    #[error("{0} is never sent")]
    NeverSent(&'static str),
    /// The command is not on [`SENT`].
    #[error("command {0:#06x} is not one this app sends")]
    NotListed(u16),
    /// The payload is not one this app builds for the command.
    #[error("payload of command {0:#06x} is not one this app sends")]
    Payload(u16),
}

/// The frame of a request, if it may be sent.
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send.
pub fn encode(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    check(command, payload)?;
    frame::assemble(command, seq, payload).map_err(|_| Refusal::Payload(command))
}

/// Encodes `0406 [id]` for the model `product_id`: only an id [`PRESETS_BY_MODEL`] lists for it.
/// [`encode`] keeps refusing every id above 3.
///
/// # Errors
/// [`Refusal::Payload`] for any other model or id.
pub fn encode_model_preset(product_id: u32, seq: u8, id: u8) -> Result<Vec<u8>, Refusal> {
    let command = 0x0406;
    if !model_presets(product_id).is_some_and(|ids| ids.contains(&id)) {
        return Err(Refusal::Payload(command));
    }
    frame::assemble(command, seq, &[id]).map_err(|_| Refusal::Payload(command))
}

/// The preset ids [`PRESETS_BY_MODEL`] lists for a model, if it does.
fn model_presets(product_id: u32) -> Option<&'static [u8]> {
    PRESETS_BY_MODEL
        .iter()
        .find(|(model, _)| *model == product_id)
        .map(|(_, ids)| *ids)
}

/// The request that sets preset `id` on `model`: its own form where the model has its own id list.
#[must_use]
pub fn set_eq_preset(model: &OppoModel, id: u8) -> Request {
    match model_presets(model.product_id) {
        Some(_) => Request::SetModelEqPreset(model.product_id, id),
        None => Request::SetEqPreset(id),
    }
}

/// The command that keeps the custom curves.
pub const CUSTOM_EQ_SET: u16 = 0x0418;

/// The bands of a saved curve of the model `product_id`, in Hz; `None` where its curves are not
/// changed.
#[must_use]
pub fn curve_bands(product_id: u32) -> Option<&'static [u16]> {
    let listed = HEYMELODY_CURVES.contains(&product_id) || REALME_CURVES.contains(&product_id);
    listed.then(|| {
        if TEN_BAND_CURVES.contains(&product_id) {
            &TEN_BANDS[..]
        } else if REALME_PRO_CURVES.contains(&product_id) {
            &REALME_PRO_BANDS[..]
        } else {
            &SIX_BANDS[..]
        }
    })
}

/// The frame that changes one curve the earbuds of the model `product_id` already keep. The only
/// way `0x0418` leaves this app: `payload` is `<action> <min> <max> <id> <name length> <name>
/// <band count>` and per band `<frequency, u16 little-endian> <gain>`.
///
/// # Errors
/// [`Refusal::NeverSent`] for any action but [`CURVE_CHANGE`]: adding and deleting are never sent.
/// [`Refusal::NotListed`] for a model whose curves are not changed. [`Refusal::Payload`] for a
/// record that is not exactly that layout with this model's bands, a name that is not text, a range
/// outside [`CURVE_LIMIT`] or a gain outside the record's range.
pub fn encode_custom_eq(product_id: u32, seq: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    let payload_refused = Refusal::Payload(CUSTOM_EQ_SET);
    if payload.first() != Some(&CURVE_CHANGE) {
        return Err(Refusal::NeverSent("Custom EQ create / save / delete"));
    }
    let Some(bands) = curve_bands(product_id) else {
        return Err(Refusal::NotListed(CUSTOM_EQ_SET));
    };
    if !one_curve(payload, bands) {
        return Err(payload_refused);
    }
    frame::assemble(CUSTOM_EQ_SET, seq, payload).map_err(|_| payload_refused)
}

/// Whether `payload`, action byte included, is one curve with exactly `bands`.
fn one_curve(payload: &[u8], bands: &[u16]) -> bool {
    let signed = |raw| i8::from_ne_bytes([raw]);
    let [_, min, max, _, name_len, rest @ ..] = payload else {
        return false;
    };
    let (min, max) = (signed(*min), signed(*max));
    let Some((name, [count, rest @ ..])) = rest.split_at_checked(usize::from(*name_len)) else {
        return false;
    };
    let (entries, left) = rest.as_chunks::<3>();
    -CURVE_LIMIT <= min
        && min <= max
        && max <= CURVE_LIMIT
        && std::str::from_utf8(name).is_ok()
        && usize::from(*count) == bands.len()
        && entries.len() == bands.len()
        && left.is_empty()
        && entries.iter().zip(bands).all(|([lo, hi, gain], hz)| {
            u16::from_le_bytes([*lo, *hi]) == *hz && (min..=max).contains(&signed(*gain))
        })
}

fn check(command: u16, payload: &[u8]) -> Result<(), Refusal> {
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| (n.first..=n.last).contains(&command))
    {
        return Err(Refusal::NeverSent(never.name));
    }
    if !SENT.iter().any(|s| s.command == command) {
        return Err(Refusal::NotListed(command));
    }
    let known = match (command, payload) {
        (0x0100 | 0x0103 | 0x0105 | 0x0106 | 0x0108 | 0x010F | 0x0112 | 0x0122 | 0x0124 | 0x012C, [])
        // Find my earbuds: start or stop, both buds; nothing else (no side byte exists).
        | (0x0400, [0x00 | 0x01])
        | (0x010C, [0x01, 0x01])
        | (0x0205, [0x03, 0x01, 0x02, 0x03]) => true,
        (0x010D, [count, ids @ ..]) => {
            usize::from(*count) == ids.len() && ids.iter().all(|id| Feature::from_id(*id).is_some())
        }
        (0x0401, [count, entries @ ..]) => one_gesture(*count, entries),
        (0x0403, [id, 0x00 | 0x01]) => SWITCHES.iter().any(|s| s.feature.id() == *id),
        (0x0404, [0x01, 0x01, mode @ ..]) => {
            all_models().flat_map(|m| m.noise).any(|n| n.set == mode)
        }
        (0x0406, [preset]) => *preset <= 0x03,
        // One level, or one of three: a range that makes sense, a level in it, and a tone of the three.
        (0x041B, [min, max, level]) => bass_fits(*min, *max, *level),
        (0x041B, [min, max, level, tone]) => {
            bass_fits(*min, *max, *level) && Tone::from_wire(*tone).is_some()
        }
        _ => false,
    };
    if known {
        Ok(())
    } else {
        Err(Refusal::Payload(command))
    }
}

/// Whether `min` to `max` is a range earbuds may report and `level` is in it.
fn bass_fits(min: u8, max: u8, level: u8) -> bool {
    let signed = |raw| i8::from_ne_bytes([raw]);
    BassRange::new(signed(min), signed(max)).is_some_and(|range| range.contains(signed(level)))
}

/// Whether `entries` are `count` gesture entries `<dev> <button> <act> <fn>` that set one gesture of
/// one bud: the same bud (`01` left, `02` right) and tap or hold (`01` to `04`) and a function of
/// [`FUNCTIONS`] in each, each on its own button, never the on-call group (`06`).
fn one_gesture(count: u8, entries: &[u8]) -> bool {
    let (entries, rest) = entries.as_chunks::<4>();
    let Some([dev, _, act, function]) = entries.first() else {
        return false;
    };
    let mut buttons = 0_u8;
    let one_button_each = entries.iter().all(|[_, button, ..]| {
        let bit = (1_u8 << button.min(&7)) & 0b0011_1110;
        let fresh = bit != 0 && buttons & bit == 0;
        buttons |= bit;
        fresh
    });
    rest.is_empty()
        && usize::from(count) == entries.len()
        && matches!(dev, 0x01 | 0x02)
        && (0x01..=0x04).contains(act)
        && FUNCTIONS.iter().any(|f| f.function == *function)
        && one_button_each
        && entries
            .iter()
            .all(|[d, _, a, f]| d == dev && a == act && f == function)
}

/// Why no change is sent to a model no owner has confirmed ([`OppoModel::is_unconfirmed`]): it
/// is read, never written.
pub const NOT_CONFIRMED: &str =
    "not confirmed on this model yet, so Device Center only shows its settings";

/// Why a switch that needs the link's command bitmap is not changed where the bitmap was not read,
/// or has no byte for the bit; also the `reason` of the [`BY_LINK`] rows, where
/// no link is at hand.
pub const CAPS_NOT_READ: &str =
    "the earbuds have not said yet how they switch it, so Device Center only shows it";

/// [`CAPS_NOT_READ`] for a gesture.
pub const GESTURES_CAPS_NOT_READ: &str = "the earbuds have not said yet whether their gestures can be changed, so Device Center only shows them";

/// [`CAPS_NOT_READ`] for find my earbuds.
pub const FIND_CAPS_NOT_READ: &str =
    "the earbuds have not said yet whether they can ring, so Device Center does not ring them";

/// Why no gesture is changed on a confirmed model that is not on [`GESTURE_WRITES`]: its owner's
/// confirmation does not name gestures.
pub const GESTURES_NOT_NAMED: &str =
    "not confirmed on this model yet, so Device Center only shows it";

/// Why the hearing profile is not changed on a confirmed model that is not on [`HEARING_WRITES`]:
/// its owner's confirmation does not name it.
pub const HEARING_NOT_NAMED: &str =
    "not confirmed on this model yet, so Device Center only shows it";

/// Why dual connection is not changed on a confirmed model that is not on [`DUAL_WRITES`]: no owner
/// confirmation names it.
pub const DUAL_NOT_NAMED: &str = "not confirmed on this model yet, so Device Center only shows it";

/// Why find my earbuds is not sent to a confirmed model that is not on [`FIND_WRITES`]: no owner
/// confirmation names it, or its owner says it plays no tone.
pub const FIND_NOT_NAMED: &str =
    "not confirmed on this model yet, so Device Center does not ring these earbuds";

/// Why find my earbuds is not sent where the bitmap does not list it (`0x0400`, bit 5).
pub const NO_FIND: &str =
    "these earbuds do not list find my earbuds, so Device Center does not ring them";

/// Why no gesture is changed where the bitmap does not list gesture changes (`0x0401`, bit 3).
pub const NO_GESTURE_SET: &str =
    "these earbuds do not list gesture changes, so Device Center only shows them";

/// Why game mode is not changed where a bit whose meaning the sources dispute is set (bit 41 or 49,
/// [`super::bitmap`]): the earbuds may turn it with another switch.
pub const CAPS_DISPUTED: &str = "not confirmed on this model yet, so Device Center only shows it";

/// Why a switch of a [`BY_LINK`] row is not changed where the bitmap does not list switch changes
/// (`0x0403`, bit 7).
pub const NO_SWITCH_SET: &str =
    "these earbuds do not list switch changes, so Device Center only shows it";

/// Why 3D audio is not changed where the bitmap lists 3D audio by type (`0x0422`, not sent).
pub const SPATIAL_BY_TYPE: &str =
    "these earbuds switch 3D audio another way, so Device Center only shows it";

/// Why 3D audio is not changed where the bitmap says the earbuds do not make the effect.
pub const PHONE_3D: &str =
    "these earbuds leave 3D audio to the phone, so Device Center only shows it";

/// Why the bass of a model is not changed that has none, or keeps it in the other form.
pub const NO_BASS: &str = "these earbuds do not have it";

/// Why a change that only the maker's list opens is not made where the earbuds' own list of commands
/// leaves it out.
pub const NOT_LISTED: &str =
    "these earbuds do not list this change, so Device Center only shows it";

/// The frame of a request of the paced session's init: a read [`encode`] lets out, or one on
/// [`INIT_SENT`] with the payload listed there.
///
/// # Errors
/// [`Refusal`] for anything else.
pub fn encode_init(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    check_init(command, payload)?;
    frame::assemble(command, seq, payload).map_err(|_| Refusal::Payload(command))
}

/// The events the paced session may subscribe to: battery, wearing, noise control.
const EVENTS: [u8; 3] = [0x01, 0x02, 0x03];

fn check_init(command: u16, payload: &[u8]) -> Result<(), Refusal> {
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| (n.first..=n.last).contains(&command))
    {
        return Err(Refusal::NeverSent(never.name));
    }
    if !INIT_SENT.iter().any(|s| s.command == command) {
        // Reads only (group `01`): no change, and no ring, goes out on the init's path.
        if command >> 8 != 0x01 {
            return Err(Refusal::NotListed(command));
        }
        return check(command, payload);
    }
    let known = match (command, payload) {
        (0x0200, []) => true,
        (0x0201, [code]) => EVENTS.contains(code),
        (0x0205, [count, codes @ ..]) => {
            usize::from(*count) == codes.len()
                && !codes.is_empty()
                && codes.iter().all(|c| EVENTS.contains(c))
                && codes.windows(2).all(|w| matches!(w, [a, b] if a < b))
        }
        (0x012F, [count, reads @ ..]) => batch_reads(reads) == Some(usize::from(*count)),
        _ => false,
    };
    if known {
        Ok(())
    } else {
        Err(Refusal::Payload(command))
    }
}

/// The number of reads in a batch payload, if each is a read (`0x01xx`) [`check`] lets out and
/// nothing is left over.
fn batch_reads(mut rest: &[u8]) -> Option<usize> {
    let mut n = 0usize;
    while !rest.is_empty() {
        let [c0, c1, l0, l1, tail @ ..] = rest else {
            return None;
        };
        let command = u16::from_le_bytes([*c0, *c1]);
        let len = usize::from(u16::from_le_bytes([*l0, *l1]));
        let payload = tail.get(..len)?;
        if command >> 8 != 0x01 || check(command, payload).is_err() {
            return None;
        }
        rest = tail.get(len..)?;
        n = n.checked_add(1)?;
    }
    Some(n)
}

/// The frame of an answer to a request of the earbuds, if it is one on [`ANSWERED`].
///
/// # Errors
/// [`Refusal::NotListed`] for a command that is not an answer on the list,
/// [`Refusal::Payload`] for a payload that is not the listed one, or too long for a frame.
pub fn encode_answer(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    check_answer(command, payload)?;
    frame::assemble(command, seq, payload).map_err(|_| Refusal::Payload(command))
}

/// Whether this is an answer [`encode_answer`] lets out: the recording keeps exactly those.
pub(super) fn is_answer(command: u16, payload: &[u8]) -> bool {
    check_answer(command, payload).is_ok()
}

fn check_answer(command: u16, payload: &[u8]) -> Result<(), Refusal> {
    let request = command & 0x7FFF;
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| (n.first..=n.last).contains(&request))
    {
        return Err(Refusal::NeverSent(never.name));
    }
    let unknown_group = command & 0x8000 != 0 && !KNOWN_GROUPS.contains(&(request >> 8));
    let listed = ANSWERED.iter().any(|a| match a.command {
        Some(c) => c == command,
        None => unknown_group,
    });
    if !listed {
        return Err(Refusal::NotListed(command));
    }
    let known = match (command, payload) {
        (0x8500, [0x00, _, _, _, _])
        | (0x850C, [0x00, 0x01, 0x00])
        | (0x851C, [0x00, 0x00, 0x00])
        | (0x851D, [0x01])
        | (0x8204, [0x00, 0xF2] | [0x00 | 0x01, 0xF4]) => true,
        (0x8204, [0x00, 0xF4, text @ ..]) => {
            text == b"{}"
                || (text.starts_with(b"{\"cmd\":\"")
                    && matches!(super::json::cmd_of(text), super::json::Scan::Cmd(_)))
        }
        (_, [0x01]) => unknown_group,
        _ => false,
    };
    if known {
        Ok(())
    } else {
        Err(Refusal::Payload(command))
    }
}

/// Why `request` is not sent to `model`, if it changes something and is not: nothing of what follows
/// where the maker's list or two public sources open it ([`official`], [`TWO_SOURCES`], but for the [`BY_LINK`] rows); [`NOT_CONFIRMED`]
/// on an unconfirmed model, else [`GESTURES_NOT_NAMED`] for a gesture of a model not on
/// [`GESTURE_WRITES`], else [`HEARING_NOT_NAMED`] for the hearing profile of a model not on
/// [`HEARING_WRITES`], else [`DUAL_NOT_NAMED`] for dual connection on a model not on
/// [`DUAL_WRITES`], else the reason of the first [`OFF`] row that covers it, else that of a
/// [`BY_LINK`] row (no link is at hand here). The bitmap gate of a gesture, the hearing profile or
/// dual connection needs a link: only [`write_off_on_link`] has it.
#[must_use]
pub fn write_off(model: &OppoModel, request: &Request) -> Option<&'static str> {
    off_in(OFF, model, request).or_else(|| by_link(model, request).map(|row| row.reason))
}

/// [`write_off`] on a link where `link` is the command bitmap read on it (`None`: not read). A
/// [`BY_LINK`] row's switch answers differently: it is changed where the bitmap settles it, and
/// refused with [`CAPS_NOT_READ`], [`NO_SWITCH_SET`], [`CAPS_DISPUTED`], [`SPATIAL_BY_TYPE`] or
/// [`PHONE_3D`] where it does not; game mode also with [`CAPS_NOT_READ`] where the bitmap has no
/// byte for bit 41 or 49. A gesture is changed only where the bitmap lists gesture changes
/// (bit 3), else refused with [`GESTURES_CAPS_NOT_READ`] or [`NO_GESTURE_SET`]. The hearing profile is
/// changed only where it lists switch changes (bit 7: the source sends no command whose bit is
/// clear, derived-private: PN-OPPO-369), else refused with [`CAPS_NOT_READ`] (no bitmap, or none
/// that reaches bit 7) or [`NO_SWITCH_SET`]; dual connection too.
#[must_use]
pub fn write_off_on_link(
    model: &OppoModel,
    request: &Request,
    link: Option<&Capabilities>,
) -> Option<&'static str> {
    if let Some(reason) = off_in(OFF, model, request) {
        return Some(reason);
    }
    if let Request::Find(_) = request {
        // A handshake answer with no byte for bit 5 says nothing about it: no bitmap.
        return match link.filter(|caps| caps.covers(FIND)) {
            None => Some(FIND_CAPS_NOT_READ),
            Some(caps) if !caps.has_bit(FIND) => Some(NO_FIND),
            Some(_) => None,
        };
    }
    if let Request::SetGesture { .. } = request {
        return match link {
            None => Some(GESTURES_CAPS_NOT_READ),
            Some(caps) if !caps.has_bit(GESTURES) => Some(NO_GESTURE_SET),
            Some(_) => None,
        };
    }
    if let Request::SetFeatureSwitch(Feature::HearingProfile | Feature::DualConnection, _) = request
    {
        // A handshake answer with no byte for bit 7 says nothing about it: no bitmap.
        return match link.filter(|caps| caps.covers(SWITCH_SET)) {
            None => Some(CAPS_NOT_READ),
            Some(caps) if !caps.has_bit(SWITCH_SET) => Some(NO_SWITCH_SET),
            Some(_) => None,
        };
    }
    if let Request::SetBass { .. } = request {
        // Bit 38 lists the change in both forms. An answer that ends before it says nothing about it: that of a real realme
        // Buds Air 5 ends at bit 31, and it takes the change (rorcoder999/budtune 3c1c12f).
        let listed = link.filter(|caps| caps.covers(BASS_LEVEL));
        return listed.and_then(|caps| (!caps.has_bit(BASS_LEVEL)).then_some(NOT_LISTED));
    }
    let Some(row) = by_link(model, request) else {
        // The earbuds say what they take: a change nobody has tried goes out only where they list it.
        let said = link.filter(|caps| caps.covers(0) && listed_by_maker(model, request));
        return said.and_then(|caps| (!caps.allows(request.command())).then_some(NOT_LISTED));
    };
    // As above: an answer with no byte for bit 7 says nothing about it.
    let Some(caps) = link.filter(|caps| caps.covers(SWITCH_SET)) else {
        return Some(CAPS_NOT_READ);
    };
    if !caps.has_bit(SWITCH_SET) {
        return Some(NO_SWITCH_SET);
    }
    match row.feature {
        // `06` is the source's id where `0x0423` is absent; both readings of the bit must agree. An
        // answer with no byte for either bit says nothing about it: not read, never clear, except on
        // the models of `GAME_SHORT_BITMAP`.
        Feature::GameMode => {
            let reached = caps.covers(GAME_SOUND) && caps.covers(GAME_SOUND_DISPUTED);
            if !reached && !GAME_SHORT_BITMAP.contains(&model.product_id) {
                Some(CAPS_NOT_READ)
            } else {
                (caps.has_bit(GAME_SOUND) || caps.has_bit(GAME_SOUND_DISPUTED))
                    .then_some(CAPS_DISPUTED)
            }
        }
        Feature::SpatialAudio => {
            if caps.has_bit(SPATIAL_TYPE) {
                Some(SPATIAL_BY_TYPE)
            } else if caps.has_bit(BUDS_RENDER_3D) {
                None
            } else {
                Some(PHONE_3D)
            }
        }
        // No other switch is settled by the bitmap.
        Feature::InEarDetection
        | Feature::DualConnection
        | Feature::WindNoise
        | Feature::VocalEnhancement
        | Feature::HighRes
        | Feature::DynamicBass
        | Feature::AutoAnswer
        | Feature::HearingProfile => Some(row.reason),
    }
}

/// The [`BY_LINK`] row of the switch `request` changes on `model`, if any.
fn by_link(model: &OppoModel, request: &Request) -> Option<&'static ByLink> {
    let Request::SetFeatureSwitch(feature, _) = request else {
        return None;
    };
    BY_LINK
        .iter()
        .find(|row| row.feature == *feature && row.models.contains(&model.product_id))
}

/// Why nothing of `model` is changed at all ([`Target::Every`]); `None` for a model whose settings
/// each have their own answer ([`write_off`]).
#[must_use]
pub fn every_change_off(model: &OppoModel) -> Option<&'static str> {
    OFF.iter()
        .find(|o| o.what == Target::Every && o.models.contains(&model.product_id))
        .map(|o| o.reason)
}

/// Why the bass of `model` is not changed in this form (`tone`: one of three levels): a row of `offs` for everything of the
/// model, no such form, or no maker's list that has it.
fn bass_off(offs: &[Off], model: &OppoModel, tone: Option<Tone>) -> Option<&'static str> {
    let every = offs.iter().find(|o| {
        o.what == Target::Every && (o.models.is_empty() || o.models.contains(&model.product_id))
    });
    if let Some(row) = every {
        return Some(row.reason);
    }
    let form = if tone.is_some() {
        Bass::Tones
    } else {
        Bass::Level
    };
    let listed = BASS
        .iter()
        .any(|row| row.model == model.product_id && row.bass == form);
    (!listed).then_some(if model.is_unconfirmed() {
        NOT_CONFIRMED
    } else {
        NO_BASS
    })
}

/// [`write_off`] over the rows `offs`.
fn off_in(offs: &[Off], model: &OppoModel, request: &Request) -> Option<&'static str> {
    let target = match request {
        Request::SetFeatureSwitch(feature, _) => Some(Target::Switch(*feature)),
        Request::SetEqPreset(_) | Request::SetModelEqPreset(..) => Some(Target::Equalizer),
        Request::SetNoiseControl(_) => Some(Target::NoiseControl),
        Request::SetBass { tone, .. } => return bass_off(offs, model, *tone),
        Request::SetGesture { .. } => Some(Target::Gestures),
        Request::Handshake
        | Request::RegisterNotification
        | Request::ProductId
        | Request::Version
        | Request::Battery
        | Request::NoiseControl
        | Request::FeatureSwitches(_)
        | Request::EqPreset
        | Request::BassLevel
        | Request::BassTones
        | Request::Gestures
        | Request::CustomEqList
        | Request::Hosts => return None,
        Request::Find(_) => Some(Target::Find),
    };
    if opened(model, request) {
        return None;
    }
    if model.is_unconfirmed() && !read_back(model, request) {
        return Some(NOT_CONFIRMED);
    }
    if target == Some(Target::Gestures) && !GESTURE_WRITES.contains(&model.product_id) {
        return Some(GESTURES_NOT_NAMED);
    }
    if target == Some(Target::Switch(Feature::HearingProfile))
        && !HEARING_WRITES.contains(&model.product_id)
    {
        return Some(HEARING_NOT_NAMED);
    }
    if target == Some(Target::Find) && !FIND_WRITES.contains(&model.product_id) {
        return Some(FIND_NOT_NAMED);
    }
    if target == Some(Target::Switch(Feature::DualConnection))
        && !DUAL_WRITES.contains(&model.product_id)
    {
        return Some(DUAL_NOT_NAMED);
    }
    offs.iter()
        .find(|o| {
            (o.models.is_empty() || o.models.contains(&model.product_id))
                && (o.what == Target::Every || Some(o.what) == target)
        })
        .map(|o| o.reason)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod enco_buds_tests;
