//! Reading and changing the settings of a mouse or keyboard.
//!
//! A [`Dialog`] is a conversation about settings; like every conversation it does no I/O and sends only what
//! [`super::guard`] lets through. [`read`] asks for all of them. [`change`] sends one change and then asks for that
//! setting again: only what the device then says is its value (rule H5).

use dc_core::input::{Colour, InputField, InputSetting, LightEffect, LightTraits, Offer, Unstored};
use dc_core::{ReadError, Timestamp};

use super::keys::{KeyBackup, MOST_A_DAY, NotChanged};
use super::trial::{Opened, Trial};
use super::{
    Exchange, Family, Kind, Model, Plug, asus, atk, aula, corsair, glorious, lamzu, logitech,
    mchose, ninjutso, rapoo, razer, rongyuan, steelseries, via,
};

/// What a device said of its settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The settings it has, in the order they are shown.
    pub offers: Vec<Offer>,
    /// The values it reported, each for one of the offers. After [`change`], only the setting that was changed.
    pub values: Vec<(InputField, Result<InputSetting, ReadError>)>,
    /// The offers that can be changed because two separate sources say how, and that nobody was seen to change on this
    /// model. Only [`read`] fills it.
    pub not_tried: Vec<InputField>,
    /// The effects of its lights nobody was seen to choose on this model, though others were. Only [`read`] fills it.
    pub new_effects: Vec<LightEffect>,
    /// The stored profile that keeps the resolution and the rate of a Logitech mouse, when they can be changed in it:
    /// that needs a copy of it ([`change_stored`]).
    pub stored: Option<u8>,
    /// What the device itself says can be changed without being stored, and how. What is known of its model is in
    /// [`super::unstored`]. Only [`read`] fills it.
    pub unstored: Vec<(InputField, Unstored)>,
    /// The resolutions of its stages can be changed, but which stage is used only with the button on the mouse.
    pub stage_by_button: bool,
    /// Its settings are changed by hand only: not by a scene or a game profile.
    pub by_hand_only: bool,
}

/// What a dialog read and wrote of a device that takes all of its settings in one block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WholeBlock {
    /// Which model the device says it is.
    pub which: u8,
    /// Which firmware it says it has.
    pub firmware: [u8; 2],
    /// The block as it was before anything was written.
    pub before: Vec<u8>,
    /// The block that is to be written, when one is.
    pub planned: Option<Vec<u8>>,
    /// What was read after writing; `None` when nothing was written, or it could not be read.
    pub after: Option<Vec<u8>>,
    /// Whether a part of it went out.
    pub wrote: bool,
}

impl Settings {
    /// Whether `wanted` is another stage than the one in use, which this mouse does not take ([`Self::stage_by_button`]).
    #[must_use]
    pub fn moves_stage(&self, wanted: &InputSetting) -> bool {
        let InputSetting::DpiStages(wanted) = wanted else {
            return false;
        };
        let mut values = self.values.iter();
        let now = values.find_map(|(_, value)| match value {
            Ok(InputSetting::DpiStages(now)) => Some(now.active),
            _ => None,
        });
        self.stage_by_button && now != Some(wanted.active)
    }
}

/// Talks with one device about its settings.
pub trait Dialog: Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// What was learned.
    fn settings(&self) -> Settings;

    /// Of a device that takes its settings in one block: the block, as far as it is read. The one who asks keeps it,
    /// before a part of another one is sent.
    fn whole_block(&self) -> Option<WholeBlock> {
        None
    }

    /// How the device says the value it was asked for, when it did take it and has another way to put it: it rounds, or
    /// keeps only a part of a colour. It is then the value in [`Self::settings`].
    fn taken_as(&self) -> Option<InputSetting> {
        None
    }

    /// Tells it, before the first [`Self::next`], the USB ids of the device: a family that is recognised by its answers has models
    /// with settings of their own.
    fn is_of(&mut self, _ids: (u16, u16)) {}

    /// Tells it, before the first [`Self::next`], what the person found out on this device. It counts only when the device then
    /// names the same model and firmware.
    fn open(&mut self, _opened: &[Opened]) {}

    /// What a person may try on this device, because the sources leave it open. Only after [`read`].
    fn trials(&self) -> Vec<Trial> {
        Vec::new()
    }

    /// What is open on this device because of [`Self::open`], and for no other reason.
    fn opened_here(&self) -> Vec<Opened> {
        Vec::new()
    }

    /// What the device said of its light byte by byte, where what one of them means is not settled for every model. Only
    /// for a report that a person sends.
    fn light_bytes(&self) -> Option<LightBytes> {
        None
    }
}

