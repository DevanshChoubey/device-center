//! What the keys and buttons of a device do: reading it, keeping a copy, changing one of them, putting it back.
//!
//! A wrong write can leave a person without a working button, so the rules are here and in the guard, not with the
//! caller:
//!
//! - [`change`] and [`restore`] need a [`KeyBackup`], and one comes only from a whole [`KeyReading`]. The caller
//!   stores the first one of each device and profile and never replaces it: it is what [`KeyChange::Original`] and
//!   [`restore`] go back to. It also holds when the device was written to, so it is stored again before a dialog
//!   runs.
//! - Before a change the dialog reads the whole map again. It writes only when a button that can be pressed still
//!   does the left click afterwards, and when what the key does now could be written back.
//! - After a change it reads the whole map again. Only what the device then says counts (rule H5). A write is never
//!   sent twice.
//!
//! Nothing here does I/O. Which models, and from which sources: `docs/research/input/remapping.md`.

use dc_core::input::InputField;
use dc_core::input_keys::{
    DeeperChange, DeeperKeys, DepthChange, DepthLimits, JobChange, KeyAction, KeyBinding,
    KeyChange, KeyDepth, KeyEnds, KeyJob, KeyJobs, KeyMap, KeyOffer, KeyPosition, MoreKeys,
    MouseFunction, PressDepth, RapidMove, RapidMoves, button_changes,
};
use dc_core::{ReadError, Timestamp};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::asus::buttons as asus;
use super::atk::buttons as atk;
use super::atk::has_buttons as has_atk_buttons;
use super::aula::buttons as aula;
use super::glorious::buttons as glorious;
use super::lamzu::buttons as lamzu;
use super::logitech::buttons as logitech;
use super::mchose::buttons as mchose;
use super::mchose_he;
use super::rapoo::buttons as rapoo;
use super::razer::buttons;
use super::razer::hall;
use super::rongyuan::keymap;
use super::steelseries::{analog, apex, buttons as steelseries};
use super::trial::Opened;
use super::via::he;
use super::via::keymap as via;
use super::via::letters;
use super::wooting;
pub use super::wooting::{WootingJobs, wooting_jobs};
use super::{Exchange, Family, Kind, Model, Plug};

mod profile;
pub use profile::{ProfileKey, change_selected_depths};

/// How long the memory of a device rests between two changes.
const REST_MS: i64 = 1_000;
/// The time [`MOST`] counts for.
const DAY_MS: i64 = 86_400_000;
/// The most changes in a day.
const MOST: usize = MOST_A_DAY as usize;
/// The same, to be told.
pub const MOST_A_DAY: u8 = 100;
/// The DPI that a button can switch to while it is held: every mouse that takes one has a sensor for all of them.
pub const HELD_DPI: std::ops::RangeInclusive<u16> = 100..=6400;

/// Whose places a backup has: the models of which something can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// Razer Basilisk V3 Pro.
    BasiliskV3Pro,
    /// Razer Basilisk V3 Pro 35K.
    BasiliskV3Pro35k,
    /// Razer Naga Pro.
    NagaPro,
    /// Razer Naga V2 Pro.
    NagaV2Pro,
    /// Razer Naga V3 Pro.
    NagaV3Pro,
    /// Razer Naga V2 `HyperSpeed`.
    NagaV2HyperSpeed,
    /// Razer Viper V3 Pro.
    ViperV3Pro,
    /// Razer Huntsman V2.
    HuntsmanV2,
    /// Razer `BlackWidow` V4 Pro 75%.
    BlackWidowV4Pro75,
    /// Another Razer mouse or keyboard, by the first of its USB product ids in our tables.
    Razer(u16),
    /// `SteelSeries` Aerox 9 Wireless, with its `WoW` Edition.
    Aerox9Wireless,
    /// `SteelSeries` Aerox 3 Wireless Gen 2.
    Aerox3WirelessGen2,
    /// `SteelSeries` Rival Pro.
    RivalPro,
    /// `SteelSeries` Rival 3 Gen 2.
    Rival3Gen2,
    /// `SteelSeries` Apex Pro TKL (2023).
    ApexProTkl2023,
    /// `SteelSeries` Apex Pro TKL Gen 3, with a cable.
    ApexProTklGen3,
    /// `SteelSeries` Apex Pro Gen 3, Apex Pro or Apex Pro TKL, by its USB product id.
    ApexPro(u16),
    /// A `RongYuan` keyboard, by the model id it gives itself.
    Keyboard(u32),
    /// A keyboard that speaks VIA. The map of one is not written to another, nor to one with other firmware.
    Via {
        /// USB vendor id.
        vendor: u16,
        /// USB product id.
        product: u16,
        /// The version of the protocol.
        version: u8,
        /// How many layers.
        layers: u8,
        /// How many rows a layer has.
        rows: u8,
        /// How many columns a row has.
        cols: u8,
    },
    /// An ATK, VXE or VGN mouse, by the two numbers it gives itself.
    Atk {
        /// Whether it speaks the second protocol, in which the numbers mean another mouse.
        second: bool,
        /// The first number.
        cid: u8,
        /// The second.
        mid: u32,
    },
    /// A stored profile of a Logitech mouse.
    Logitech {
        /// The name the mouse gives itself, as a number.
        name: u32,
        /// The format of its profiles.
        format: u8,
        /// How many bytes one has.
        size: u16,
        /// How many buttons it has.
        buttons: u8,
    },
    /// An MCHOSE mouse, by the number it gives itself.
    Mchose(u16),
    /// An ASUS mouse, by the USB product id of its cable.
    Asus(u16),
    /// An AULA mouse, by the USB product id of its cable.
    Aula(u16),
    /// A Glorious mouse, by the USB product id of its cable.
    Glorious(u16),
    /// A Rapoo mouse, by the USB product id of its cable.
    Rapoo(u16),
    /// A Lamzu or `WLmouse` mouse, by the USB ids of its cable.
    Lamzu {
        /// USB vendor id.
        vendor: u16,
        /// USB product id.
        product: u16,
    },
    /// A Wooting keyboard, by the first of the USB product ids of its model.
    Wooting(u16),
    /// An MCHOSE magnetic keyboard. The map of one model is not written to another.
    MchoseHe {
        /// USB vendor id.
        vendor: u16,
        /// USB product id.
        product: u16,
    },
}

/// Which module a layout belongs to.
fn family(layout: Layout) -> Family {
    match layout {
        Layout::BasiliskV3Pro
        | Layout::BasiliskV3Pro35k
        | Layout::NagaPro
        | Layout::NagaV2Pro
        | Layout::NagaV3Pro
        | Layout::NagaV2HyperSpeed
        | Layout::ViperV3Pro
        | Layout::HuntsmanV2
        | Layout::BlackWidowV4Pro75
        | Layout::Razer(_) => Family::Razer,
        Layout::Aerox9Wireless
        | Layout::Aerox3WirelessGen2
        | Layout::RivalPro
        | Layout::Rival3Gen2
        | Layout::ApexProTkl2023
        | Layout::ApexProTklGen3
        | Layout::ApexPro(_) => Family::SteelSeries,
        Layout::Keyboard(_) => Family::RongYuan,
        Layout::Via { .. } => Family::Via,
        Layout::Logitech { .. } => Family::Logitech,
        Layout::Atk { .. } => Family::Atk,
        Layout::Mchose(_) => Family::Mchose,
        Layout::Asus(_) => Family::Asus,
        Layout::Lamzu { .. } => Family::Lamzu,
        Layout::Rapoo(_) => Family::Rapoo,
        Layout::Glorious(_) => Family::Glorious,
        Layout::Aula(_) => Family::Aula,
        Layout::Wooting(_) => Family::Wooting,
        Layout::MchoseHe { .. } => Family::MchoseHe,
    }
}

/// What one place does in one layer, byte for byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawKey {
    /// 0 is the normal layer.
    pub layer: u8,
    /// The place in that layer.
    pub position: u8,
    /// The bytes the device gave. A keyboard gives two or four; the others are then 0.
    pub block: buttons::Block,
}

/// How far one key is pressed when it counts as pressed, as the keyboard counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawDepth {
    /// The place.
    pub position: u8,
    /// The depth, in the unit of the keyboard.
    pub count: u16,
    /// How many of that unit are a millimetre: a newer firmware can count in another.
    pub per_mm: u16,
    /// How the key reacts, as the keyboard has it. `None` in a copy from before this was kept; this app had never
    /// changed it then ([`KeyBackup::complete`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<u8>,
    /// How far it moves for rapid trigger, down and up, in the same unit. `None` as for [`Self::mode`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<[u16; 2]>,
    /// The number for letting go and the dead zone at the bottom, in the same unit. `None` in a copy from before this was kept, and for a
    /// keyboard that is not asked for it or does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<[u16; 2]>,
    /// The dead zone at the top, in the same unit. `None` where it is not asked for: only where the person tries it or opened it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<u8>,
    /// What belongs to its second job. `None` in a copy from before this was kept, and for a model of which that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<RawJob>,
    /// What belongs to a key that does several things by depth, on a model that is asked for it. `None` as for [`Self::job`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deep: Option<RawDeep>,
}

/// What a keyboard holds for a key that does several things by depth, whether it does or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawDeep {
    /// The first point, in the unit of the depth. The second one is the depth itself.
    pub first: u16,
    /// What happens at the four moments, for each of four keys.
    pub does: [u8; 4],
    /// The third and the fourth key, as the keyboard has a key. The first is what the key does, the second what a tap types.
    pub types: [[u8; 4]; 2],
}

/// What a keyboard holds for the second job of a key, whether it has one or not. Which one it has is in [`RawDepth::mode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawJob {
    /// The place of the other key of a pair.
    pub partner: u8,
    /// How long a tap is at most, in hundredths of a second.
    pub hold: u8,
    /// What a tap types, as the keyboard has a key.
    pub tap: [u8; 4],
}

/// Gives a copy what it lacks, as the device has it `now`, unless another copy says something else. Whether it got something.
fn fill<T: Copy + PartialEq>(
    lacks: &mut Option<T>,
    now: Option<T>,
    others: impl Iterator<Item = Option<T>>,
) -> bool {
    if lacks.is_some() {
        return false;
    }
    let mut others = others.flatten();
    *lacks = now.filter(|now| others.all(|other| other == *now));
    lacks.is_some()
}

