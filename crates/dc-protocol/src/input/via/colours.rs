//! A colour for each key of a Keychron or Lemokey keyboard (`A8`).
//!
//! derived-upstream, facts only: the firmware the maker published, `Keychron/qmk_firmware` 57e682ca (GPL-2.0-or-later), `keyboards/keychron/common/rgb/`:
//! `keychron_rgb.c` L132-L209, L283-L291 and L331-L410 (the commands), `per_key_rgb.c` L28-L40 (the brightness is that of the whole light). No keyboard was read.
//!
//! The keyboard has a hue, a saturation and a brightness of 255 for every light, and does not use the last one: it goes back as it was read. A change is in its
//! working memory at once. Only one command writes to the memory that lasts, with everything else about its lights (`kc_rgb_save`), so that is sent once,
//! after every light was read back.
//!
//! **Zones** (`keychron_rgb.c` L212-L280 and `mixed_rgb.c`): the effect after that one, "Mixed RGB" (24), shows up to two zones, each with a list of five effects
//! that take turns. Every light is in one zone. An effect in a list is a number, hue, saturation, speed and a time in milliseconds (`keychron_rgb_type.h`,
//! L39-L45); 0 is an empty place. A change is taken at once and kept by the same `A8 02` as the colours.
//!
//! **The firmware does not check the end of the list when colours are written:** beyond the last light it would write over something else. So a keyboard
//! is only spoken to when it says exactly the number of lights that the build files have for it (`colours.txt`), and a [`Piece`] cannot be made beyond it.

use dc_core::ReadError;
use dc_core::input_keys::KeyPosition;

use super::read::{colour as colour_of, hue_and_saturation};
use super::{Ask, LightForm, LightValue, Outcome, Question, boards, version};
use crate::input::Exchange;
use crate::input::key_colours::{End, KeyColours, LightCopy, Talk, Wish, ZONES_ARE_CHANGED};

/// Which keyboard has how many lights: `scripts/keychron-colours.py`.
static LIGHTS: &str = include_str!("colours.txt");
/// The effect that shows the colours, on every keyboard in the list.
pub(in crate::input) const EFFECT: u8 = 23;
/// The version of these commands that is spoken: `PER_KEY_RGB_VER`.
const VERSION: [u8; 2] = [1, 0];
/// The most lights of a keyboard in the list, and the most in one message.
const MOST: u8 = 112;
const AT_ONCE: u8 = 9;
/// One question asks for so many columns.
const COLUMNS: [u8; 3] = [0xFF; 3];
/// What stands for a place without a light.
const NONE: u8 = 0xFF;
/// The effect that shows the zones.
pub(in crate::input) const ZONES_EFFECT: u8 = 24;
/// Zones and places in the list of each, as the firmware is built with them (`rgb_matrix_kb_config.h`).
pub(in crate::input) const ZONES: u8 = 2;
pub(in crate::input) const SLOTS: u8 = 5;
/// The most zone numbers in one question and in one change.
const REGIONS_ASKED: u8 = 29;
const REGIONS_SET: u8 = 28;
/// The most places of a list in one message, and the bytes of each.
const LIST_AT_ONCE: u8 = 3;
pub(in crate::input) const ENTRY: usize = 8;
/// How long an effect of a list runs before the next one, in milliseconds, as the keyboard has it at first.
const TIME: u32 = 5000;

const OTHER_NUMBER: &str = "this keyboard says another number of lights than its firmware should have, so its colours are left alone";
const NOT_A_KEY: &str = "this key has no light of its own";
const NO_ZONES: &str = "this keyboard has no zones";
const NO_COLOUR: &str = "a light cannot show black; turn the brightness down";
const OTHER_COPY: &str = "the copy is of a keyboard with other lights";