/// The answer to the question for the light, of a keyboard with one of the chips of `MonsGeek` and Akko.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightBytes {
    /// The number of its model.
    pub model: u32,
    /// Effect, speed, brightness, which colours, red, green and blue.
    pub bytes: Vec<u8>,
    /// Whether it is known which byte means one colour on this model.
    pub settled: bool,
}

/// What a device uses now, of what its own buttons change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InUse {
    /// Its profile, counted from 0 as in [`InputSetting::Profile`]; `None` when it does not say.
    pub profile: Option<u8>,
    /// Settings, such as its resolution.
    pub values: Vec<InputSetting>,
}

impl InUse {
    /// The value of `field`, when it is one of [`Self::values`].
    #[must_use]
    pub fn value(&self, field: InputField) -> Option<&InputSetting> {
        self.values.iter().find(|v| v.field() == field)
    }
}

/// Asks a device what it uses now. Much shorter than [`read`], so that it can be asked every few seconds.
pub trait Glance: Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// What it uses; `None` when it did not answer, or was not asked everything.
    fn in_use(&self) -> Option<InUse>;
}

/// Asks the device in `slot` of `model` what it uses now. `before` is what it used when it was last asked, and
/// `offers` are its settings, as far as they are known. It sends only what [`read`] sends too.
///
/// `None` when no short question of this family says it: a Logitech device has to be asked for the place of each
/// function first, a `RongYuan` receiver takes many reports for one question, and the others were not seen to change
/// anything by themselves.
#[must_use]
pub fn glance(
    model: &'static Model,
    slot: u8,
    before: &InUse,
    offers: &[Offer],
) -> Option<Box<dyn Glance>> {
    match model.family {
        Family::Razer => razer::glance::look(model, before),
        Family::RongYuan => {
            let has_profile = offers.iter().any(|o| o.field == InputField::Profile);
            (has_profile && model.plug == Plug::Cable)
                .then(|| rongyuan::settings::glance(model, slot))
                .flatten()
        }
        Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => None,
    }
}

/// Asks the device in `slot` ([`super::Found::slot`]) of `model` for its settings. `None` when none are known.
#[must_use]
pub fn read(model: &'static Model, slot: u8) -> Option<Box<dyn Dialog>> {
    match model.family {
        Family::Razer => razer::dialog::read_all(model),
        Family::RongYuan => rongyuan::settings::read(model, slot),
        Family::Logitech => logitech::dialog::read_all(model, slot),
        Family::SteelSeries => steelseries::settings::read(model),
        Family::Corsair => Some(corsair::read_settings(model)),
        Family::CorsairNxp => corsair::nxp::read(model),
        Family::Via => Some(Box::new(via::Read::new())),
        Family::Atk => Some(atk::settings::read(model)),
        Family::Mchose => mchose::settings::read(model),
        Family::Asus => asus::settings::read(model),
        Family::Lamzu => lamzu::settings::read(model),
        Family::Rapoo => rapoo::settings::read(model),
        Family::Ninjutso => ninjutso::settings::read(model),
        Family::Glorious => glorious::settings::read(model),
        Family::Aula => Some(aula::settings::read(model)),
        Family::Wooting | Family::MchoseHe => None,
    }
}

/// Changes `setting` of the device in `slot` of `model`. `known` is what [`read`] learned of it a moment ago.
/// `None` when it has no such offer, or the value is not one the offer takes: then nothing is sent.
#[must_use]
pub fn change(
    model: &'static Model,
    slot: u8,
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    if !known.offers.iter().any(|o| o.takes(setting)) {
        return None;
    }
    match model.family {
        Family::Razer => razer::dialog::change(model, known, setting),
        Family::RongYuan => rongyuan::settings::change(model, slot, known, setting),
        Family::Logitech => logitech::dialog::change(model, slot, known, setting),
        Family::Via => match via::keychron::Change::new(setting) {
            Some(change) => Some(Box::new(change)),
            None => Some(Box::new(via::light::Change::new(known, setting)?)),
        },
        Family::CorsairNxp => corsair::nxp::change(model, known, setting),
        Family::SteelSeries => steelseries::settings::change(model, setting),
        Family::Corsair => corsair::change(model, setting),
        Family::Aula => Some(aula::settings::change(model, setting)),
        Family::Wooting | Family::MchoseHe => None,
        Family::Atk => atk::settings::change(model, known, setting),
        Family::Mchose => mchose::settings::change(model, setting),
        Family::Asus => asus::settings::change(model, known, setting),
        Family::Lamzu => lamzu::settings::change(model, setting),
        Family::Rapoo => rapoo::settings::change(model, setting),
        Family::Ninjutso => ninjutso::settings::change(model, setting),
        Family::Glorious => glorious::settings::change(model, setting),
    }
}