impl RawDepth {
    /// Whether both say the same but for the second job.
    pub(super) fn is_but_for_the_job(&self, other: &Self) -> bool {
        let mode = |d: &Self| d.mode.map(keymap::is_rapid);
        let all = |d: &Self| {
            (
                d.position,
                d.count,
                d.per_mm,
                mode(d),
                d.steps,
                d.ends,
                d.top,
            )
        };
        all(self) == all(other)
            && self.job.is_some() == other.job.is_some()
            && self.deep == other.deep
    }

    /// Whether both say the same, as far as both say it.
    #[must_use]
    pub fn agrees(&self, other: &Self) -> bool {
        let modes = self.mode.zip(other.mode);
        let steps = self.steps.zip(other.steps);
        let jobs = self.job.zip(other.job);
        let ends = self.ends.zip(other.ends);
        (self.position, self.count, self.per_mm) == (other.position, other.count, other.per_mm)
            && modes.is_none_or(|(a, b)| a == b)
            && steps.is_none_or(|(a, b)| a == b)
            && jobs.is_none_or(|(a, b)| a == b)
            && ends.is_none_or(|(a, b)| a == b)
            && self.top.zip(other.top).is_none_or(|(a, b)| a == b)
            && self.deep.zip(other.deep).is_none_or(|(a, b)| a == b)
    }
}

/// All a device said of its keys. Only a dialog makes one, and only of answers it checked.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one device"
)]
pub struct KeyReading {
    /// Whose places they are; `None` for a model whose keys are only read.
    pub(super) layout: Option<Layout>,
    /// What each place does. The profile is 0 for a mouse that was asked what it does now and not where that is
    /// stored.
    pub map: KeyMap,
    /// The places, in the order they are shown.
    pub offers: Vec<KeyOffer>,
    /// How far magnetic keys are pressed. A key is missing when its depth is no whole number of hundredths of a
    /// millimetre; empty when it has no such keys.
    pub depths: Vec<KeyDepth>,
    /// The depths it takes; `None` when depths are only read.
    pub limits: Option<DepthLimits>,
    /// Whether keys can be changed because two separate sources say how, and nobody was seen to change one on this
    /// model.
    pub not_tried: bool,
    /// Why no key is changed in what it does, where only how the keys react is.
    pub fixed: Option<&'static str>,
    /// Whether rapid trigger is changed only while some key has it, and one always keeps it: such a keyboard has a switch for all
    /// keys, too, which it does not tell.
    pub rapid_needs_one: bool,
    /// Whether the number for letting go can be changed: the person opened that with a trial.
    pub let_go: bool,
    /// The same for the dead zone at the top.
    pub top: bool,
    /// The farthest a key can be set to move for rapid trigger, where that is less than the rest of this program knows; 0 on a keyboard without
    /// rapid trigger.
    pub farthest_move: Option<PressDepth>,
    /// Whether there is one distance for rapid trigger, the same down and up.
    pub one_move: bool,
    /// What a key can do besides.
    pub more: MoreKeys,
    /// The same for what the buttons of a mouse do in its second layer, when somebody was seen to change one in the
    /// first.
    pub layer_not_tried: bool,
    /// Whether the second layer of a mouse is left alone because mice of its kind answered with the first instead.
    pub layer_unsure: bool,
    /// The same for turning a key off and for media keys, when somebody was only seen to put another key on one.
    pub media_not_tried: bool,
    /// What a button of this mouse can do to the mouse itself, in the order it is shown. One that takes a DPI takes
    /// any of [`HELD_DPI`], not only those that are here.
    pub functions: Vec<MouseFunction>,
    /// The same as [`Self::not_tried`] for how far a key is pressed.
    pub depths_not_tried: bool,
    /// The same for rapid trigger.
    pub rapid_not_tried: bool,
    /// The second jobs that a key of this keyboard can get.
    pub jobs: KeyJobs,
    /// The keys that have one, where it counts by letter; otherwise [`Self::depths`] says it.
    pub letter_jobs: Vec<(KeyPosition, KeyJob)>,
    /// `false` when a change is lost once the device is switched off or unplugged.
    pub kept: bool,
    /// The firmware version, of a device that was asked for it with its keys: two bytes, `0306` is 3.06.
    pub firmware: Option<u16>,
    /// The whole map in bytes; empty when it cannot be written back.
    pub(super) raw: Vec<RawKey>,
    /// Every depth in the unit of the keyboard; empty when none was read.
    pub(super) raw_depths: Vec<RawDepth>,
    /// The whole stored profile of a Logitech mouse, which is stored as one piece; the keys that the buttons of an ATK
    /// mouse press; how the magnetic keys of a Keychron keyboard react, or its pairs of keys; empty for others.
    pub(super) stored: Vec<u8>,
    /// What a Logitech mouse calls itself; empty for others.
    pub(super) name: String,
}

/// How a key reacts, and its two distances for rapid trigger, as the keyboard has them.
type Reacts = (Option<u8>, Option<[u16; 2]>);

impl KeyReading {
    /// Whose places it has; `None` when nothing of it can be written back.
    #[must_use]
    pub fn whose(&self) -> Option<Layout> {
        self.layout
    }

    /// The whole map in bytes, as it was read; empty when it cannot be written back.
    #[must_use]
    pub fn raw_keys(&self) -> &[RawKey] {
        &self.raw
    }

    /// The saved whole-keyboard depth and range on a version 5 Keychron profile.
    #[must_use]
    pub fn profile_depth(&self) -> Option<(PressDepth, DepthLimits)> {
        he::profile_depth(via::ids(self.layout?)?, &self.stored)
    }

    /// What magnetic keys said about rapid trigger and the bottom of their way, for a report: the firmware, then the mode, both distances as they were
    /// read, and the keys that have them. Nothing about what the keys do. `None` without such keys.
    #[must_use]
    pub fn rapid_report(&self) -> Option<Vec<String>> {
        let per_mm = self.raw_depths.first()?.per_mm;
        let [major, minor] = self.firmware?.to_be_bytes();
        let mut lines = vec![format!(
            "firmware {major:X}.{minor:02X}, {per_mm} counts are a millimetre"
        )];
        let groups = self.grouped(|d| (d.mode, d.steps));
        lines.extend(groups.iter().map(|((mode, steps), keys): &(Reacts, _)| {
            let mode = mode.map_or_else(|| "--".to_owned(), |m| format!("{m:02X}"));
            let steps = steps.map_or_else(
                || "not read".to_owned(),
                |[press, release]| format!("{press} and {release}"),
            );
            format!("mode {mode}, distances {steps}: {}", keys.join(" "))
        }));
        // What counts at the bottom, where that was read.
        let groups = self.grouped(|d| d.ends);
        lines.extend(groups.iter().filter_map(|(ends, keys)| {
            let [release, bottom] = (*ends)?;
            let keys = keys.join(" ");
            Some(format!("letting go {release}, dead zone {bottom}: {keys}"))
        }));
        Some(lines)
    }

    /// The names of the keys that say the same, in the order they were read.
    fn grouped<T: PartialEq>(&self, what: impl Fn(&RawDepth) -> T) -> Vec<(T, Vec<&str>)> {
        let mut groups: Vec<(T, Vec<&str>)> = Vec::new();
        for depth in &self.raw_depths {
            let same = what(depth);
            let mut names = self.offers.iter();
            let name = names.find(|o| o.position == depth.position.into());
            let name = name.map_or("?", |o| o.name.as_str());
            if let Some((_, keys)) = groups.iter_mut().find(|(s, _)| *s == same) {
                keys.push(name);
            } else {
                groups.push((same, vec![name]));
            }
        }
        groups
    }
}

/// The whole map of one profile, as the device reported it.
///
/// It can be stored: what is read back in is checked, and refused when it is not a whole map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct KeyBackup {
    layout: Layout,
    profile: u8,
    keys: Vec<RawKey>,
    /// How far each key is pressed; empty for a device that does not measure it.
    depths: Vec<RawDepth>,
    /// As in [`KeyReading`].
    stored: Vec<u8>,
    /// The keys as the device had them after the last change it confirmed. Only for a device that does not say which
    /// profile it uses; empty before the first.
    left: Vec<RawKey>,
    /// The keys that were asked for since, which it may or may not have taken.
    tried: Vec<RawKey>,
    /// When the device was written to, in the last day.
    written: Vec<Timestamp>,
    /// The buttons whose original is not known: they played a macro of this app when the copy was made.
    unknown: Vec<KeyPosition>,
    /// The keys whose number for letting go was set from here: only of those it goes back.
    let_go: Vec<u8>,
    /// The same for the dead zone at the top.
    tops: Vec<u8>,
    /// As [`KeyBackup::is_cut_off`].
    cut_off: bool,
    /// As [`KeyBackup::unfinished`].
    unfinished: Vec<KeyPosition>,
}

/// A list of keys, also as one key alone, which an older file has.
fn one_or_many<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<KeyPosition>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Kept {
        One(KeyPosition),
        Many(Vec<KeyPosition>),
    }
    Ok(match Kept::deserialize(from)? {
        Kept::One(key) => vec![key],
        Kept::Many(keys) => keys,
    })
}

/// [`KeyBackup`] in a file.
#[derive(Serialize, Deserialize)]
struct Stored {
    layout: Layout,
    profile: u8,
    keys: Vec<RawKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    depths: Vec<RawDepth>,
    #[serde(
        default,
        rename = "profile_bytes",
        skip_serializing_if = "Vec::is_empty"
    )]
    bytes: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    left: Vec<RawKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tried: Vec<RawKey>,
    written: Vec<Timestamp>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unknown: Vec<KeyPosition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    let_go: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tops: Vec<u8>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    cut_off: bool,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "one_or_many"
    )]
    unfinished: Vec<KeyPosition>,
}

/// Whether such a device has several profiles and is not asked which it uses: no two sources have a question for it.
fn is_silent(layout: Layout) -> bool {
    apex::has(layout)
}

/// Whether what was left there can be of the same device as a copy with these keys.
fn is_after(layout: Layout, keys: &[RawKey], left: &[RawKey], tried: &[RawKey]) -> bool {
    let place = |k: &RawKey| (k.layer, k.position);
    let known = |k: &RawKey| keys.iter().any(|b| place(b) == place(k));
    let whole = left.is_empty() || left.iter().map(place).eq(keys.iter().map(place));
    let none = left.is_empty() && tried.is_empty();
    whole && tried.len() <= MOST && tried.iter().all(known) && (none || is_silent(layout))
}