/// How many lights the keyboard with these ids has; `None` for one that is not in the list, or whose keys are not known.
pub(in crate::input) fn lights_of(ids: (u16, u16)) -> Option<u8> {
    let start = format!("{:04x} {:04x} ", ids.0, ids.1);
    let line = LIGHTS.lines().find_map(|line| line.strip_prefix(&start))?;
    let count = line.split(' ').next()?.parse().ok()?;
    boards::find(ids).map(|_| count).filter(|c| *c <= MOST)
}

/// The colours of a few lights that lie side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Piece {
    from: u8,
    count: u8,
    colours: [[u8; 3]; AT_ONCE as usize],
}

impl Piece {
    /// `None` when one of them is beyond the last of the `lights` of the keyboard.
    fn new(lights: u8, from: u8, colours: &[[u8; 3]]) -> Option<Self> {
        let count = u8::try_from(colours.len()).ok()?;
        let fits = (1..=AT_ONCE).contains(&count) && from.checked_add(count)? <= lights;
        let mut all = [[0; 3]; AT_ONCE as usize];
        all.iter_mut().zip(colours).for_each(|(to, c)| *to = *c);
        (fits && lights <= MOST).then_some(Self {
            from,
            count,
            colours: all,
        })
    }
}

/// What is sent after `A8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lights {
    Version,
    Count,
    /// Which light each key of this row has.
    Row(u8),
    /// The colours of so many lights, from this one on.
    Colours(u8, u8),
    Set(Piece),
    /// Stores everything about its lights.
    Store,
    /// How many zones, and places in the list of each.
    Zones,
    /// The zones of so many lights, from this one on.
    Regions(u8, u8),
    /// The same written.
    SetRegions(u8, u8, [u8; REGIONS_SET as usize]),
    /// So many places of the list of a zone, from this one on.
    Effects(u8, u8, u8),
    /// The same written.
    SetEffects(u8, u8, u8, [[u8; ENTRY]; LIST_AT_ONCE as usize]),
}

impl Lights {
    /// The bytes that name it, with `A8`. The answer starts with the same ones, and then says whether it was taken.
    pub(super) fn head(self) -> Vec<u8> {
        let command = match self {
            Self::Version => 0x01,
            Self::Store => 0x02,
            Self::Count => 0x05,
            Self::Row(_) => 0x06,
            Self::Colours(..) => 0x09,
            Self::Set(_) => 0x0A,
            Self::Zones => 0x0B,
            Self::Regions(..) => 0x0C,
            Self::SetRegions(..) => 0x0D,
            Self::Effects(..) => 0x0E,
            Self::SetEffects(..) => 0x0F,
        };
        vec![0xA8, command]
    }

    /// What follows them.
    pub(super) fn rest(self) -> Vec<u8> {
        match self {
            Self::Version | Self::Count | Self::Store | Self::Zones => Vec::new(),
            Self::SetRegions(from, count, regions) => {
                let mut rest = vec![from, count];
                rest.extend(regions.iter().take(count.into()));
                rest
            }
            Self::Effects(zone, from, count) => vec![zone, from, count],
            Self::SetEffects(zone, from, count, entries) => {
                let mut rest = vec![zone, from, count];
                rest.extend(entries.iter().take(count.into()).flatten());
                rest
            }
            Self::Row(row) => [&[row][..], &COLUMNS].concat(),
            Self::Colours(from, count) | Self::Regions(from, count) => vec![from, count],
            Self::Set(piece) => {
                let colours = piece.colours.iter().take(piece.count.into());
                let mut rest = vec![piece.from, piece.count];
                rest.extend(colours.flatten());
                rest
            }
        }
    }

    pub(super) fn changes(self) -> bool {
        match self {
            Self::Version
            | Self::Count
            | Self::Row(_)
            | Self::Colours(..)
            | Self::Zones
            | Self::Regions(..)
            | Self::Effects(..) => false,
            Self::Set(_) | Self::Store | Self::SetRegions(..) | Self::SetEffects(..) => true,
        }
    }

