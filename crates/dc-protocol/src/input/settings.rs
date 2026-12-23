//! Reading and changing the settings of a mouse or keyboard.
//!
//! A [`Dialog`] is a conversation about settings; like every conversation it does no I/O and sends only what
//! [`super::guard`] lets through. [`read`] asks for all of them. [`change`] sends one change and then asks for that
//! setting again: only what the device then says is its value (rule H5).

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Offer};

use super::{Exchange, Family, Model, corsair, logitech, razer, rongyuan, steelseries, via};

/// What a device said of its settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The settings it has, in the order they are shown.
    pub offers: Vec<Offer>,
    /// The values it reported, each for one of the offers. After [`change`], only the setting that was changed.
    pub values: Vec<(InputField, Result<InputSetting, ReadError>)>,
}

/// Talks with one device about its settings.
pub trait Dialog: Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// What was learned.
    fn settings(&self) -> Settings;

    /// How the device says the value it was asked for, when it did take it and has another way to put it: it rounds, or
    /// keeps only a part of a colour. It is then the value in [`Self::settings`].
    fn taken_as(&self) -> Option<InputSetting> {
        None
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
        Family::Corsair => Some(corsair::read_settings()),
        Family::CorsairNxp => corsair::nxp::read(model),
        Family::Via => Some(Box::new(via::Read::new())),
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
        Family::RongYuan => rongyuan::settings::change(model, slot, setting),
        Family::Logitech => logitech::dialog::change(model, slot, setting),
        Family::Via => Some(Box::new(via::light::Change::new(known, setting)?)),
        Family::CorsairNxp => corsair::nxp::change(model, known, setting),
        Family::SteelSeries => steelseries::settings::change(model, setting),
        Family::Corsair => None,
    }
}