/// How the keys of a copy react. Older versions had fewer words for the second jobs; where the bytes say them all, they count.
fn by_the_bytes(layout: Layout, bytes: &[u8], depths: Vec<RawDepth>) -> Vec<RawDepth> {
    match family(layout) {
        Family::Via if via::ids(layout).is_some_and(he::is) => {
            he::depths_of(bytes).unwrap_or(depths)
        }
        Family::Wooting => wooting::depths_of(bytes).unwrap_or(depths),
        Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Mchose
        | Family::MchoseHe
        | Family::Asus
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Aula
        | Family::Via
        | Family::Lamzu
        | Family::Glorious => depths,
    }
}

/// Whether a copy of such a device has bytes beside its keys.
fn has_bytes(layout: Layout) -> bool {
    matches!(
        family(layout),
        Family::Logitech
            | Family::Atk
            | Family::Via
            | Family::Razer
            | Family::Wooting
            | Family::MchoseHe
            | Family::Aula
    ) || matches!(layout, Layout::ApexPro(_))
}

impl TryFrom<Stored> for KeyBackup {
    type Error = NotChanged;

    fn try_from(stored: Stored) -> Result<Self, Self::Error> {
        let Stored {
            layout,
            profile,
            keys,
            depths,
            bytes,
            left,
            tried,
            written,
            unknown,
            let_go,
            tops,
            cut_off,
            unfinished,
        } = stored;
        let whole = match family(layout) {
            Family::Razer
                if let Layout::Razer(product) = layout
                    && hall::has(product) =>
            {
                hall::is_whole(product, profile, &bytes, &depths)
                    && buttons::has_every_key(product, &keys)
            }
            Family::Razer => {
                depths.is_empty() && bytes.is_empty() && buttons::is_whole(layout, profile, &keys)
            }
            Family::RongYuan => keymap::is_whole(layout, profile, &keys, &depths),
            Family::Via => via::is_whole(layout, profile, &keys, &bytes, &depths),
            Family::Logitech => {
                depths.is_empty() && logitech::is_whole(layout, profile, &keys, &bytes)
            }
            Family::SteelSeries if let Layout::ApexPro(product) = layout => {
                analog::is_whole(product, profile, &keys, &bytes, &depths)
            }
            Family::SteelSeries if apex::has(layout) => {
                depths.is_empty() && apex::is_whole(profile, &keys)
            }
            Family::SteelSeries => {
                depths.is_empty() && steelseries::is_whole(layout, profile, &keys)
            }
            Family::Atk => depths.is_empty() && atk::is_whole(layout, profile, &keys, &bytes),
            Family::Mchose => depths.is_empty() && mchose::is_whole(layout, profile, &keys),
            Family::Asus => depths.is_empty() && asus::is_whole(layout, profile, &keys),
            Family::Lamzu => depths.is_empty() && lamzu::is_whole(layout, profile, &keys),
            Family::Rapoo => depths.is_empty() && rapoo::is_whole(layout, profile, &keys),
            Family::Glorious => depths.is_empty() && glorious::is_whole(layout, profile, &keys),
            Family::Aula => depths.is_empty() && aula::is_whole(layout, profile, &keys, &bytes),
            Family::Wooting => wooting::is_whole(profile, &keys, &bytes, &depths),
            Family::MchoseHe => mchose_he::is_whole(profile, &keys, &bytes, &depths),
            Family::Corsair | Family::CorsairNxp | Family::Ninjutso => false,
        };
        let depths = by_the_bytes(layout, &bytes, depths);
        let whole = whole && (has_bytes(layout) || bytes.is_empty());
        let whole = whole && is_after(layout, &keys, &left, &tried);
        if !whole
            || written.len() > MOST
            || unknown.len().max(let_go.len()).max(tops.len()) > keys.len()
        {
            return Err(NotChanged::BadBackup);
        }
        Ok(Self {
            layout,
            profile,
            keys,
            depths,
            stored: bytes,
            left,
            tried,
            written,
            unknown,
            let_go,
            tops,
            cut_off,
            unfinished,
        })
    }
}

impl From<KeyBackup> for Stored {
    fn from(backup: KeyBackup) -> Self {
        Self {
            layout: backup.layout,
            profile: backup.profile,
            keys: backup.keys,
            depths: backup.depths,
            bytes: backup.stored,
            left: backup.left,
            tried: backup.tried,
            written: backup.written,
            unknown: backup.unknown,
            let_go: backup.let_go,
            tops: backup.tops,
            cut_off: backup.cut_off,
            unfinished: backup.unfinished,
        }
    }
}

impl KeyBackup {
    /// The original saved whole-keyboard depth when it can be put back exactly.
    #[must_use]
    pub fn original_profile_depth(&self) -> Option<PressDepth> {
        he::profile_depth(self.via_ids()?, &self.stored).map(|(depth, _)| depth)
    }

    /// The profile it is of.
    #[must_use]
    pub fn profile(&self) -> u8 {
        self.profile
    }

    /// The bytes of every place, in the order they were read.
    #[must_use]
    pub fn keys(&self) -> &[RawKey] {
        &self.keys
    }

    /// The place of one of [`Self::keys`], as an offer has it.
    #[must_use]
    pub fn position_of(&self, key: &RawKey) -> KeyPosition {
        match family(self.layout) {
            Family::Via => via::position(self.layout, key),
            Family::Razer => buttons::place(self.layout, key),
            Family::Logitech => KeyPosition::in_layer(key.layer, key.position),
            Family::SteelSeries if matches!(self.layout, Layout::ApexPro(_)) => {
                KeyPosition::in_layer(key.layer, key.position)
            }
            Family::RongYuan
            | Family::SteelSeries
            | Family::Corsair
            | Family::CorsairNxp
            | Family::Asus
            | Family::Lamzu
            | Family::Rapoo
            | Family::Ninjutso
            | Family::Glorious
            | Family::Aula
            | Family::Atk
            | Family::Mchose
            | Family::Wooting
            | Family::MchoseHe => key.position.into(),
        }
    }

    /// What its places did, in every layer. For looking whether a key is in use, also on a device that is away.
    #[must_use]
    pub fn actions(&self) -> Vec<KeyAction> {
        match meaning(self.layout) {
            Meaning::Via => {
                let all = via::changed(self.layout, &self.keys);
                all.into_iter().map(|b| b.action).collect()
            }
            Meaning::Of(did) => self.keys.iter().map(|k| did(k.block)).collect(),
            Meaning::Unknown => Vec::new(),
        }
    }

    /// How far each key was pressed, in the order they were read.
    #[must_use]
    pub fn depths(&self) -> &[RawDepth] {
        &self.depths
    }

    /// Gives these places the mode and the bytes of a second job that a trial found there.
    pub(super) fn with_jobs(&mut self, old: &[(u8, u8, RawJob)]) {
        for (place, mode, job) in old {
            let mut depths = self.depths.iter_mut();
            if let Some(depth) = depths.find(|d| d.position == *place) {
                (depth.mode, depth.job) = (Some(*mode), Some(*job));
            }
        }
    }

    /// The keys whose number for letting go was set from here.
    pub(super) fn let_go(&self) -> &[u8] {
        &self.let_go
    }

    /// The keys whose dead zone at the top was set from here.
    pub(super) fn tops(&self) -> &[u8] {
        &self.tops
    }

    /// Gives this place the depth and the dead zone at the top that a trial found there, to go back.
    pub(super) fn with_top(&mut self, place: u8, count: u16, top: u8) {
        note(&mut self.tops, &[place.into()]);
        let mut depths = self.depths.iter_mut();
        if let Some(depth) = depths.find(|d| d.position == place) {
            (depth.count, depth.top) = (count, Some(top));
        }
    }

    /// Gives this place the number for letting go that a trial found there, to go back.
    pub(super) fn with_release(&mut self, place: u8, count: u16) {
        note(&mut self.let_go, &[place.into()]);
        let mut depths = self.depths.iter_mut();
        if let Some(depth) = depths.find(|d| d.position == place) {
            depth.ends = depth.ends.map(|[_, bottom]| [count, bottom]);
        }
    }

    /// Whether it is from before something was kept that `reading` has: how each key reacts, how far it moves for rapid trigger, or
    /// what belongs to its second job. Of a Razer keyboard: what its keys do while Fn is held.
    #[must_use]
    pub fn lacks(&self, reading: &KeyReading) -> bool {
        if self.via_ids().is_some() && he::has_slots(&self.stored) {
            return false;
        }
        if self.has_profile_default() && he::has_slots(&reading.stored) {
            return true;
        }
        if family(self.layout) == Family::MchoseHe && self.lacks_layer(reading) {
            return true;
        }
        let jobs = reading.raw_depths.iter().any(|d| d.job.is_some());
        let ends = reading.raw_depths.iter().any(|d| d.ends.is_some());
        let tops = reading.raw_depths.iter().any(|d| d.top.is_some());
        let deep = reading.raw_depths.iter().any(|d| d.deep.is_some());
        let lacks = |d: &RawDepth| {
            d.mode.is_none()
                || d.steps.is_none()
                || (jobs && d.job.is_none())
                || (ends && d.ends.is_none())
                || (tops && d.top.is_none())
                || (deep && d.deep.is_none())
        };
        let none = self.depths.is_empty() && !reading.raw_depths.is_empty();
        let layer = || buttons::second_layer(self.layout, &self.keys, &reading.raw, &[]);
        let razer = family(self.layout) == Family::Razer;
        let pairs = self.stored.is_empty() && !reading.stored.is_empty();
        let apex = matches!(self.layout, Layout::ApexPro(_));
        let rest = || hall::completed(self.layout, &self.stored, &reading.stored).is_some();
        (razer && (!layer().is_empty() || rest()))
            || (apex && analog::adds(&self.stored, &reading.stored, &[]).is_some())
            || self.depths.iter().any(lacks)
            || ((none || pairs) && family(self.layout) == Family::Via)
    }

    /// The keys of changes that the keyboard did not confirm; they may have been cut off and left another way than asked.
    #[must_use]
    pub fn unfinished(&self) -> &[KeyPosition] {
        &self.unfinished
    }

    /// Notes which keys a change is about to be made of and are not known to be whole; none when all are.
    pub fn set_unfinished(&mut self, keys: Vec<KeyPosition>) {
        self.unfinished = keys;
    }