    /// What has these bytes after `A8`, when it is one that may be sent.
    pub(super) fn of(after: &[u8]) -> Option<Self> {
        let [command, first, second, ..] = *after else {
            return None;
        };
        match command {
            0x01 => Some(Self::Version),
            0x02 => Some(Self::Store),
            0x05 => Some(Self::Count),
            0x06 => (first < super::MOST).then_some(Self::Row(first)),
            0x09 => {
                let fits = (1..=AT_ONCE).contains(&second) && first.checked_add(second)? <= MOST;
                fits.then_some(Self::Colours(first, second))
            }
            0x0A => {
                let (colours, _) = after.get(3..)?.as_chunks::<3>();
                let colours = colours.get(..usize::from(second))?;
                Piece::new(MOST, first, colours).map(Self::Set)
            }
            0x0B => Some(Self::Zones),
            0x0C => {
                let fits =
                    (1..=REGIONS_ASKED).contains(&second) && first.checked_add(second)? <= MOST;
                fits.then_some(Self::Regions(first, second))
            }
            0x0D => {
                let fits =
                    (1..=REGIONS_SET).contains(&second) && first.checked_add(second)? <= MOST;
                let values = after.get(3..)?.get(..usize::from(second))?;
                let mut all = [0; REGIONS_SET as usize];
                all.get_mut(..values.len())?.copy_from_slice(values);
                let zones = values.iter().all(|z| *z < ZONES);
                (fits && zones).then_some(Self::SetRegions(first, second, all))
            }
            0x0E | 0x0F => {
                let count = *after.get(3)?;
                let fits = first < ZONES
                    && (1..=LIST_AT_ONCE).contains(&count)
                    && second.checked_add(count)? <= SLOTS;
                if !fits {
                    return None;
                }
                if command == 0x0E {
                    return Some(Self::Effects(first, second, count));
                }
                let (entries, _) = after.get(4..)?.as_chunks::<ENTRY>();
                let entries = entries.get(..usize::from(count))?;
                // No effect from the zones onwards can be in a list.
                if entries.iter().any(|[effect, ..]| *effect >= ZONES_EFFECT) {
                    return None;
                }
                let mut all = [[0; ENTRY]; LIST_AT_ONCE as usize];
                all.iter_mut().zip(entries).for_each(|(to, e)| *to = *e);
                Some(Self::SetEffects(first, second, count, all))
            }
            _ => None,
        }
    }
}

/// Where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Before,
    After,
    Storing,
}

/// Reads the colours, and changes them once.
#[derive(Debug)]
pub(in crate::input) struct Dialog {
    ids: (u16, u16),
    wish: Option<Wish>,
    stage: Stage,
    question: Option<Question>,
    /// Which light each key has, and what is read now.
    places: Vec<(u8, u8)>,
    now: LightCopy,
    asked: LightCopy,
    /// Whether it said that it has the zones this program knows.
    zoned: bool,
    /// What is still to be sent, the last one first.
    writes: Vec<Ask>,
    sent: bool,
    end: Option<End>,
}

const NOTHING: LightCopy = LightCopy {
    lights: Vec::new(),
    effect: 0,
    zones: Vec::new(),
    lists: Vec::new(),
    rgb565: false,
    brightness: None,
    profile: None,
};

impl Dialog {
    pub(in crate::input) fn begin(ids: (u16, u16), wish: Option<Wish>) -> Box<dyn Talk> {
        Box::new(Self {
            ids,
            wish,
            stage: Stage::Before,
            question: Some(Question::new(Ask::Version)),
            places: Vec::new(),
            now: NOTHING,
            asked: NOTHING,
            zoned: false,
            writes: Vec::new(),
            sent: false,
            end: None,
        })
    }

    fn count(&self) -> u8 {
        lights_of(self.ids).unwrap_or(0)
    }

    fn finish(&mut self, end: End) -> Option<Ask> {
        self.end = Some(end);
        None
    }

