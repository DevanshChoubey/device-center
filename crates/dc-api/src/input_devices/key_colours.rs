//! The colour of each key ([`dc_protocol::input::key_colours`]): read, changed for several keys at once, shown, and put back. What the keyboard had before the
//! first change here, every light and the effect, is on the disk before that change is sent, and stays there.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard, PoisonError};

use dc_core::input::Colour;
use dc_core::input_keys::KeyPosition;
use dc_core::{DeviceId, Timestamp};
use dc_protocol::input::key_colours::{self, End, LightCopy, Talk, Wish};
pub use dc_protocol::input::key_colours::{ZONE_EFFECTS, ZONES_ARE_CHANGED, ZoneLook};
use serde::{Deserialize, Serialize};

use super::backups::Failure;
use super::keys::refused;
use super::more::More;
use super::settings::{Desk, NO_ANSWER, NOT_SENT};
use super::{InputDevices, InputSnapshot, Known, Order, Shared, Worker, exchange, hear, whole};
use crate::{ApiError, Ticket};

const FILE: &str = "key-colours.json";
const LOCK: &str = "key-colours.lock";

const NO_PLACE: &str = "there is no place to keep the old colours, so nothing was changed";
const NOT_KEPT: &str = "the old colours could not be written to the disk, so nothing was changed";
const UNREADABLE: &str = "the file key-colours.json in Device Center's data folder cannot be read, so nothing was changed. It can hold old colours, \
                          so it was left as it is";
const OTHER: &str =
    "another Device Center, the app or dcx, changes such colours now; try again when it is done";
const NO_ORIGINAL: &str = "nothing was changed here, so there is nothing to put back";

/// The zones of a keyboard: each key is in one, and each zone has an effect of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Zones {
    /// The zone of each key, from 0; empty for a keyboard without zones.
    pub keys: Vec<(KeyPosition, u8)>,
    /// What each zone shows, and how many more effects take turns with it in the maker's app.
    pub looks: Vec<(ZoneLook, usize)>,
    /// Whether the keyboard shows the zones: its effect is the one for them.
    pub shown: bool,
    /// Whether the zones or their effects are others than before the first change here.
    pub changed: bool,
}

/// The colours of the keys, as the keyboard said at that time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyColours {
    /// Each key that has a light, with its colour at full brightness.
    pub keys: Vec<(KeyPosition, Colour)>,
    /// Whether the keyboard shows them: another effect hides them. `None` where its effect does not say.
    pub shown: Option<bool>,
    /// What the keys had before the first change here; empty when nothing was changed here.
    pub originals: Vec<(KeyPosition, Colour)>,
    /// Whether the effect is another one than before that change.
    pub other_effect: bool,
    /// The brightness of the whole light, where it is changed on this page.
    pub brightness: Option<u8>,
    /// What it was before the first change here; `None` when nothing was changed here.
    pub original_brightness: Option<u8>,
    /// The most that the brightness can be now, where something keeps it under the whole: a Wooting in Tachyon mode.
    pub most_brightness: Option<u8>,
    /// The zones, on a keyboard that has them; else empty.
    pub zones: Zones,
    /// When it was asked.
    pub read_at: Timestamp,
    /// The keyboard was not away since then.
    pub current: bool,
}

impl KeyColours {
    /// Whether the keyboard stores a change before it can be asked whether it took it, as a Wooting does: what it took is then kept,
    /// also when it did not take everything.
    #[must_use]
    pub fn stores_before_reading(&self) -> bool {
        // Only such a keyboard does not say whether the colours are seen.
        self.shown.is_none()
    }

    /// The keys that have another colour than before the first change here.
    #[must_use]
    pub fn changed(&self) -> Vec<KeyPosition> {
        let differs = |key: &&(KeyPosition, Colour)| {
            let mut originals = self.originals.iter();
            originals.any(|old| old.0 == key.0 && old.1 != key.1)
        };
        self.keys.iter().filter(differs).map(|(k, _)| *k).collect()
    }
}

/// Said wherever zones can be changed.
pub const ZONES_NOT_TRIED: &str = "As far as we know, nobody has tried to change the zones of this model with another program than the maker's.";

/// Said wherever they can be changed: the maker's firmware says how, and nobody was seen to do it with another program.
pub const KEY_COLOURS_NOT_TRIED: &str =
    "As far as we know, nobody has tried to change the colours of single keys on this model yet.";

/// Said on a Wooting on which nobody saw which light belongs to which key.
pub const KEY_LIGHTS_NOT_SEEN: &str = "Which light belongs to which key was seen on a 60HE+ only: look whether the right key lights up.";