    /// Whether this copy of an MCHOSE keyboard does not say which keys it is of, so that no key is changed against it.
    #[must_use]
    pub fn has_no_keys_of(&self, reading: &KeyReading) -> bool {
        family(self.layout) == Family::MchoseHe && self.lacks_layer(reading)
    }

    /// Whether this is a copy of an MCHOSE keyboard from before it was kept which layer its keys are of.
    fn lacks_layer(&self, reading: &KeyReading) -> bool {
        !mchose_he::has_layer(&self.stored) && mchose_he::has_layer(&reading.stored)
    }

    /// For a new copy of the keys of the other layer of a profile that `older` is a copy of: how the keys react and the slots are of the
    /// whole profile, so they are as `older` has them. Only an MCHOSE keyboard keeps a copy for each layer.
    pub fn take_profile_of(&mut self, older: &Self) -> bool {
        if family(self.layout) != Family::MchoseHe || self.layout != older.layout {
            return false;
        }
        let Some(whole) = mchose_he::joined(&self.stored, &older.stored) else {
            return false;
        };
        (self.stored, self.keys, self.depths) = whole;
        true
    }

    /// Adds how each key reacts, and how far it moves for that, to a copy from before that was kept, from the first reading after it. With this copy
    /// nothing of ours changed it in between: without it, no such change is made. With one of `others`, the copies of
    /// such devices under other names, it can have been: what is not as in all of those that say it stays unknown.
    /// Whether something was added.
    pub fn complete(&mut self, reading: &KeyReading, others: &[&Self]) -> bool {
        if Some(self.layout) != reading.layout || self.profile != reading.map.profile {
            return false;
        }
        if family(self.layout) == Family::MchoseHe && self.lacks_layer(reading) {
            // Its keys can be those of the other layer: they are taken from now, before any is changed with this copy. Not where
            // another copy of such a keyboard under another name, made for this layer, has other keys: they can have been changed there.
            let mut same = others.iter().filter(|o| {
                o.layout == self.layout && o.profile == self.profile && !o.lacks_layer(reading)
            });
            if !same.all(|o| o.keys == reading.raw) {
                return false;
            }
            let Some(whole) = mchose_he::joined(&reading.stored, &self.stored) else {
                return false;
            };
            (self.stored, self.keys, self.depths) = whole;
            return true;
        }
        if family(self.layout) == Family::Razer {
            let same = |o: &&&Self| o.layout == self.layout && o.profile == self.profile;
            let others = others.iter().filter(same);
            let others: Vec<&[RawKey]> = others.map(|o| &*o.keys).collect();
            let new = buttons::second_layer(self.layout, &self.keys, &reading.raw, &others);
            if !new.is_empty() {
                self.keys.extend(&new);
                return true;
            }
            // Whether an app of ours wrote the stored profile of this keyboard under another name, such a copy knows: then nobody can say what it had.
            let written = others.is_empty();
            let whole = hall::completed(self.layout, &self.stored, &reading.stored);
            if let Some(whole) = whole.filter(|_| written) {
                self.stored = whole;
                return true;
            }
        }
        if let Layout::ApexPro(_) = self.layout {
            // It did not answer about the second press and the guard when the copy was made, so they were never changed from here with this one.
            // With another one they can have been.
            let told = others.iter().filter(|o| o.layout == self.layout);
            let same = |o: &Self| deeper_before(o).is_none_or(|had| Some(had) == deeper(reading));
            let adds = analog::adds(&self.stored, &reading.stored, &reading.raw);
            if let Some((stored, keys)) = adds.filter(|_| told.copied().all(same)) {
                self.stored = stored;
                self.keys.extend(keys);
                return true;
            }
            return false;
        }
        if self.via_ids().is_some()
            && !self.stored.is_empty()
            && (he::has_slots(&self.stored) || he::has_slots(&reading.stored))
        {
            return self.complete_profile(reading, others);
        }
        if family(self.layout) == Family::Via && self.depths.is_empty() && self.stored.is_empty() {
            // Its keys told nothing when the copy was made. Without another copy that does, they were never changed from here.
            let told = others.iter().filter(|o| o.layout == self.layout);
            if !told.clone().all(|o| o.stored.is_empty()) {
                return false;
            }
            self.depths.clone_from(&reading.raw_depths);
            self.stored.clone_from(&reading.stored);
            return !self.stored.is_empty();
        }
        let mut added = false;
        for depth in &mut self.depths {
            let place = depth.position;
            let mut now = reading.raw_depths.iter();
            let Some(now) = now.find(|n| n.position == place) else {
                continue;
            };
            let then = || {
                let same = others.iter();
                let same = same.filter(|o| o.layout == self.layout && o.profile == self.profile);
                same.flat_map(|o| &o.depths).filter(|d| d.position == place)
            };
            added |= fill(&mut depth.mode, now.mode, then().map(|d| d.mode));
            added |= fill(&mut depth.steps, now.steps, then().map(|d| d.steps));
            added |= fill(&mut depth.job, now.job, then().map(|d| d.job));
            added |= fill(&mut depth.ends, now.ends, then().map(|d| d.ends));
            added |= fill(&mut depth.top, now.top, then().map(|d| d.top));
            added |= fill(&mut depth.deep, now.deep, then().map(|d| d.deep));
        }
        added
    }

    /// What the keys do is the same in all profiles of a keyboard with VIA; only how magnetic keys react is not. So the first copy of
    /// a profile takes what they did from that of `other`, which is older. Whether it did.
    pub fn takes_keys_of(&mut self, other: &Self) -> bool {
        let same = family(self.layout) == Family::Via && self.layout == other.layout;
        let another = same && self.profile != other.profile;
        if another {
            self.keys.clone_from(&other.keys);
        }
        another
    }

    /// Keeps what the device has after a change it confirmed, for one that does not say which profile it uses. Whether
    /// that is to be stored.
    pub fn confirm(&mut self, reading: &KeyReading) -> bool {
        let ours = Some(self.layout) == reading.layout && !self.is_other(&reading.raw);
        if !is_silent(self.layout) || !ours {
            return false;
        }
        if self.tried.is_empty() && self.left == reading.raw {
            return false;
        }
        self.left.clone_from(&reading.raw);
        self.tried.clear();
        true
    }

    /// Notes that this key is asked for, before that goes out.
    pub(super) fn ask(&mut self, new: RawKey) {
        if !is_silent(self.layout) || self.tried.contains(&new) {
            return;
        }
        if self.tried.len() >= MOST {
            self.tried.remove(0);
        }
        self.tried.push(new);
    }

    /// Whether a device that does not say which profile it uses has a key that does neither what it does in this copy
    /// nor what this app made of it: the keys can be those of another profile, which has no copy.
    pub(super) fn is_other(&self, now: &[RawKey]) -> bool {
        let ours = |k: &RawKey| [&self.left, &self.tried].iter().any(|of| of.contains(k));
        is_silent(self.layout) && !buttons::differing(now, &self.keys).iter().all(ours)
    }

    /// The whole stored profile of a Logitech mouse, or the keys that the buttons of an ATK mouse press, byte for byte;
    /// empty for others.
    #[must_use]
    pub fn stored(&self) -> &[u8] {
        &self.stored
    }

    /// Counts a change now.
    ///
    /// # Errors
    /// [`NotChanged::TooOften`].
    pub(super) fn count(&mut self, now: Timestamp) -> Result<(), NotChanged> {
        if !self.rested(now) {
            return Err(NotChanged::TooOften);
        }
        self.note(now);
        Ok(())
    }

    /// Whose places it has.
    pub(super) fn layout(&self) -> Layout {
        self.layout
    }

    /// The bytes of one place in the normal layer.
    pub(super) fn block(&self, position: u8) -> Option<buttons::Block> {
        self.block_in(0, position)
    }

    /// The bytes of one place.
    pub(super) fn block_in(&self, layer: u8, position: u8) -> Option<buttons::Block> {
        let mut keys = self.keys.iter();
        keys.find(|k| k.layer == layer && k.position == position)
            .map(|k| k.block)
    }

    /// Forgets writes that are more than a day old, and notes one now.
    pub(super) fn note(&mut self, now: Timestamp) {
        self.written.retain(|t| since(*t, now) < DAY_MS);
        if self.written.len() >= MOST {
            self.written.remove(0);
        }
        self.written.push(now);
    }

    /// Notes that the originals of these buttons are not known. Whether that is news.
    pub fn mark_unknown(&mut self, buttons: &[KeyPosition]) -> bool {
        let before = self.unknown.len();
        for button in buttons {
            if !self.unknown.contains(button) {
                self.unknown.push(*button);
            }
        }
        self.unknown.len() != before
    }

    /// Whether a change of several keys was begun and its end was not seen. The keyboard stores only with the last of its reports,
    /// so what it says then may not be in effect. The next change of depths stores it.
    #[must_use]
    pub fn is_cut_off(&self) -> bool {
        self.cut_off
    }

    /// The keyboard was read after a change of several keys, or nothing of it was sent.
    pub fn round_ended(&mut self) {
        self.cut_off = false;
    }

    /// The buttons whose original is not known.
    #[must_use]
    pub fn unknown(&self) -> &[KeyPosition] {
        &self.unknown
    }

    /// Whether it was written to so lately that the next change has to wait a moment.
    #[must_use]
    pub fn must_rest(&self, now: Timestamp) -> bool {
        let just_now = |t: &Timestamp| (0..REST_MS).contains(&since(*t, now));
        self.written.iter().any(just_now)
    }

    /// Whether so many more changes are allowed today.
    pub(super) fn has_left(&self, changes: usize, now: Timestamp) -> bool {
        let today = self.written.iter().filter(|t| since(**t, now) < DAY_MS);
        today.count().saturating_add(changes) <= MOST
    }

    /// Whether the memory may be written to now. A time that is still to come (the clock was set back) counts for
    /// the day and not for the rest.
    fn rested(&self, now: Timestamp) -> bool {
        self.has_left(1, now) && !self.must_rest(now)
    }
}

/// Adds the places of `positions` to those that something was set for from here.
fn note(list: &mut Vec<u8>, positions: &[KeyPosition]) {
    for position in positions {
        let place = u8::try_from(position.0).ok();
        let new = place.filter(|p| !list.contains(p));
        list.extend(new);
    }
}

fn since(then: Timestamp, now: Timestamp) -> i64 {
    now.as_millis().saturating_sub(then.as_millis())
}