    fn fail(&mut self, error: ReadError) -> Option<Ask> {
        self.finish(if self.sent {
            End::NotConfirmed(error)
        } else {
            End::NotRead(error)
        })
    }

    fn state(&self) -> KeyColours {
        KeyColours::of(self.places.clone(), self.now.clone())
    }

    /// The next colours to ask for, and the effect after the last.
    fn next_colours(&self) -> Ask {
        let from = u8::try_from(self.now.lights.len()).unwrap_or(u8::MAX);
        match self.count().saturating_sub(from) {
            0 if self.stage == Stage::Before => Ask::Colours(Lights::Zones),
            0 if self.zoned => self.next_zones(),
            0 => Ask::Light(LightForm::Matrix, LightValue::Effect),
            left => Ask::Colours(Lights::Colours(from, left.min(AT_ONCE))),
        }
    }

    /// The next zones of lights or places of lists to ask for, and the effect after the last.
    fn next_zones(&self) -> Ask {
        let from = u8::try_from(self.now.zones.len()).unwrap_or(u8::MAX);
        let left = self.count().saturating_sub(from);
        if left > 0 {
            return Ask::Colours(Lights::Regions(from, left.min(REGIONS_ASKED)));
        }
        let have = u8::try_from(self.now.lists.len()).unwrap_or(u8::MAX);
        let (zone, slot) = (have / SLOTS, have % SLOTS);
        if zone < ZONES {
            let count = SLOTS.saturating_sub(slot).min(LIST_AT_ONCE);
            return Ask::Colours(Lights::Effects(zone, slot, count));
        }
        Ask::Light(LightForm::Matrix, LightValue::Effect)
    }

    fn next_row(&self, row: u8) -> Ask {
        let rows = boards::find(self.ids).map_or(0, |b| b.rows);
        if row < rows {
            Ask::Colours(Lights::Row(row))
        } else {
            self.next_colours()
        }
    }

    /// Takes in what came of `ask`, and says what is next.
    fn after(&mut self, ask: Ask, outcome: &Outcome) -> Option<Ask> {
        if let Ask::SetLight(..)
        | Ask::Colours(Lights::Set(_) | Lights::SetRegions(..) | Lights::SetEffects(..)) = ask
        {
            // Whatever it says to a change, only what is read counts.
            return self.write();
        }
        // A keyboard that does not know of zones has colours all the same.
        if ask == Ask::Colours(Lights::Zones) {
            self.zoned = matches!(outcome, Outcome::Values(v) if v.starts_with(&[0, ZONES, SLOTS]));
            return Some(if self.zoned {
                self.next_zones()
            } else {
                Ask::Light(LightForm::Matrix, LightValue::Effect)
            });
        }
        let values = match outcome {
            Outcome::Values(values) => values.as_slice(),
            Outcome::Refused => return self.fail(ReadError::NotReported),
            Outcome::Silent => return self.fail(ReadError::NoReply),
        };
        match (ask, values) {
            (Ask::Version, _) if version(outcome).is_some() => Some(Ask::Colours(Lights::Version)),
            (Ask::Colours(Lights::Version), [0, low, high, ..]) if [*low, *high] == VERSION => {
                Some(Ask::Colours(Lights::Count))
            }
            (Ask::Colours(Lights::Count), [0, count, ..]) => {
                if *count == self.count() && *count > 0 {
                    Some(self.next_row(0))
                } else {
                    self.finish(End::Refused(OTHER_NUMBER))
                }
            }
            (Ask::Colours(Lights::Row(row)), [0, lights @ ..]) => {
                if self.take_row(row, lights) {
                    Some(self.next_row(row.saturating_add(1)))
                } else {
                    self.finish(End::Refused(OTHER_NUMBER))
                }
            }
            (Ask::Colours(Lights::Colours(_, count)), [0, colours @ ..]) => {
                let (colours, _) = colours.as_chunks::<3>();
                self.now.lights.extend(colours.iter().take(count.into()));
                Some(self.next_colours())
            }
            (Ask::Colours(Lights::Regions(_, count)), [0, zones @ ..]) => {
                let zones = zones.get(..count.into());
                match zones.filter(|z| z.iter().all(|z| *z < ZONES)) {
                    Some(zones) => {
                        self.now.zones.extend(zones);
                        Some(self.next_zones())
                    }
                    None => self.fail(ReadError::NotReported),
                }
            }
            (Ask::Colours(Lights::Effects(_, _, count)), [0, entries @ ..]) => {
                let (entries, _) = entries.as_chunks::<ENTRY>();
                let entries = entries.get(..count.into());
                match entries {
                    Some(entries) => {
                        self.now.lists.extend(entries.iter().copied());
                        Some(self.next_zones())
                    }
                    None => self.fail(ReadError::NotReported),
                }
            }
            (Ask::Light(..), [effect, ..]) => {
                self.now.effect = *effect;
                self.all_is_read()
            }
            (Ask::Colours(Lights::Store), [0, ..]) | (Ask::SaveLight(_), _) => {
                self.finish(End::Confirmed(self.state()))
            }
            _ => self.fail(ReadError::NotReported),
        }
    }