/// Whether somebody saw on this model which light belongs to which key; asked of keyboards that store before they can be asked.
#[must_use]
pub fn key_lights_seen((_, product): (u16, u16)) -> bool {
    product & 0xFFF0 == 0x1320
}

/// How a keyboard with 16-bit colours, such as a Wooting, shows `colour`.
#[must_use]
pub fn key_colour_in_565(colour: Colour) -> Colour {
    key_colours::shown_in_565(colour)
}

/// How a key shows `colour`; `None` for black, which no light shows.
#[must_use]
pub fn key_colour_shown(colour: Colour) -> Option<Colour> {
    key_colours::shown(colour)
}

/// What came of a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Painted {
    /// The keyboard says that every light is as it should be, and that it stored them.
    Confirmed,
    /// It was asked again, and these keys have something else. Empty when it did not answer afterwards, or has another effect than was asked for.
    NotConfirmed(Vec<KeyPosition>),
}

/// Whether this device has a colour for each key.
#[must_use]
pub fn has_key_colours(snapshot: &InputSnapshot) -> bool {
    key_colours::is_listed(snapshot.ids)
}

/// What a keyboard had before its first change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    device: DeviceId,
    made: Timestamp,
    had: LightCopy,
}

/// What is wanted of one keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Paint {
    Keys(Vec<(KeyPosition, Colour)>),
    /// What these keys had before the first change.
    Originals(Vec<KeyPosition>),
    Show,
    /// The effect of then.
    OldEffect,
    /// The brightness of the whole light.
    Brightness(u8),
    /// These keys in this zone.
    Zone(Vec<KeyPosition>, u8),
    /// What this zone shows.
    Look(u8, ZoneLook),
    ShowZones,
    /// The zones and their effects of before the first change.
    ZonesBack,
}

#[derive(Default)]
pub(super) struct Table {
    dir: Option<PathBuf>,
    devices: BTreeMap<DeviceId, KeyColours>,
}

fn load(dir: &Path) -> Result<Vec<Kept>, Failure> {
    let bytes = whole::read(dir, FILE)?;
    bytes.map_or_else(
        || Ok(Vec::new()),
        |bytes| serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable),
    )
}

fn save(dir: &Path, all: &[Kept]) -> Result<(), Failure> {
    let failed = |_| Failure::Io(ErrorKind::InvalidData);
    let bytes = serde_json::to_vec(all).map_err(failed)?;
    whole::write(dir, FILE, &bytes)
}

impl Shared {
    fn key_colours(&self) -> MutexGuard<'_, Table> {
        let table = self.key_colours.lock();
        table.unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn keep_key_colours_in(&self, dir: &Path) {
        self.key_colours().dir = Some(dir.to_owned());
    }

    /// It was unplugged: what it said is not current any more.
    pub(super) fn forget_key_colours(&self, known: &Known) {
        let mut table = self.key_colours();
        for snapshot in known.snapshots.values() {
            if let Some(colours) = table.devices.get_mut(&snapshot.peripheral.id) {
                colours.current = false;
            }
        }
    }

    fn take_key_colours(
        &self,
        id: DeviceId,
        said: &key_colours::KeyColours,
        kept: Option<&LightCopy>,
        read_at: Timestamp,
    ) {
        let colours = KeyColours {
            keys: said.keys(),
            shown: said.knows_effect().then(|| said.are_shown()),
            originals: kept.map_or_else(Vec::new, |kept| said.colours_in(kept)),
            other_effect: kept.is_some_and(|kept| !said.has_the_effect_of(kept)),
            brightness: said.brightness(),
            most_brightness: said.most_brightness(),
            original_brightness: kept
                .and_then(dc_protocol::input::key_colours::KeyColours::brightness_in),
            zones: Zones {
                keys: said.zones(),
                looks: said.looks(),
                shown: said.are_zones_shown(),
                changed: kept.is_some_and(|kept| !said.has_the_zones_of(kept)),
            },
            read_at,
            current: true,
        };
        self.key_colours().devices.insert(id, colours);
        (self.repaint)();
    }
}

impl InputDevices {
    /// The colours as the keyboard said when it was last asked. `None` until [`Self::read_key_colours`] was answered.
    #[must_use]
    pub fn key_colours(&self, id: DeviceId) -> Option<KeyColours> {
        self.shared.key_colours().devices.get(&id).cloned()
    }