/// What [`restore`] writes, and in which order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePlan {
    /// The writes. After each of them a button of a mouse that can be pressed does the left click.
    pub writes: Vec<RawKey>,
    /// The depths that are written, after the keys.
    pub depths: Vec<RawDepth>,
    /// The places whose rapid trigger is turned on or off again, after the depths.
    pub rapid: Vec<(KeyPosition, bool)>,
    /// The places whose distances for rapid trigger go back, with those.
    pub steps: Vec<RawDepth>,
    /// The places whose dead zone at the bottom goes back.
    pub ends: Vec<RawDepth>,
    /// The places whose dead zone at the top goes back.
    pub tops: Vec<RawDepth>,
    /// Places that differ from the backup and stay as they are: no two sources show that they can be written.
    pub left_out: Vec<KeyPosition>,
}

/// Why nothing was sent that changes the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NotChanged {
    /// The keys of this model cannot be changed here.
    #[error("the keys of this device cannot be changed here")]
    Model,
    /// The model has no such key.
    #[error("this device has no such key")]
    NoSuchKey,
    /// This key cannot be changed.
    #[error("{0}")]
    ReadOnly(&'static str),
    /// The backup is of another model.
    #[error("the backup is of another device")]
    OtherDevice,
    /// The backup is of another profile than the one in use.
    #[error("the device uses another profile than the one in the backup")]
    OtherProfile,
    /// The device does not say which profile it uses, and its keys are neither those of the backup nor what was made of
    /// them here.
    #[error(
        "the keys are neither as in the backup nor as they were left; another profile can be in use"
    )]
    OtherKeys,
    /// The backup is not a whole map.
    #[error("the backup is not complete")]
    BadBackup,
    /// No button would do the left click any more.
    #[error("no button would be left for the left click")]
    LeftClick,
    /// No button would do the right click any more.
    #[error("no button would be left for the right click")]
    RightClick,
    /// What the key does now, or did in the backup, could not be written back.
    #[error("what this key does could not be put back later")]
    NoWayBack,
    /// The keyboard's own map does not look like the one this app has for the model.
    #[error("the keys of this keyboard are not where they are expected")]
    OtherPlaces,
    /// The keyboard does not take this depth.
    #[error("the keyboard does not take this depth")]
    Depth,
    /// How far the key has to move for rapid trigger is nothing the sources know.
    #[error("how far this key must move for rapid trigger is not a distance this app knows")]
    Steps,
    /// The keyboard has no such function for a key.
    #[error("this key or button cannot do this")]
    NotPossible,
    /// What the key did before is not known: the copy was made while it played a macro of this app.
    #[error("what this button did before is not known; choose something else for it")]
    NoOriginal,
    /// The macro that the button was to get is not in the mouse any more.
    #[error("the macro is not in this mouse any more, so the button was not changed")]
    MacroGone,
    /// The macro that the button is to get could not be read back now.
    #[error("the macro could not be read back now, so the button was not changed; try again")]
    MacroUnread,
    /// The memory of the device was written to a moment ago, or too often today.
    #[error("the memory of the device was written to too often; try again later")]
    TooOften,
}

/// How a dialog about keys ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyOutcome {
    /// The device was read, and nothing was to be done.
    Read(KeyReading),
    /// It could not be read, or the dialog was not finished. Nothing was changed.
    NotRead(ReadError),
    /// Nothing was changed, for this reason.
    Refused(NotChanged),
    /// It was written to and then read: it holds what was asked.
    Confirmed(KeyReading),
    /// It was read and does what was asked, and did not say that it stored it: it may forget it when it loses power.
    NotStored(KeyReading),
    /// It was read again, and these places hold something else than was asked.
    Differs(KeyReading, Vec<KeyPosition>),
    /// It was read again, and these places changed, which were not to be changed. Nothing more was sent.
    OtherChanged(KeyReading, Vec<KeyPosition>),
    /// It was written to, and could not be read afterwards, or the dialog was not finished: what the keys do now
    /// is not known.
    NotConfirmed(ReadError),
}

/// Talks with one device about its keys.
pub trait KeyDialog: Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// How it ended, or how it stands when it is broken off here.
    fn outcome(&self) -> KeyOutcome;

    /// Hears what the person found out on their own device, before anything is asked ([`super::trial`]).
    fn open(&mut self, _opened: &[Opened]) {}

    /// Hears of the changes that the device did not say it stored: the profile, whose places they are, and what its keys
    /// did then. Where the profile in use of such a device still does some of it, what is asked is stored also when
    /// nothing has to be written. Only a dialog that can end in [`KeyOutcome::NotStored`] has anything to do here.
    fn hear_unstored(&mut self, _held: Vec<(u8, Layout, Vec<RawKey>)>) {}

    /// What it is about to write, and in which profile, of a device that keeps it only once it is told to store. It is
    /// asked when [`Self::next`] gave a report that changes something, before that is sent.
    fn writing(&self) -> Option<(u8, Layout, &[RawKey])> {
        None
    }

    /// Hears which firmware the USB device says it has (`bcdDevice`), before anything is asked; `None` when the system does not tell.
    fn hear_firmware(&mut self, _firmware: Option<u16>) {}

    /// Require a Wooting write to match the complete reading that the person saw.
    /// Supply it before the first exchange. Other families use their own guards.
    fn require_reading(&mut self, _current: &KeyReading) {}

    /// Whether the device has a part of a change that takes effect only with a later report: it is not to be broken off here by
    /// choice. That is over after a bounded number of reports, none of which is answered.
    fn is_in_a_round(&self) -> bool {
        false
    }
}

/// Asks the device in `slot` of `model`, plugged in with the USB ids `ids`, what its keys do. `None` when its keys are
/// not known. Only a Logitech receiver passes such questions on to one of its slots.
#[must_use]
pub fn read(model: &'static Model, slot: u8, ids: (u16, u16)) -> Option<Box<dyn KeyDialog>> {
    match model.family {
        Family::Logitech => Some(Box::new(logitech::Buttons::read(model, slot)?)),
        _ if slot != 0 => None,
        Family::Razer if hall::is(model) => Some(Box::new(hall::Magnetic::read(model)?)),
        Family::Razer => Some(Box::new(buttons::Buttons::read(model)?)),
        // How a receiver passes these questions on is not settled between the sources.
        Family::RongYuan if model.plug == Plug::Receiver => None,
        Family::RongYuan => Some(Box::new(keymap::Keys::read(model))),
        Family::Via if he::is(ids) => Some(Box::new(he::Magnetic::read(ids))),
        Family::Via if letters::is(ids) => {
            Some(Box::new(letters::Letters::with(via::Keys::read(ids))))
        }
        Family::Via => Some(Box::new(via::Keys::read(ids))),
        Family::SteelSeries if analog::is(model) => Some(Box::new(analog::Keyboard::read(model)?)),
        Family::SteelSeries if apex::is(model) => Some(Box::new(apex::Keys::read(model))),
        Family::SteelSeries => Some(Box::new(steelseries::Buttons::read(model)?)),
        Family::Atk if !has_atk_buttons(model) => None,
        Family::Atk => Some(Box::new(atk::Buttons::read(model))),
        Family::Mchose => Some(Box::new(mchose::Buttons::read(model)?)),
        Family::Asus => Some(Box::new(asus::Buttons::read(model)?)),
        Family::Lamzu => Some(Box::new(lamzu::Buttons::read(model)?)),
        Family::Rapoo => Some(Box::new(rapoo::Buttons::read(model)?)),
        Family::Glorious => Some(Box::new(glorious::Buttons::read(model)?)),
        Family::Aula => Some(Box::new(aula::Buttons::read(model)?)),
        Family::Wooting if ids != (model.vendor, model.product) => None,
        Family::Wooting => Some(Box::new(wooting::Keys::read(model))),
        Family::MchoseHe => Some(Box::new(mchose_he::Keys::read(model))),
        Family::Corsair | Family::CorsairNxp | Family::Ninjutso => None,
    }
}

/// Keeps a copy of what was read. `None` when it could not be written back.
#[must_use]
pub fn back_up(reading: &KeyReading) -> Option<KeyBackup> {
    KeyBackup::try_from(Stored {
        layout: reading.layout?,
        profile: reading.map.profile,
        keys: reading.raw.clone(),
        depths: reading.raw_depths.clone(),
        bytes: reading.stored.clone(),
        left: Vec::new(),
        tried: Vec::new(),
        written: Vec::new(),
        unknown: Vec::new(),
        let_go: Vec::new(),
        tops: Vec::new(),
        cut_off: false,
        unfinished: Vec::new(),
    })
    .ok()
}

/// Why a button is not changed that plays a macro, unless this app knows the macro.
pub const PLAYS_MACRO: &str = "it plays a macro, which could not be put back from here";

/// Why no key can be changed after [`NotChanged::OtherKeys`].
const OTHER_KEYS: &str = "the keyboard can be using another profile than the one that was changed";

/// Whether `backup` can be of `model`. A keyboard says which model it is only in the dialog, which checks it there.
pub(super) fn check(model: &'static Model, backup: &KeyBackup) -> Result<(), NotChanged> {
    let fits = match model.family {
        Family::Razer if hall::is(model) => hall::layout(model) == Some(backup.layout),
        Family::Razer => buttons::layout(model).ok_or(NotChanged::Model)? == backup.layout,
        Family::RongYuan if model.plug == Plug::Receiver => return Err(NotChanged::Model),
        // Such a mouse, too, says which one it is only in the dialog.
        Family::RongYuan
        | Family::Via
        | Family::Logitech
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Glorious
        | Family::Aula => family(backup.layout) == model.family,
        Family::Wooting => backup.layout == Layout::Wooting(wooting::layout(model)),
        Family::MchoseHe => {
            let (vendor, product) = (model.vendor, model.product);
            backup.layout == Layout::MchoseHe { vendor, product }
        }
        Family::SteelSeries if analog::is(model) => analog::layout(model) == Some(backup.layout),
        Family::SteelSeries if apex::is(model) => backup.layout == apex::layout(model),
        Family::SteelSeries => {
            steelseries::layout(model).ok_or(NotChanged::Model)? == backup.layout
        }
        Family::Corsair | Family::CorsairNxp | Family::Ninjutso => {
            return Err(NotChanged::Model);
        }
    };
    if fits {
        Ok(())
    } else {
        Err(NotChanged::OtherDevice)
    }
}

