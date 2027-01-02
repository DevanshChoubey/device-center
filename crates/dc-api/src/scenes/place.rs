//! The devices of this computer as a scene sees them: which are here, and what they say now.

use std::collections::BTreeMap;

use dc_core::{DeviceId, LinkState};

use super::find::{Found, keys_of, of_device, of_headset, of_input};
use super::item::Reach;
use super::library::{Part, valid_model};
use super::models::known;
use crate::headsets::{HeadsetSnapshot, HeadsetState};
use crate::input_devices::{InputSnapshot, InputState, KeyPosition};
use crate::{DeviceSnapshot, Silence};

/// One device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Its id.
    pub id: DeviceId,
    /// How it is reached.
    pub reach: Reach,
    /// Its model, as a file names it; `None` when this app does not know which it is.
    pub model: Option<String>,
    /// What it is called here.
    pub name: String,
    /// Why nothing can be asked of it now, after its name: "is not connected".
    pub away: Option<&'static str>,
    /// What it says now that a scene can hold.
    pub found: Vec<Found>,
    /// Whether it does not tell which DPI stage is in use, so that none is chosen on it.
    pub stage_unknown: bool,
    /// Whether its settings are changed by hand only: a scene or a game profile sets none.
    pub by_hand_only: bool,
    /// The person's own choices for its keys.
    pub keys: Vec<Found>,
    /// What its keys are called.
    pub key_names: BTreeMap<KeyPosition, String>,
}

/// Every device of this computer, in the order of the three lists.
#[must_use]
pub fn places(
    devices: &[DeviceSnapshot],
    headsets: &[HeadsetSnapshot],
    inputs: &[InputSnapshot],
) -> Vec<Place> {
    let bluetooth = devices.iter().map(of_bluetooth);
    let headsets = headsets.iter().map(from_headset);
    let inputs = inputs.iter().map(from_input);
    bluetooth.chain(headsets).chain(inputs).collect()
}

fn of_bluetooth(s: &DeviceSnapshot) -> Place {
    let model = s.model.filter(|m| known(Reach::Bluetooth, m));
    let away = match (s.link, s.silence) {
        (LinkState::Connected { .. }, Silence::Answering) => None,
        (LinkState::Connected { .. }, Silence::Silent { .. }) => Some("does not answer"),
        (LinkState::Connecting, _) => Some("is still connecting"),
        (
            LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. },
            _,
        ) => Some("is not connected"),
    };
    Place {
        id: s.id,
        reach: Reach::Bluetooth,
        model: model.map(str::to_owned),
        name: s
            .name
            .clone()
            .or_else(|| s.model.map(str::to_owned))
            .unwrap_or_else(|| "Unnamed device".to_owned()),
        away,
        found: of_device(s),
        stage_unknown: false,
        by_hand_only: false,
        keys: Vec::new(),
        key_names: BTreeMap::new(),
    }
}

fn from_headset(s: &HeadsetSnapshot) -> Place {
    let name = s.peripheral.name.clone().unwrap_or_default();
    Place {
        id: s.peripheral.id,
        reach: Reach::Headset,
        model: Some(name.clone()).filter(|m| known(Reach::Headset, m)),
        name,
        away: match &s.state {
            HeadsetState::On => None,
            HeadsetState::NotReadYet => Some("has not been read yet"),
            HeadsetState::Off => Some("is off or out of reach"),
            HeadsetState::SeemsOff => Some("seems to be off"),
            HeadsetState::NoAnswer => Some("gives no answer"),
            HeadsetState::NoAccess => Some("cannot be opened on this computer"),
            HeadsetState::Unplugged => Some("is not plugged in"),
            HeadsetState::Failed(_) => Some("could not be read"),
        },
        found: of_headset(s),
        stage_unknown: false,
        by_hand_only: false,
        keys: Vec::new(),
        key_names: BTreeMap::new(),
    }
}

fn from_input(s: &InputSnapshot) -> Place {
    let name = s.peripheral.name.clone().unwrap_or_default();
    let offers = s.keys.iter().flat_map(|k| &k.offers);
    Place {
        id: s.peripheral.id,
        reach: Reach::Input,
        model: Some(name.clone()).filter(|m| valid_model(m)),
        name,
        away: match &s.state {
            InputState::On if s.is_wired_ironclaw() => {
                Some("changes require using the mouse's own settings")
            }
            InputState::On => None,
            InputState::NotReadYet => Some("has not been read yet"),
            InputState::Off => Some("is asleep, off or out of reach"),
            InputState::NoAnswer => Some("gives no answer"),
            InputState::NoAccess => Some("cannot be opened on this computer"),
            InputState::Unplugged => Some("is not plugged in"),
            InputState::Failed(_) => Some("could not be read"),
        },
        found: of_input(s),
        stage_unknown: s.settings.as_ref().is_some_and(|x| x.stage_unknown),
        by_hand_only: s.settings.as_ref().is_some_and(|x| x.by_hand_only),
        keys: keys_of(s),
        key_names: offers.map(|o| (o.position, o.name.clone())).collect(),
    }
}

/// Which device a part of a scene is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meant<'a> {
    /// This one.
    One(&'a Place),
    /// None of this computer's.
    None,
    /// More than one of the model, and nothing says which.
    Several,
}

/// The device `part` is for: the one it was made with, or else the only one of its model.
#[must_use]
pub fn meant<'a>(part: &Part, places: &'a [Place]) -> Meant<'a> {
    let here = |p: &&Place| p.reach == part.reach;
    if let Some(place) = places.iter().filter(here).find(|p| Some(p.id) == part.id) {
        return Meant::One(place);
    }
    let Some(model) = &part.model else {
        return Meant::None;
    };
    let mut same = places
        .iter()
        .filter(here)
        .filter(|p| p.model.as_ref() == Some(model));
    match (same.next(), same.next()) {
        (Some(place), None) => Meant::One(place),
        (None, _) => Meant::None,
        (Some(_), Some(_)) => Meant::Several,
    }
}