    /// Whether every light that a key has is one of those there are, and no two keys have the same.
    fn take_row(&mut self, row: u8, lights: &[u8]) -> bool {
        let Some(board) = boards::find(self.ids) else {
            return false;
        };
        for (col, light) in (0..board.cols).zip(lights) {
            let place = row.checked_mul(board.cols).and_then(|p| p.checked_add(col));
            let Some(place) = place.filter(|p| board.has((*p).into())) else {
                continue;
            };
            if *light == NONE {
                continue;
            }
            if *light >= self.count() || self.places.iter().any(|(_, l)| l == light) {
                return false;
            }
            self.places.push((place, *light));
        }
        true
    }

    fn all_is_read(&mut self) -> Option<Ask> {
        let Some(wish) = &self.wish else {
            return self.finish(End::Read(self.state()));
        };
        if self.stage == Stage::Before {
            let asked = match self.wanted(wish) {
                Ok(asked) => asked,
                Err(why) => return self.finish(End::Refused(why)),
            };
            if asked == self.now {
                return self.finish(End::Confirmed(self.state()));
            }
            self.writes = self.to_send(&asked);
            self.asked = asked;
            return self.write();
        }
        if self.now == self.asked {
            self.stage = Stage::Storing;
            let of_the_light = matches!(wish, Wish::Show | Wish::ShowZones | Wish::EffectBack(_));
            return Some(if of_the_light {
                Ask::SaveLight(LightForm::Matrix)
            } else {
                Ask::Colours(Lights::Store)
            });
        }
        let light = |of: &LightCopy, at: u8| of.lights.get(usize::from(at)).copied();
        let wrong = self.places.iter();
        let wrong = wrong.filter(|(_, at)| light(&self.now, *at) != light(&self.asked, *at));
        let wrong = wrong.map(|(place, _)| (*place).into()).collect();
        self.finish(End::Differs(self.state(), wrong))
    }