/// What a button of a mouse cannot be given, of what a page offers for one ([`button_changes`] and what the mouse can do to
/// itself). Each is asked of [`change`], so that a page never offers what would then be refused. Nothing for a keyboard, and
/// nothing while there is no way back.
#[must_use]
pub fn not_possible(
    model: &'static Model,
    slot: u8,
    reading: &KeyReading,
) -> Vec<(KeyPosition, KeyChange)> {
    let mouse = model.kind == Kind::Mouse;
    let Some(backup) = back_up(reading).filter(|_| mouse) else {
        return Vec::new();
    };
    let functions = reading.functions.iter().map(|f| KeyChange::Function(*f));
    let offered: Vec<KeyChange> = button_changes().into_iter().chain(functions).collect();
    let free = reading.offers.iter().filter(|o| o.read_only.is_none());
    free.flat_map(|offer| offered.iter().map(|c| (offer.position, *c)))
        .filter(|(position, wanted)| {
            let at = Timestamp::from_millis(0);
            let asked = change(model, slot, &mut backup.clone(), *position, *wanted, at);
            matches!(asked, Err(NotChanged::NotPossible))
        })
        .collect()
}

/// Changes what one key of `model` does, in the profile of `backup`, which must be the one in use.
///
/// The change counts against the limit from here on, whether or not the dialog is finished: store `backup` again
/// before running it.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent. The dialog can still refuse, once it has read the device.
pub fn change(
    model: &'static Model,
    slot: u8,
    backup: &mut KeyBackup,
    position: KeyPosition,
    change: KeyChange,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    check(model, backup)?;
    let dialog: Box<dyn KeyDialog> = match model.family {
        Family::Razer if hall::is(model) => return Err(NotChanged::Model),
        Family::Razer => Box::new(buttons::Buttons::change(model, backup, position, change)?),
        Family::RongYuan => Box::new(keymap::Keys::change(model, backup, position, change)?),
        Family::Via => {
            let keys = via::Keys::change(backup, position, change)?;
            if he::is(keys.ids()) {
                Box::new(he::Magnetic::with(keys, backup))
            } else if letters::is(keys.ids()) {
                Box::new(letters::Letters::with(keys))
            } else {
                Box::new(keys)
            }
        }
        Family::Logitech => Box::new(logitech::Buttons::change(
            model, slot, backup, position, change,
        )?),
        Family::SteelSeries if analog::is(model) => {
            let change = analog::Change::key(position, change)?;
            Box::new(analog::Keyboard::change(model, backup, change)?)
        }
        Family::SteelSeries if apex::is(model) => {
            Box::new(apex::Keys::change(backup, position, change)?)
        }
        Family::SteelSeries => Box::new(steelseries::Buttons::change(
            model, backup, position, change,
        )?),
        Family::Atk => Box::new(atk::Buttons::change(model, backup, position, change)?),
        Family::Mchose => Box::new(mchose::Buttons::change(model, backup, position, change)?),
        Family::MchoseHe => Box::new(mchose_he::Keys::change_key(
            model, backup, position, change,
        )?),
        Family::Asus => Box::new(asus::Buttons::change(model, backup, position, change)?),
        Family::Lamzu => Box::new(lamzu::Buttons::change(model, backup, position, change)?),
        Family::Rapoo => Box::new(rapoo::Buttons::change(model, backup, position, change)?),
        Family::Glorious => Box::new(glorious::Buttons::change(model, backup, position, change)?),
        Family::Aula => Box::new(aula::Buttons::change(model, backup, position, change)?),
        Family::Wooting | Family::Corsair | Family::CorsairNxp | Family::Ninjutso => {
            return Err(NotChanged::Model);
        }
    };
    backup.count(now)?;
    Ok(dialog)
}

/// Puts the profile at place `at` of the keyboard's own list in use, and reads the keys that it then has. No key is changed by it, so no copy is needed.
///
/// # Errors
/// [`NotChanged::Model`] for a model where this is not done from here. Then nothing is sent.
pub fn use_profile(model: &'static Model, at: u8) -> Result<Box<dyn KeyDialog>, NotChanged> {
    match model.family {
        Family::MchoseHe => Ok(Box::new(mchose_he::Keys::use_profile(model, at))),
        Family::Razer
        | Family::RongYuan
        | Family::Via
        | Family::Logitech
        | Family::SteelSeries
        | Family::Atk
        | Family::Mchose
        | Family::Wooting
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula => Err(NotChanged::Model),
    }
}

/// Changes how far one magnetic key of `model` is pressed when it counts as pressed, or whether it has rapid trigger, in
/// the profile of `backup`, which must be the one in use. What the key does, and when it is let go, stays as it is.
///
/// It counts against the same limit as [`change`], and `backup` is stored again before the dialog runs.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent. The dialog can still refuse, once it has read the device.
pub fn change_depth(
    model: &'static Model,
    backup: &mut KeyBackup,
    position: KeyPosition,
    change: DepthChange,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    if backup.via_ids().is_some() && he::has_slots(&backup.stored) {
        return change_selected_depths(model, backup, &[position], change, now);
    }
    change_depths(model, backup, &[position], change, now)
}

/// The same for several keys at once. It counts once against the limit, and the keyboard stores its memory once for
/// all of them, not once per key. On a Keychron v5 keyboard this addresses only the
/// profile default and requires every physical position, including the encoder.
/// Use [`change_selected_depths`] for individual overrides.
///
/// # Errors
/// [`NotChanged`] when one of them cannot be changed, or there is none: then nothing is sent for any of them.
pub fn change_depths(
    model: &'static Model,
    backup: &mut KeyBackup,
    positions: &[KeyPosition],
    change: DepthChange,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    let (dialog, stored_at_the_end) = react(model, backup, positions, change)?;
    // Only keyboards of RongYuan have these two.
    if let DepthChange::LetGo(_) = change {
        note(&mut backup.let_go, positions);
    }
    if let DepthChange::Top(_) = change {
        note(&mut backup.tops, positions);
    }
    backup.count(now)?;
    backup.cut_off |= stored_at_the_end;
    Ok(dialog)
}

/// Has these keys react byte for byte as in `before`, a copy that was made after `backup`, the first one. What they do stays as it is.
///
/// It counts once against the limit of `backup`, which is stored again before the dialog runs.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent. The dialog can still refuse, once it has read the device.
pub fn depths_as_before(
    model: &'static Model,
    backup: &mut KeyBackup,
    before: &KeyBackup,
    positions: &[KeyPosition],
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    check(model, backup)?;
    if before.layout != backup.layout {
        return Err(NotChanged::OtherDevice);
    }
    if before.profile != backup.profile {
        return Err(NotChanged::OtherProfile);
    }
    let mut before = before.clone();
    before.cut_off = backup.cut_off;
    let (dialog, stored_at_the_end) = react(model, &before, positions, DepthChange::Original)?;
    backup.count(now)?;
    backup.cut_off |= stored_at_the_end;
    Ok(dialog)
}

/// Whether these keys could react as in `before` again ([`depths_as_before`]), by what is known before anything is sent.
///
/// # Errors
/// Why not.
pub fn can_go_back(
    model: &'static Model,
    before: &KeyBackup,
    positions: &[KeyPosition],
) -> Result<(), NotChanged> {
    react(model, before, positions, DepthChange::Original).map(|_| ())
}

/// The conversation that changes how these keys react, with `backup` as the way back, and whether the keyboard stores all of it only at its end.
fn react(
    model: &'static Model,
    backup: &KeyBackup,
    positions: &[KeyPosition],
    change: DepthChange,
) -> Result<(Box<dyn KeyDialog>, bool), NotChanged> {
    check(model, backup)?;
    Ok(match model.family {
        Family::RongYuan => {
            let dialog = keymap::Keys::change_depths(model, backup, positions, change)?;
            (Box::new(dialog), positions.len() > 1)
        }
        Family::Via => {
            let change = he::Change::depths(positions, change)?;
            (magnetic(backup, change)?, true)
        }
        Family::Wooting => {
            let change = wooting::Change::depths(positions, change)?;
            (Box::new(wooting::Keys::change(model, backup, change)), true)
        }
        Family::MchoseHe => {
            let keys = mchose_he::Keys::change(model, backup, positions, change)?;
            (Box::new(keys), true)
        }
        Family::Razer if hall::is(model) => {
            let change = hall::Change::depths(positions, change)?;
            (
                Box::new(hall::Magnetic::change(model, backup, change)?),
                false,
            )
        }
        Family::SteelSeries if analog::is(model) => {
            let change = analog::Change::depths(positions, change)?;
            let dialog = analog::Keyboard::change(model, backup, change)?;
            (Box::new(dialog), false)
        }
        Family::Razer
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Atk
        | Family::Mchose => return Err(NotChanged::Model),
    })
}

/// The second press and the guard against slips of the keys in `reading`; `None` for a keyboard that has none, or did not answer about them.
#[must_use]
pub fn deeper(reading: &KeyReading) -> Option<DeeperKeys> {
    let Some(Layout::ApexPro(product)) = reading.layout else {
        return None;
    };
    analog::deeper_of(product, &reading.stored)
}

/// The same as `backup` has it.
#[must_use]
pub fn deeper_before(backup: &KeyBackup) -> Option<DeeperKeys> {
    let Layout::ApexPro(product) = backup.layout else {
        return None;
    };
    analog::deeper_of(product, &backup.stored)
}

/// Changes the second press of one key of `model`, or its guard against slips, in the profile of `backup`.
///
/// It counts against the same limit as [`change`], and `backup` is stored again before the dialog runs.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent. The dialog can still refuse, once it has read the device.
pub fn change_deeper(
    model: &'static Model,
    backup: &mut KeyBackup,
    position: KeyPosition,
    change: DeeperChange,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    check(model, backup)?;
    if !analog::is(model) {
        return Err(NotChanged::Model);
    }
    let change = analog::Change::deeper(position, change)?;
    let dialog = analog::Keyboard::change(model, backup, change)?;
    backup.count(now)?;
    Ok(Box::new(dialog))
}

