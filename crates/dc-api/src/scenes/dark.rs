//! Lights that go off with the screen of the computer, and come back with it. It is a set like that of a game ([`super::Play`]), made anew each
//! time the screen goes off, so it keeps the same rules: the value from before is on the disk first, and goes back also after a crash.
//!
//! Only lights that are known not to be stored are in it: a screen goes off many times a day.

use super::find::ForNow;
use super::game::Sign;
use super::item::{Item, Reach};
use super::library::{Library, Part, Scene};
use super::place::Place;
use super::words;
use crate::input_devices::{InputField, InputSetting, InputSnapshot, Limits, Offer};

/// What the set is called on the disk. No page shows it.
pub const SCREEN_OFF: &str = "Screen off";
/// The file of the values from before the screen went off, in the data folder.
pub const DARK_FILE: &str = "lights-before.json";

/// The lights of this computer's devices, for when the screen goes off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dark {
    /// The one set, for [`super::Play::due`].
    pub library: Library,
    /// How many devices that are here have a light with a brightness.
    pub lit: usize,
    /// How many of them go dark.
    pub can: usize,
}

fn brightness(offer: &Offer) -> Option<(Item, bool)> {
    let InputField::Brightness(zone) = offer.field else {
        return None;
    };
    // One whose lowest is not 0 only gets weaker, or stays out after a 0 (`docs/input-id-audit.md`).
    let zero = matches!(offer.limits, Limits::Range { min: 0, .. });
    let off = Item::Input(InputSetting::Brightness(zone, 0));
    Some((off, zero && offer.read_only.is_none()))
}

/// What goes dark now.
#[must_use]
pub fn dark(places: &[Place], inputs: &[InputSnapshot]) -> Dark {
    let mut scene = Scene::new(SCREEN_OFF.to_owned());
    scene.game = Some(Sign::Program(SCREEN_OFF.to_owned()));
    scene.by_program = true;
    let mut lit = 0_usize;
    for place in places.iter().filter(|p| p.away.is_none()) {
        let snapshot = inputs.iter().find(|s| s.peripheral.id == place.id);
        let settings = snapshot.and_then(|s| s.settings.as_ref());
        let offers = settings.iter().flat_map(|s| &s.offers);
        let lights: Vec<(Item, bool)> = offers.filter_map(brightness).collect();
        lit = lit.saturating_add(usize::from(!lights.is_empty()));
        let not_stored = |item: &Item| {
            let title = words::title(item);
            let mut found = place.found.iter();
            found.any(|f| f.title == title && f.for_now == ForNow::Any)
        };
        let items = lights.into_iter().filter(|(_, zero)| *zero);
        let items: Vec<Item> = items.map(|(i, _)| i).filter(not_stored).collect();
        if !items.is_empty() {
            scene.parts.push(Part {
                reach: Reach::Input,
                model: None,
                id: Some(place.id),
                items,
            });
        }
    }
    let can = scene.parts.len();
    let games = if can == 0 { Vec::new() } else { vec![scene] };
    Dark {
        library: Library {
            games,
            ..Library::default()
        },
        lit,
        can,
    }
}