    /// Asks a keyboard for them.
    ///
    /// [`ApiError::NotSupported`]: this model has none ([`has_key_colours`]).
    #[must_use]
    pub fn read_key_colours(&self, id: DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::ReadKeyColours { id, done }));
        ticket
    }

    /// Gives these keys these colours, all in one go: the keyboard stores them once. The effect stays as it is.
    #[must_use]
    pub fn paint_keys(&self, id: DeviceId, keys: Vec<(KeyPosition, Colour)>) -> Ticket<Painted> {
        self.paint(id, Paint::Keys(keys))
    }

    /// Puts back what these keys had before the first change here.
    #[must_use]
    pub fn put_key_colours_back(&self, id: DeviceId, keys: Vec<KeyPosition>) -> Ticket<Painted> {
        self.paint(id, Paint::Originals(keys))
    }

    /// Chooses the effect that shows them.
    #[must_use]
    pub fn show_key_colours(&self, id: DeviceId) -> Ticket<Painted> {
        self.paint(id, Paint::Show)
    }

    /// Chooses the effect that the keyboard had before the first change here.
    #[must_use]
    pub fn put_effect_back(&self, id: DeviceId) -> Ticket<Painted> {
        self.paint(id, Paint::OldEffect)
    }

    /// Sets the brightness of the whole light, from 0 to 255, on a keyboard that has it here.
    #[must_use]
    pub fn set_key_brightness(&self, id: DeviceId, brightness: u8) -> Ticket<Painted> {
        self.paint(id, Paint::Brightness(brightness))
    }

    /// Puts these keys in the zone `zone`, from 0.
    #[must_use]
    pub fn put_keys_in_zone(
        &self,
        id: DeviceId,
        keys: Vec<KeyPosition>,
        zone: u8,
    ) -> Ticket<Painted> {
        self.paint(id, Paint::Zone(keys, zone))
    }

    /// Has the zone `zone` show `look`, and nothing else in turn with it.
    #[must_use]
    pub fn set_zone_look(&self, id: DeviceId, zone: u8, look: ZoneLook) -> Ticket<Painted> {
        self.paint(id, Paint::Look(zone, look))
    }

    /// Chooses the effect that shows the zones.
    #[must_use]
    pub fn show_zones(&self, id: DeviceId) -> Ticket<Painted> {
        self.paint(id, Paint::ShowZones)
    }

    /// Puts back the zones and their effects of before the first change here.
    #[must_use]
    pub fn put_zones_back(&self, id: DeviceId) -> Ticket<Painted> {
        self.paint(id, Paint::ZonesBack)
    }

    fn paint(&self, id: DeviceId, paint: Paint) -> Ticket<Painted> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::Paint { id, paint, done }));
        ticket
    }
}

impl Worker {
    pub(super) fn read_key_colours(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let shared = Arc::clone(&self.shared);
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        let said = desk.ask_key_colours(known, slot)?;
        let dir = shared.key_colours().dir.clone();
        let kept = dir.and_then(|dir| load(&dir).ok()).unwrap_or_default();
        let mut all = kept.iter();
        let kept = all.find(|k| k.device == id && k.had.profile() == said.profile());
        let kept = kept.map(|k| &k.had);
        shared.take_key_colours(id, &said, kept, desk.clock.now());
        Ok(())
    }

    pub(super) fn paint(&mut self, id: DeviceId, paint: Paint) -> Result<Painted, ApiError> {
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let dir = shared.key_colours().dir.clone().ok_or(refused(NO_PLACE))?;
        let _lock = whole::lock(&dir, LOCK)
            .map_err(|_| refused(NOT_KEPT))?
            .ok_or(refused(OTHER))?;
        let all = load(&dir).map_err(|_| refused(UNREADABLE))?;
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        // Where each profile has lights of its own, which one is in use says which copy counts.
        let said = key_colours::has_profiles(known.interface.model)
            .then(|| desk.ask_key_colours(known, slot))
            .transpose()?;
        let profile = said.as_ref().and_then(key_colours::KeyColours::profile);
        let mut copies = all.iter();
        let old = copies.find(|k| k.device == id && k.had.profile() == profile);
        let old = old.map(|k| k.had.clone());
        let wish = match (paint, &old) {
            (Paint::Keys(keys), old) => Wish::Paint(keys, old.clone()),
            (Paint::Show, _) => Wish::Show,
            (Paint::Originals(keys), Some(old)) => Wish::Back(keys, old.clone()),
            (Paint::OldEffect, Some(old)) => Wish::EffectBack(old.clone()),
            (Paint::Brightness(level), _) => Wish::Brightness(level),
            (Paint::Zone(keys, zone), _) => Wish::Zone(keys, zone),
            (Paint::Look(zone, look), _) => Wish::ZoneLook(zone, look),
            (Paint::ShowZones, _) => Wish::ShowZones,
            (Paint::ZonesBack, Some(old)) => Wish::ZonesBack(old.clone()),
            (Paint::Originals(_) | Paint::OldEffect | Paint::ZonesBack, None) => {
                return Err(refused(NO_ORIGINAL));
            }
        };
        let zones = matches!(wish, Wish::Zone(..) | Wish::ZoneLook(..));
        let effect = matches!(wish, Wish::Show | Wish::ShowZones | Wish::EffectBack(_));
        let mut copies = Copies { dir: &dir, all, id };
        let kept = copies.before_a_change(&desk, known, slot, said, old, zones)?;
        let model = known.interface.model;
        let talk = key_colours::change(model, known.interface.ids, wish, profile);
        let talk = talk.ok_or(refused(NOT_SENT))?;
        let end = desk.talk_key_colours(known, slot, talk)?;
        let at = desk.clock.now();
        let painted = match end {
            End::Confirmed(said) => {
                shared.take_key_colours(id, &said, Some(&kept), at);
                Painted::Confirmed
            }
            End::Differs(said, wrong) => {
                shared.take_key_colours(id, &said, Some(&kept), at);
                Painted::NotConfirmed(wrong)
            }
            End::NotConfirmed(_) => {
                // What it has now nobody knows.
                shared.key_colours().devices.remove(&id);
                Painted::NotConfirmed(Vec::new())
            }
            End::Refused(why) => return Err(refused(why)),
            End::NotRead(_) | End::Read(_) => return Err(refused(NOT_SENT)),
        };
        // The effect is also a setting of its own.
        if effect && let Err(error) = self.read_settings(id) {
            tracing::warn!(%error, "the settings were not read after the effect was changed");
        }
        Ok(painted)
    }
}