/// Gives one magnetic key of `model` a second job, or takes it off, in the profile of `backup`, which must be the one in use. Of two
/// keys that belong together both are changed.
///
/// It counts against the same limit as [`change`], and `backup` is stored again before the dialog runs.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent. The dialog can still refuse, once it has read the device.
pub fn change_job(
    model: &'static Model,
    backup: &mut KeyBackup,
    position: KeyPosition,
    change: JobChange,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    check(model, backup)?;
    let dialog: Box<dyn KeyDialog> = match model.family {
        Family::RongYuan => Box::new(keymap::Keys::change_job(model, backup, position, change)?),
        Family::Via if via::ids(backup.layout).is_some_and(letters::is) => {
            Box::new(letters::Letters::change(backup, position, change)?)
        }
        Family::Via => magnetic(backup, he::Change::job(position, change)?)?,
        Family::MchoseHe => Box::new(mchose_he::Keys::change_job(
            model, backup, position, change,
        )?),
        Family::Wooting => {
            let change = wooting::Change::job(model, position, change)?;
            Box::new(wooting::Keys::change(model, backup, change))
        }
        Family::Razer if hall::is(model) => {
            let change = hall::Change::job(position, change)?;
            Box::new(hall::Magnetic::change(model, backup, change)?)
        }
        Family::Razer
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Atk
        | Family::Mchose => return Err(NotChanged::Model),
    };
    backup.count(now)?;
    backup.cut_off |= model.family != Family::Razer;
    Ok(dialog)
}

/// A change of how the magnetic keys of a keyboard with VIA react.
fn magnetic(backup: &KeyBackup, change: he::Change) -> Result<Box<dyn KeyDialog>, NotChanged> {
    let ids = via::ids(backup.layout).filter(|ids| he::is(*ids));
    let dialog = he::Magnetic::change(ids.ok_or(NotChanged::Model)?, backup, change)?;
    Ok(Box::new(dialog))
}

/// Writes how the keys of `model` react now into the stored profile in use, which must be that of `backup`. Only a Razer keyboard of the Huntsman V3 Pro
/// family does not keep a change by itself.
///
/// It counts against the same limit as [`change`], and `backup` is stored again before the dialog runs.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent. The dialog can still refuse, once it has read the device.
pub fn keep(
    model: &'static Model,
    backup: &mut KeyBackup,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    check(model, backup)?;
    if model.family != Family::Razer {
        return Err(NotChanged::NotPossible);
    }
    let dialog = hall::Magnetic::keep(model, backup)?;
    backup.count(now)?;
    Ok(Box::new(dialog))
}

/// The keys that react otherwise now than what is stored in the keyboard, where that is not the same and can be kept ([`keep`]); `None` elsewhere.
#[must_use]
pub fn not_kept(reading: &KeyReading) -> Option<Vec<KeyPosition>> {
    hall::not_kept(reading.layout?, &reading.stored)
}

/// Whether the stored profile was changed since the copy was made.
#[must_use]
pub fn stored_changed(backup: &KeyBackup, reading: &KeyReading) -> bool {
    hall::other_at_rest(backup.layout, &backup.stored, &reading.stored)
}

/// What [`restore`] would write to a device that holds `current`.
///
/// # Errors
/// [`NotChanged::OtherDevice`] or [`NotChanged::OtherProfile`] when the two are not of the same map.
pub fn plan(backup: &KeyBackup, current: &KeyReading) -> Result<RestorePlan, NotChanged> {
    if Some(backup.layout) != current.layout {
        return Err(NotChanged::OtherDevice);
    }
    if backup.profile != current.map.profile {
        return Err(NotChanged::OtherProfile);
    }
    if backup.is_other(&current.raw) {
        return Err(NotChanged::OtherKeys);
    }
    Ok(match family(backup.layout) {
        Family::Razer => {
            let mut plan = buttons::plan(backup.layout, &backup.keys, &current.raw);
            hall::add_to(&mut plan, backup.layout, &backup.stored, &current.stored);
            plan
        }
        Family::RongYuan => keymap::plan(backup, &current.raw, &current.raw_depths),
        Family::Via => {
            let mut plan = via::plan(backup.layout, &backup.keys, &current.raw);
            if via::ids(backup.layout).is_some_and(he::is) {
                he::add_to(&mut plan, &backup.stored, &current.stored);
            }
            plan
        }
        Family::Logitech => logitech::plan(backup, &current.stored),
        Family::SteelSeries if matches!(backup.layout, Layout::ApexPro(_)) => {
            let mut plan = analog::plan(&backup.keys, &current.raw);
            analog::add_to(&mut plan, backup, &current.stored);
            plan
        }
        Family::SteelSeries if apex::has(backup.layout) => apex::plan(&backup.keys, &current.raw),
        Family::SteelSeries => steelseries::plan(&backup.keys, &current.raw),
        Family::Atk => atk::plan(backup.layout, &backup.keys, &current.raw),
        Family::Mchose => mchose::plan(&backup.keys, &current.raw),
        Family::Asus => asus::plan(backup.layout, &backup.keys, &current.raw),
        Family::Lamzu => lamzu::plan(&backup.keys, &current.raw),
        Family::Rapoo => rapoo::plan(&backup.keys, &current.raw),
        Family::Glorious => glorious::plan(&backup.keys, &current.raw),
        Family::Aula => aula::plan(&backup.stored, &backup.keys, &current.raw),
        family @ (Family::Wooting | Family::MchoseHe) => {
            let mut plan = RestorePlan {
                writes: Vec::new(),
                depths: Vec::new(),
                rapid: Vec::new(),
                steps: Vec::new(),
                ends: Vec::new(),
                tops: Vec::new(),
                left_out: Vec::new(),
            };
            if family == Family::Wooting {
                wooting::add_to(&mut plan, &backup.stored, &current.stored);
            } else {
                mchose_he::add_to(&mut plan, &backup.stored, &current.stored);
            }
            plan
        }
        Family::Corsair | Family::CorsairNxp | Family::Ninjutso => {
            return Err(NotChanged::Model);
        }
    })
}

/// What of `reading` can be changed, once `backup` is kept of it; without one, what could be after this reading becomes
/// the backup. On a model whose places are known only from a list, a key is left as it is unless it did what is printed
/// on it when the device was first read.
#[must_use]
pub fn offers(reading: &KeyReading, backup: Option<&KeyBackup>) -> Vec<KeyOffer> {
    let mut offers = reading.offers.clone();
    let other = |b: &KeyBackup| Some(b.layout) == reading.layout && b.is_other(&reading.raw);
    if backup.is_some_and(other) {
        for offer in offers.iter_mut().filter(|o| o.read_only.is_none()) {
            offer.read_only = Some(OTHER_KEYS.to_owned());
        }
        return offers;
    }
    let Some(layout) = reading.layout.filter(|l| family(*l) == Family::RongYuan) else {
        return offers;
    };
    let first = backup.filter(|b| b.layout == layout && b.profile == reading.map.profile);
    let first = first.map_or(reading.raw.as_slice(), |b| b.keys.as_slice());
    for offer in offers.iter_mut().filter(|o| o.read_only.is_none()) {
        offer.read_only = keymap::not_shown(layout, offer.position, first).map(str::to_owned);
    }
    offers
}

/// How the bytes of a place are read.
enum Meaning {
    /// As a VIA keyboard has them, by layer.
    Via,
    /// Each by itself.
    Of(fn(buttons::Block) -> KeyAction),
    /// There are no copies of such a device.
    Unknown,
}

fn meaning(layout: Layout) -> Meaning {
    match family(layout) {
        Family::Via => Meaning::Via,
        Family::Razer => Meaning::Of(buttons::decode),
        Family::RongYuan => Meaning::Of(keymap::action),
        Family::Logitech => Meaning::Of(logitech::decode),
        Family::SteelSeries if matches!(layout, Layout::ApexPro(_)) => Meaning::Of(analog::decode),
        Family::SteelSeries if apex::has(layout) => Meaning::Of(apex::decode),
        Family::SteelSeries => Meaning::Of(steelseries::decode),
        Family::Atk if matches!(layout, Layout::Atk { second: true, .. }) => {
            Meaning::Of(atk::decode_second)
        }
        Family::Atk => Meaning::Of(atk::decode_first),
        Family::Mchose => Meaning::Of(mchose::decode),
        Family::Asus => Meaning::Of(asus::decode),
        Family::Lamzu => Meaning::Of(lamzu::decode),
        Family::Rapoo => Meaning::Of(rapoo::decode),
        Family::Glorious => Meaning::Of(glorious::decode),
        Family::Aula => Meaning::Of(aula::decode),
        Family::Wooting => Meaning::Of(wooting::decode),
        Family::MchoseHe => Meaning::Of(mchose_he::decode),
        Family::Corsair | Family::CorsairNxp | Family::Ninjutso => Meaning::Unknown,
    }
}

/// The keys that hold something else than in `backup`, each with what it did then. Only of the normal layer, unless
/// the others are offered, too. They are compared byte for byte: two functions this program does not know are not taken for the same.
///
/// # Errors
/// [`NotChanged::OtherDevice`] or [`NotChanged::OtherProfile`] when the two are not of the same map.
pub fn changed(backup: &KeyBackup, current: &KeyReading) -> Result<Vec<KeyBinding>, NotChanged> {
    if Some(backup.layout) != current.layout {
        return Err(NotChanged::OtherDevice);
    }
    if backup.profile != current.map.profile {
        return Err(NotChanged::OtherProfile);
    }
    if backup.is_other(&current.raw) {
        return Err(NotChanged::OtherKeys);
    }
    let changed = buttons::differing(&backup.keys, &current.raw);
    let did = match meaning(backup.layout) {
        Meaning::Via => return Ok(via::changed(backup.layout, &changed)),
        Meaning::Of(did) => did,
        Meaning::Unknown => return Err(NotChanged::Model),
    };
    let offered = |p: KeyPosition| current.offers.iter().any(|o| o.position == p);
    let shown = changed.iter().filter_map(|k| {
        let position = backup.position_of(k);
        (k.layer == 0 || offered(position)).then(|| KeyBinding {
            position,
            action: did(k.block),
        })
    });
    Ok(shown.collect())
}