/// What is particular about the lights of `model`, which said `known` of itself.
#[must_use]
pub fn light_traits(model: &Model, known: &Settings) -> LightTraits {
    let partly_read = match model.family {
        // The profile keeps a period, and a light that got another effect in between has the usual one again
        // (`logitech/glow.rs`); the other lights have one, too.
        Family::Logitech => vec![LightEffect::Breathing, LightEffect::Spectrum],
        // The direction belongs to the effect (`rongyuan/parse.rs`).
        Family::RongYuan => vec![LightEffect::Wave],
        // The direction and the speed are not read (`razer/lighting.rs`).
        Family::Razer => vec![
            LightEffect::Wave,
            LightEffect::Reactive,
            LightEffect::WaveBack,
            LightEffect::Starlight,
            LightEffect::Ripple,
        ],
        Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => Vec::new(),
    };
    LightTraits {
        hue_only: model.family == Family::Via,
        partly_read,
        most_a_day: known.stored.map(|_| MOST_A_DAY),
    }
}

/// What is known of a sister of `model` and is neither asked nor shown here, as a sentence.
#[must_use]
pub fn left_out(model: &Model) -> Option<&'static str> {
    match model.family {
        Family::SteelSeries => steelseries::left_out(model),
        Family::Rapoo => {
            rapoo::settings::first_profile_only(model).then_some(rapoo::settings::FIRST_PROFILE)
        }
        Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::Via
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Lamzu
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => None,
        Family::Mchose => mchose::left_out(model),
        Family::Asus => asus::left_out(model),
    }
}

/// Whether a device of `model` that calls itself `name` is known to have a light that can be set, before it was asked for
/// its settings. A Logitech device says it only when it is asked, so there only the models that are known by name count;
/// a keyboard that speaks VIA counts, because nearly every one has a light.
#[must_use]
pub fn is_lit(model: &Model, name: &str) -> bool {
    match model.family {
        Family::Razer => razer::is_lit(model.product),
        // By its receiver nothing of a keyboard can be changed, and no light of a mouse is known.
        Family::RongYuan => model.kind == Kind::Keyboard && model.plug == Plug::Cable,
        Family::SteelSeries => steelseries::settings::is_lit(model),
        Family::Asus => asus::is_lit(model),
        Family::Logitech => logitech::is_lit(name),
        Family::Via => true,
        Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Mchose
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => false,
    }
}

/// The colour that a device with [`LightTraits::hue_only`] shows for `colour`. `None` for black, which has no hue.
#[must_use]
pub fn nearest_hue(colour: Colour) -> Option<Colour> {
    via::read::nearest(colour)
}

/// Whether a change of `setting` is stored in a profile of the device, by what [`read`] learned of it: then it is made
/// with [`change_stored`].
#[must_use]
pub fn is_stored(known: &Settings, setting: &InputSetting) -> bool {
    known.stored.is_some() && logitech::dialog::is_stored(setting.field())
}

/// Changes `setting` in the stored profile that `copy` is of, which must be the one in use.
///
/// The change counts against the limit of the copy from here on, whether or not the dialog is finished: store `copy`
/// again before running it.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent.
pub fn change_stored(
    model: &'static Model,
    slot: u8,
    known: &Settings,
    setting: &InputSetting,
    copy: &mut KeyBackup,
    now: Timestamp,
) -> Result<Box<dyn Dialog>, NotChanged> {
    if !is_stored(known, setting) || !known.offers.iter().any(|o| o.takes(setting)) {
        return Err(NotChanged::NotPossible);
    }
    logitech::dialog::change_stored(model, slot, setting, copy, now)
}