    /// What the keyboard should have then.
    fn wanted(&self, wish: &Wish) -> Result<LightCopy, &'static str> {
        let of_zones = matches!(
            wish,
            Wish::Zone(..) | Wish::ZoneLook(..) | Wish::ShowZones | Wish::ZonesBack(_)
        );
        if of_zones && !ZONES_ARE_CHANGED {
            return Err("changing the zones waits for the owner's yes");
        }
        let mut asked = self.now.clone();
        let light = |position: KeyPosition| {
            let of = |(place, _): &&(u8, u8)| KeyPosition::from(*place) == position;
            let found = self.places.iter().find(of);
            found.map(|(_, at)| usize::from(*at)).ok_or(NOT_A_KEY)
        };
        match wish {
            Wish::Paint(keys, copy) => {
                let copy = copy
                    .as_ref()
                    .filter(|c| c.lights.len() == asked.lights.len());
                for (position, colour) in keys {
                    let at = light(*position)?;
                    let light = asked.lights.get_mut(at).ok_or(NOT_A_KEY)?;
                    let old = copy.and_then(|copy| copy.lights.get(at));
                    if let Some(old) = old.filter(|[h, s, _]| colour_of(*h, *s) == *colour) {
                        *light = *old;
                        continue;
                    }
                    let [hue, saturation] = hue_and_saturation(*colour).ok_or(NO_COLOUR)?;
                    let [.., brightness] = *light;
                    *light = [hue, saturation, brightness];
                }
            }
            Wish::Back(keys, copy) => {
                if copy.lights.len() != asked.lights.len() {
                    return Err(OTHER_COPY);
                }
                for position in keys {
                    let at = light(*position)?;
                    let old = copy.lights.get(at).ok_or(NOT_A_KEY)?;
                    *asked.lights.get_mut(at).ok_or(NOT_A_KEY)? = *old;
                }
            }
            Wish::Zone(..) | Wish::ZoneLook(..) | Wish::ZonesBack(_) => {
                self.wanted_zones(wish, &mut asked)?;
            }
            Wish::Show => asked.effect = EFFECT,
            Wish::Brightness(_) => {
                return Err("the brightness of this keyboard is on the page before");
            }
            Wish::ShowZones => {
                if asked.zones.is_empty() {
                    return Err(NO_ZONES);
                }
                asked.effect = ZONES_EFFECT;
            }
            Wish::EffectBack(copy) => asked.effect = copy.effect,
        }
        Ok(asked)
    }

    /// The same for a wish about the zones.
    fn wanted_zones(&self, wish: &Wish, asked: &mut LightCopy) -> Result<(), &'static str> {
        let light = |position: KeyPosition| {
            let of = |(place, _): &&(u8, u8)| KeyPosition::from(*place) == position;
            let found = self.places.iter().find(of);
            found.map(|(_, at)| usize::from(*at)).ok_or(NOT_A_KEY)
        };
        match wish {
            Wish::Zone(keys, zone) => {
                if asked.zones.is_empty() || *zone >= ZONES {
                    return Err(NO_ZONES);
                }
                for position in keys {
                    let at = light(*position)?;
                    *asked.zones.get_mut(at).ok_or(NOT_A_KEY)? = *zone;
                }
            }
            Wish::ZoneLook(zone, look) => {
                if asked.lists.is_empty() || *zone >= ZONES {
                    return Err(NO_ZONES);
                }
                let [hue, saturation] = hue_and_saturation(look.colour).ok_or(NO_COLOUR)?;
                let [a, b, c, d] = TIME.to_le_bytes();
                let first = [look.effect, hue, saturation, look.speed, a, b, c, d];
                let start = usize::from(*zone).saturating_mul(SLOTS.into());
                let places = asked
                    .lists
                    .get_mut(start..start.saturating_add(SLOTS.into()));
                let places = places.ok_or(NO_ZONES)?;
                // The same again changes nothing, not even the time.
                let has = places.first().is_some_and(|f| f[..4] == first[..4]);
                let alone = places.iter().skip(1).all(|e| e[0] == 0);
                if !(has && alone) {
                    places.fill([0; ENTRY]);
                    *places.first_mut().ok_or(NO_ZONES)? = first;
                }
            }
            Wish::ZonesBack(copy) => {
                let same = copy.zones.len() == asked.zones.len() && !copy.zones.is_empty();
                if !same || copy.lists.len() != asked.lists.len() {
                    return Err(OTHER_COPY);
                }
                asked.zones.clone_from(&copy.zones);
                asked.lists.clone_from(&copy.lists);
            }
            Wish::Paint(..)
            | Wish::Back(..)
            | Wish::Show
            | Wish::ShowZones
            | Wish::EffectBack(_)
            | Wish::Brightness(_) => {}
        }
        Ok(())
    }

    /// The messages for that, the last one first. Lights that stay as they are are sent only between two that change.
    fn to_send(&self, asked: &LightCopy) -> Vec<Ask> {
        let mut writes = Vec::new();
        let differs = |at: usize| asked.lights.get(at) != self.now.lights.get(at);
        let mut at = 0_usize;
        while at < asked.lights.len() {
            if !differs(at) {
                at = at.saturating_add(1);
                continue;
            }
            let end = at.saturating_add(AT_ONCE.into()).min(asked.lights.len());
            let last = (at..end).rev().find(|n| differs(*n)).unwrap_or(at);
            let colours = asked.lights.get(at..=last).unwrap_or_default();
            let piece = u8::try_from(at)
                .ok()
                .and_then(|from| Piece::new(self.count(), from, colours));
            writes.extend(piece.map(|piece| Ask::Colours(Lights::Set(piece))));
            at = last.saturating_add(1);
        }
        self.zone_writes(asked, &mut writes);
        if asked.effect != self.now.effect {
            let effect = [asked.effect, 0];
            writes.push(Ask::SetLight(LightForm::Matrix, LightValue::Effect, effect));
        }
        writes.reverse();
        writes
    }

    /// The changes of zones and lists.
    fn zone_writes(&self, asked: &LightCopy, writes: &mut Vec<Ask>) {
        let differs = |at: &usize| asked.zones.get(*at) != self.now.zones.get(*at);
        let mut at = 0_usize;
        while let Some(from) = (at..asked.zones.len()).find(differs) {
            let end = from
                .saturating_add(REGIONS_SET.into())
                .min(asked.zones.len());
            let last = (from..end).rev().find(differs).unwrap_or(from);
            let zones = asked.zones.get(from..=last).unwrap_or_default();
            let mut all = [0; REGIONS_SET as usize];
            if let (Some(to), Ok(from), Ok(count)) = (
                all.get_mut(..zones.len()),
                u8::try_from(from),
                u8::try_from(zones.len()),
            ) {
                to.copy_from_slice(zones);
                writes.push(Ask::Colours(Lights::SetRegions(from, count, all)));
            }
            at = last.saturating_add(1);
        }
        for zone in 0..ZONES {
            for slot in (0..SLOTS).step_by(LIST_AT_ONCE.into()) {
                let count = SLOTS.saturating_sub(slot).min(LIST_AT_ONCE);
                let start = usize::from(zone)
                    .saturating_mul(SLOTS.into())
                    .saturating_add(slot.into());
                let range = start..start.saturating_add(count.into());
                let Some(entries) = asked.lists.get(range.clone()) else {
                    return;
                };
                if self.now.lists.get(range) != Some(entries) {
                    let mut all = [[0; ENTRY]; LIST_AT_ONCE as usize];
                    all.iter_mut().zip(entries).for_each(|(to, e)| *to = *e);
                    writes.push(Ask::Colours(Lights::SetEffects(zone, slot, count, all)));
                }
            }
        }
    }

    fn write(&mut self) -> Option<Ask> {
        self.stage = Stage::After;
        self.sent = true;
        self.writes.pop().or_else(|| {
            self.now = NOTHING;
            Some(self.next_colours())
        })
    }
}

impl Talk for Dialog {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            let question = self.question.as_mut()?;
            let ask = question.ask;
            if let Some(exchange) = question.next() {
                return Some(exchange);
            }
            self.question = self.after(ask, &Outcome::Silent).map(Question::new);
        }
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(question) = self.question.as_mut() else {
            return;
        };
        let ask = question.ask;
        if let Some(outcome) = question.answer(report) {
            self.question = self.after(ask, &outcome).map(Question::new);
        }
    }

    fn end(&self) -> End {
        let unfinished = || {
            if self.sent {
                End::NotConfirmed(ReadError::NotReadYet)
            } else {
                End::NotRead(ReadError::NotReadYet)
            }
        };
        self.end.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod tests;