/// The settings in the same stored profile that are not as in `backup`: the DPI steps, the polling rate. Empty for a
/// device whose copies have none; [`restore`] puts them back, too.
///
/// # Errors
/// As [`changed`].
pub fn changed_settings(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<InputField>, NotChanged> {
    changed(backup, current)?;
    Ok(logitech::settings_differ(
        backup.layout,
        &current.name,
        &backup.stored,
        &current.stored,
    ))
}

/// Whether everything of `backup` is back that can go back: all of a whole profile, but for the buttons whose original is not
/// known. Only for mice.
#[must_use]
pub fn is_back(backup: &KeyBackup, current: &KeyReading) -> bool {
    if changed(backup, current).is_err() {
        return false;
    }
    match family(backup.layout) {
        Family::Logitech => logitech::is_back(backup, current, &backup.unknown),
        Family::Razer => buttons::differing(&backup.keys, &current.raw)
            .iter()
            .all(|k| {
                backup
                    .unknown
                    .contains(&buttons::macros::place(backup.layout, k))
            }),
        Family::RongYuan
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Via
        | Family::Atk
        | Family::Mchose
        | Family::Wooting
        | Family::MchoseHe => false,
    }
}

/// The keys that are pressed to another depth than in `backup`, each with its depth then; `None` for one that is no
/// whole number of hundredths of a millimetre, which is not rounded. Empty when `current` has no depths.
///
/// # Errors
/// As [`changed`].
pub fn changed_depths(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<(KeyPosition, Option<PressDepth>)>, NotChanged> {
    changed(backup, current)?;
    let differs = |then: &&RawDepth| {
        let mut now = current.raw_depths.iter();
        // A newer firmware can count in another unit.
        let length =
            |d: &RawDepth, other: &RawDepth| u32::from(d.count).saturating_mul(other.per_mm.into());
        now.find(|now| now.position == then.position)
            .is_some_and(|now| length(now, then) != length(then, now))
    };
    let depth = |then: &RawDepth| {
        let hundredths = u32::from(then.count).checked_mul(100)?;
        let unit = u32::from(then.per_mm);
        let whole = hundredths.checked_rem(unit)? == 0;
        let depth = u16::try_from(hundredths.checked_div(unit)?).ok()?;
        whole.then_some(PressDepth(depth))
    };
    let before = backup.original_depths(current);
    let then = before.iter().filter(differs);
    Ok(then
        .map(|d| (KeyPosition(d.position.into()), depth(d)))
        .collect())
}

/// The keys whose rapid trigger is not as in `backup`, each with what it was then. Empty when `current` has no depths.
///
/// # Errors
/// As [`changed`].
pub fn changed_rapid(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<(KeyPosition, bool)>, NotChanged> {
    changed(backup, current)?;
    let was = |then: &RawDepth| {
        let mut now = current.raw_depths.iter();
        let now = now.find(|now| now.position == then.position)?;
        let (then_on, now_on) = (then.mode?, now.mode?);
        let (then_on, now_on) = (keymap::is_rapid(then_on), keymap::is_rapid(now_on));
        (then_on != now_on).then_some((KeyPosition(then.position.into()), then_on))
    };
    Ok(backup
        .original_depths(current)
        .iter()
        .filter_map(was)
        .collect())
}

/// The keys whose distances for rapid trigger are not as in `backup`, each with those of then. Empty when `current` has no
/// depths.
///
/// # Errors
/// As [`changed`].
pub fn changed_moves(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<(KeyPosition, RapidMoves)>, NotChanged> {
    changed(backup, current)?;
    let was = |then: &RawDepth| {
        let mut now = current.raw_depths.iter();
        let now = now.find(|now| now.position == then.position)?;
        let (moves, now) = (keymap::moves(then)?, keymap::moves(now)?);
        (moves != now).then_some((KeyPosition(then.position.into()), moves))
    };
    Ok(backup
        .original_depths(current)
        .iter()
        .filter_map(was)
        .collect())
}

/// What counts at the ends of the way of each key that says it, in a copy or a reading.
fn all_ends(layout: Option<Layout>, stored: &[u8], depths: &[RawDepth]) -> Vec<(u8, KeyEnds)> {
    if let Some(Layout::MchoseHe { .. }) = layout {
        return mchose_he::ends(stored);
    }
    let one = |d: &RawDepth| Some((d.position, keymap::ends(d)?));
    depths.iter().filter_map(one).collect()
}

/// The keys of which `end` is not as in `backup`, each with that of then.
fn changed_ends(
    backup: &KeyBackup,
    current: &KeyReading,
    end: impl Fn(KeyEnds) -> Option<RapidMove>,
) -> Vec<(KeyPosition, RapidMove)> {
    let then = all_ends(Some(backup.layout), &backup.stored, &backup.depths);
    let now = all_ends(current.layout, &current.stored, &current.raw_depths);
    let was = |(place, then): &(u8, KeyEnds)| {
        let (_, now) = now.iter().find(|(p, _)| p == place)?;
        let (then, now) = (end(*then)?, end(*now)?);
        (then != now).then_some(((*place).into(), then))
    };
    then.iter().filter_map(was).collect()
}

/// The keys whose dead zone at the bottom is not as in `backup`, each with the one of then. Empty when `current` has no depths, or does
/// not say.
///
/// # Errors
/// As [`changed`].
pub fn changed_bottoms(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<(KeyPosition, RapidMove)>, NotChanged> {
    changed(backup, current)?;
    Ok(changed_ends(backup, current, |e| Some(e.bottom)))
}

/// The keys whose number for letting go was set from here and is not as in `backup`, each with the one of then. Empty as for
/// [`changed_bottoms`].
///
/// # Errors
/// As [`changed`].
pub fn changed_let_go(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<(KeyPosition, RapidMove)>, NotChanged> {
    changed(backup, current)?;
    let mut all = changed_ends(backup, current, |e| e.release);
    all.retain(|(key, _)| set_from_here(&backup.let_go, *key));
    Ok(all)
}

fn set_from_here(places: &[u8], KeyPosition(position): KeyPosition) -> bool {
    places.iter().any(|p| u16::from(*p) == position)
}

/// The keys whose dead zone at the top is not as in `backup`, each with the one of then. Where it is only open after a trial, as for
/// [`changed_let_go`].
///
/// # Errors
/// As [`changed`].
pub fn changed_tops(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<(KeyPosition, RapidMove)>, NotChanged> {
    changed(backup, current)?;
    let mut all = changed_ends(backup, current, |e| e.top);
    // There it is part of how a key reacts, which goes back as a whole.
    let is_whole = matches!(backup.layout, Layout::MchoseHe { .. });
    all.retain(|(key, _)| is_whole || set_from_here(&backup.tops, *key));
    Ok(all)
}

/// The keys whose second job is not as in `backup`, each with the one of then. Empty when `current` has no depths, or no jobs.
///
/// # Errors
/// As [`changed`].
pub fn changed_jobs(
    backup: &KeyBackup,
    current: &KeyReading,
) -> Result<Vec<(KeyPosition, KeyJob)>, NotChanged> {
    changed(backup, current)?;
    if via::ids(backup.layout).is_some_and(letters::is) {
        return Ok(letters::changed(&backup.stored, current));
    }
    if via::ids(backup.layout).is_some_and(he::is) {
        return Ok(he::changed_jobs(&backup.stored, &current.stored));
    }
    if family(backup.layout) == Family::MchoseHe {
        return Ok(mchose_he::changed_jobs(&backup.stored, &current.stored));
    }
    if family(backup.layout) == Family::Wooting {
        let (then, now) = (&backup.stored, &current.stored);
        return Ok(wooting::changed_jobs(
            then,
            now,
            &backup.keys,
            current.jobs.by_depth.is_some(),
        ));
    }
    let was = |then: &RawDepth| {
        let mut now = current.raw_depths.iter();
        let now = now.find(|now| now.position == then.position)?;
        let (then_job, now_job) = (keymap::jobs::any(then)?, keymap::jobs::any(now)?);
        (then_job != now_job).then_some((KeyPosition(then.position.into()), then_job))
    };
    Ok(backup.depths.iter().filter_map(was).collect())
}

/// Writes back every place that differs from `backup`, then compares the whole map. It can be run again when it
/// was broken off.
///
/// It is never refused for having been written to often: it writes only what changed since.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent.
pub fn restore(
    model: &'static Model,
    slot: u8,
    backup: &mut KeyBackup,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    check(model, backup)?;
    let dialog: Box<dyn KeyDialog> = match model.family {
        Family::Razer if hall::is(model) => {
            Box::new(hall::Magnetic::restore(model, backup).ok_or(NotChanged::Model)?)
        }
        Family::Razer => {
            Box::new(buttons::Buttons::restore(model, backup).ok_or(NotChanged::Model)?)
        }
        Family::RongYuan => Box::new(keymap::Keys::restore(model, backup)),
        Family::Via => {
            let keys = via::Keys::restore(backup).ok_or(NotChanged::Model)?;
            if he::is(keys.ids()) {
                Box::new(he::Magnetic::restore(keys, backup))
            } else if letters::is(keys.ids()) {
                Box::new(letters::Letters::restore(keys, backup))
            } else {
                Box::new(keys)
            }
        }
        Family::Logitech => {
            Box::new(logitech::Buttons::restore(model, slot, backup).ok_or(NotChanged::Model)?)
        }
        Family::SteelSeries if analog::is(model) => {
            Box::new(analog::Keyboard::restore(model, backup).ok_or(NotChanged::Model)?)
        }
        Family::SteelSeries if apex::is(model) => Box::new(apex::Keys::restore(backup)),
        Family::SteelSeries => {
            Box::new(steelseries::Buttons::restore(model, backup).ok_or(NotChanged::Model)?)
        }
        Family::Atk => Box::new(atk::Buttons::restore(model, backup)),
        Family::Mchose => Box::new(mchose::Buttons::restore(model, backup)),
        Family::Asus => Box::new(asus::Buttons::restore(model, backup)),
        Family::Lamzu => Box::new(lamzu::Buttons::restore(model, backup)),
        Family::Rapoo => Box::new(rapoo::Buttons::restore(model, backup)),
        Family::Glorious => Box::new(glorious::Buttons::restore(model, backup)),
        Family::Aula => Box::new(aula::Buttons::restore(model, backup)),
        Family::Wooting => Box::new(wooting::Keys::restore(model, backup)),
        Family::MchoseHe => Box::new(mchose_he::Keys::restore(model, backup)),
        Family::Corsair | Family::CorsairNxp | Family::Ninjutso => {
            return Err(NotChanged::Model);
        }
    };
    backup.note(now);
    // Depths are stored in rounds, also when they go back.
    let pairs = !backup.stored.is_empty() && via::ids(backup.layout).is_some_and(letters::is);
    backup.cut_off |= !backup.depths.is_empty() || pairs;
    Ok(dialog)
}

pub(in crate::input) mod printed;
#[cfg(test)]
mod tests;