/// The copies on the disk, and whose change is asked.
struct Copies<'a> {
    dir: &'a Path,
    all: Vec<Kept>,
    id: DeviceId,
}

impl Copies<'_> {
    /// The copy to go back to, on the disk before anything is sent: `old`, completed where `zones` are to be changed and it has
    /// none, or one of what `said` or the keyboard says now.
    fn before_a_change(
        &mut self,
        desk: &Desk<'_>,
        known: &mut Known,
        slot: u8,
        said: Option<key_colours::KeyColours>,
        old: Option<LightCopy>,
        zones: bool,
    ) -> Result<LightCopy, ApiError> {
        let not_kept = |_| refused(NOT_KEPT);
        if let Some(mut old) = old {
            // A copy of an older version has no zones. It is completed before one is changed.
            if zones && old.has_no_zones() {
                let said = desk.ask_key_colours(known, slot)?;
                let (id, profile) = (self.id, said.profile());
                let mut copies = self.all.iter_mut();
                let kept = copies.find(|k| k.device == id && k.had.profile() == profile);
                if let Some(kept) = kept
                    && kept.had.take_zones_of(said.copy())
                {
                    old.clone_from(&kept.had);
                    save(self.dir, &self.all).map_err(not_kept)?;
                }
            }
            return Ok(old);
        }
        let said = match said {
            Some(said) => said,
            None => desk.ask_key_colours(known, slot)?,
        };
        let had = said.copy().clone();
        self.all.push(Kept {
            device: self.id,
            made: desk.clock.now(),
            had: had.clone(),
        });
        save(self.dir, &self.all).map_err(not_kept)?;
        Ok(had)
    }
}

impl Desk<'_> {
    fn ask_key_colours(
        &self,
        known: &mut Known,
        slot: u8,
    ) -> Result<key_colours::KeyColours, ApiError> {
        let talk = key_colours::read(known.interface.model, known.interface.ids);
        let talk = talk.ok_or(ApiError::NotSupported {
            reason: "the keys of this device have no colours of their own",
        })?;
        match self.talk_key_colours(known, slot, talk)? {
            End::Read(said) => Ok(said),
            End::Refused(why) => Err(refused(why)),
            End::Confirmed(_) | End::Differs(..) | End::NotRead(_) | End::NotConfirmed(_) => {
                Err(refused(NO_ANSWER))
            }
        }
    }

    fn talk_key_colours(
        &self,
        known: &mut Known,
        slot: u8,
        mut talk: Box<dyn Talk>,
    ) -> Result<End, ApiError> {
        let mut link = match self.bus.open(&known.interface) {
            Ok(link) => link,
            Err(error) => return Err(self.lost(known, slot, error)),
        };
        while let Some(next) = talk.next() {
            match exchange(&mut *link, &next, self.stop()) {
                Ok(Some(report)) => hear(report, |r| talk.answer(r)),
                // Told to stop.
                Ok(None) => break,
                Err(error) => {
                    self.lost(known, slot, error);
                    break;
                }
            }
        }
        Ok(talk.end())
    }
}
