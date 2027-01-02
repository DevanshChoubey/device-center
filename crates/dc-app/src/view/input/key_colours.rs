//! The page of the colour of each key (design/mock/key-colours.js, approved 2026-12-29 by the coordinator, under the owner's delegation), and its row on
//! the page of the keyboard. No egui.

use std::collections::BTreeMap;

use dc_api::ApiError;
use dc_api::input_devices::{
    Colour, InputKeys, KEY_COLOURS_NOT_TRIED, KEY_LIGHTS_NOT_SEEN, KeyColours, KeyOffer,
    KeyPosition, KeySet, Painted, ZONE_EFFECTS, ZONES_ARE_CHANGED, ZONES_NOT_TRIED, ZoneLook,
    key_colour_in_565, key_colour_shown,
};

use super::super::galaxy::WriteLine;
use super::super::kit::sentence;
use super::super::time::{Now, day_time};
use super::keys::{Choice, Count, Drawing, Opened, Picked, Picks, count, drawing, few, hint_of};
use super::names;
use super::page::off_note;
use super::rows::{COLOURS, colour_name};
use super::{InputState, Shown, name};

/// Over the page.
pub const COLOURS_HEAD: &str = "Colours";
/// The title of the row, and of the drawing.
pub const COLOUR_OF_EACH_KEY: &str = "Colour of each key";
/// The brightness of the whole light.
pub const BRIGHTNESS: &str = "Brightness";
/// Its choices, with the level each sends.
pub const LEVELS: [(&str, u8); 4] = [("25%", 64), ("50%", 128), ("75%", 191), ("100%", 255)];

/// The zones.
pub const ZONES: &str = "Zones";
/// The row that puts keys into a zone.
pub const PUT_KEYS_IN: &str = "Put the chosen keys in";

/// The other parts.
pub const ON_THE_KEYBOARD: &str = "On the keyboard";
/// The buttons.
pub const CANCEL: &str = "Cancel";
/// The same.
pub const SAVE: &str = "Save";

/// What is chosen and not saved.
pub type Draft = BTreeMap<KeyPosition, Colour>;

/// A click on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColourStep {
    /// These colours for these keys. Nothing is sent.
    Pick(Vec<(KeyPosition, Colour)>),
    /// Forget what is chosen.
    Cancel,
    /// Send all that is chosen.
    Save,
    /// Choose the effect that shows the colours.
    Show,
    /// Choose the effect of before the first change here.
    OldEffect,
    /// These keys in this zone, from 0.
    Zone(Vec<KeyPosition>, u8),
    /// What this zone shows.
    Look(u8, ZoneLook),
    /// Choose the effect that shows the zones.
    ShowZones,
    /// Put the zones and their effects back.
    ZonesBack,
    /// The brightness of the whole light.
    Brightness(u8),
}

/// What the service is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaintAsk {
    /// These colours.
    Keys(Vec<(KeyPosition, Colour)>),
    /// The effect that shows them.
    Show,
    /// The effect of before.
    OldEffect,
    /// These keys in this zone.
    Zone(Vec<KeyPosition>, u8),
    /// What this zone shows.
    Look(u8, ZoneLook),
    /// The effect that shows the zones.
    ShowZones,
    /// The zones of before.
    ZonesBack,
    /// The brightness of the whole light.
    Brightness(u8),
}

/// The same, for the line about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourAsk {
    /// So many keys.
    Save(usize),
    /// The effect that shows them.
    Show,
    /// The effect of before.
    OldEffect,
    /// Something about the zones.
    Zones,
    /// The brightness.
    Brightness,
}

/// How things stand here.
#[derive(Debug, Clone, Copy, Default)]
pub struct ColourState<'a> {
    /// What is chosen and not saved.
    pub draft: Option<&'a Draft>,
    /// What waits for the keyboard.
    pub waits: Option<ColourAsk>,
    /// How the last one ended.
    pub ended: Option<(ColourAsk, &'a Result<Painted, ApiError>)>,
    /// Whether something can be asked now.
    pub free: bool,
}

/// `old` with these; a key that is to have what it has already is not in it. Black stays out, as no light shows it.
#[must_use]
pub fn draft_with(mut old: Draft, keys: &[(KeyPosition, Colour)], now: &KeyColours) -> Draft {
    for (key, colour) in keys {
        // One that the key had or has is taken as it is.
        let is_known = |all: &[_]| all.contains(&(*key, *colour));
        let shown = if is_known(&now.originals) || is_known(&now.keys) {
            Some(*colour)
        } else {
            key_colour_shown(*colour)
        };
        let Some(shown) = shown else { continue };
        if now.keys.contains(&(*key, shown)) {
            old.remove(key);
        } else {
            old.insert(*key, shown);
        }
    }
    old
}

/// One key in the drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColourCell {
    /// Which one.
    pub position: KeyPosition,
    /// What a screen reader says.
    pub label: String,
    /// What is on it.
    pub cap: String,
    /// What it has, or what is chosen for it. `None` for a key without a light.
    pub colour: Option<Colour>,
    /// It waits for the keyboard.
    pub pending: bool,
    /// It is one of those the page is about.
    pub on: bool,
}

/// "Not sent yet", with its buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotSent {
    /// The words.
    pub text: String,
    /// Whether the buttons can be used.
    pub enabled: bool,
}

/// The row "On the keyboard".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownRow {
    /// Whether these colours are seen.
    pub title: &'static str,
    /// Why.
    pub sub: &'static str,
    /// Its button, with what it does.
    pub button: Option<(&'static str, ColourStep)>,
    /// Whether it can be used.
    pub enabled: bool,
    /// How that went.
    pub line: WriteLine,
    /// What "Try again" does.
    pub retry: Option<ColourStep>,
}

/// "Brightness", on a keyboard whose brightness is changed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrightnessView {
    /// What a click also does, and what cannot be chosen now.
    pub note: String,
    /// "Now 75%".
    pub now: String,
    /// The choice that is in use.
    pub on: Option<usize>,
    /// What "Put it back" sends, while the brightness is another one than before.
    pub back: Option<u8>,
    /// Whether something can be asked now.
    pub enabled: bool,
    /// How the last one went.
    pub line: WriteLine,
}

/// One zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneRow {
    /// Its number, from 0.
    pub zone: u8,
    /// "Zone 1: Breathing".
    pub title: String,
    /// How many keys are in it, and what else takes turns with its effect.
    pub sub: String,
    /// The effects that can be chosen, and whether each is the one now.
    pub effects: Vec<(u8, &'static str, bool)>,
    /// Its colour.
    pub colour: Colour,
    /// What it shows now, from which a chosen effect or colour is made.
    pub look: ZoneLook,
}

impl ZoneRow {
    /// What a click on this effect does.
    #[must_use]
    pub fn with_effect(&self, effect: u8) -> ColourStep {
        ColourStep::Look(
            self.zone,
            ZoneLook {
                effect,
                ..self.with_usual()
            },
        )
    }

    /// What a click on this colour does.
    #[must_use]
    pub fn with_colour(&self, colour: Colour) -> ColourStep {
        ColourStep::Look(
            self.zone,
            ZoneLook {
                colour,
                ..self.with_usual()
            },
        )
    }

    /// A zone that shows nothing gets the middle speed and an effect with one colour.
    fn with_usual(&self) -> ZoneLook {
        let mut look = self.look;
        if look.effect == 0 {
            look.effect = 1;
            look.speed = 127;
        }
        look
    }
}

/// "Zones".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZonesView {
    /// The zones.
    pub rows: Vec<ZoneRow>,
    /// The chosen keys, for the buttons that put them in a zone.
    pub keys: Vec<KeyPosition>,
    /// Whether something can be asked now.
    pub enabled: bool,
    /// Whether the keyboard shows the zones, and the button that has it do so.
    pub shown: (&'static str, bool),
    /// Whether the zones can go back.
    pub back: bool,
    /// How the last one went.
    pub line: WriteLine,
    /// Below them.
    pub footnote: String,
}

/// The page.
#[derive(Debug, Clone, PartialEq)]
pub struct ColoursView {
    /// The keyboard.
    pub drawing: Drawing,
    /// Its keys.
    pub keys: Vec<ColourCell>,
    /// The choices above it.
    pub choice: Choice,
    /// How many were changed.
    pub count: Count,
    /// How to choose a key.
    pub hint: String,
    /// The keys the page is about, in words.
    pub title: String,
    /// What they have.
    pub now: String,
    /// What they had.
    pub sub: Option<String>,
    /// The one colour of all of them.
    pub colour: Option<Colour>,
    /// Whether a colour can be chosen now.
    pub enabled: bool,
    /// The button that chooses the originals: its words, and what it does while that is something.
    pub back: (&'static str, Option<ColourStep>),
    /// Something is chosen.
    pub not_sent: Option<NotSent>,
    /// How saving went.
    pub line: WriteLine,
    /// What "Try again" does.
    pub retry: Option<ColourStep>,
    /// Whether the colours are seen; `None` where the keyboard does not say.
    pub shown: Option<ShownRow>,
    /// The brightness, where it is changed here.
    pub brightness: Option<BrightnessView>,
    /// The zones, on a keyboard that has them.
    pub zones: Option<ZonesView>,
    /// Below everything.
    pub footnote: String,
}

impl ColoursView {
    /// What a click on this colour does.
    #[must_use]
    pub fn pick(&self, colour: Colour) -> ColourStep {
        ColourStep::Pick(self.choice.keys.iter().map(|k| (k, colour)).collect())
    }
}

/// The line of the row on the page of the keyboard.
#[must_use]
pub fn colours_line(now: &KeyColours) -> String {
    count(now.changed().len()).text
}

fn of(all: &[(KeyPosition, Colour)], key: KeyPosition) -> Option<Colour> {
    all.iter().find(|(k, _)| *k == key).map(|(_, c)| *c)
}

/// The colour of the page that a light shows as `c`: a light has a hue and a saturation only, so its red is not quite the red that was chosen.
fn seen_as(c: Colour) -> Colour {
    let named = COLOURS.iter().map(|(named, _)| *named);
    let mut same = named.filter(|named| {
        *named == c || key_colour_shown(*named) == Some(c) || key_colour_in_565(*named) == c
    });
    same.next().unwrap_or(c)
}

fn name_of(c: Colour) -> String {
    colour_name(seen_as(c))
}

fn keys_in_words(n: usize) -> String {
    if n == 1 {
        "1 key".to_owned()
    } else {
        format!("{n} keys")
    }
}

fn title_of(names: &[String], picked: Picked) -> String {
    match (names.len(), picked) {
        (0, _) => "No key is chosen".to_owned(),
        (n, Picked::All) => format!("All {n} keys"),
        (1..=4, _) => super::keys::listed_of(names),
        (n, _) => format!("{n} keys"),
    }
}

/// What is known of one page.
struct Told<'a> {
    s: &'a Shown,
    now: &'a KeyColours,
    state: ColourState<'a>,
    offers: Vec<&'a KeyOffer>,
}

/// The page of `s`, with these keys chosen.
#[must_use]
pub fn colours_page(
    s: &Shown,
    keys: &InputKeys,
    now: &KeyColours,
    state: ColourState<'_>,
    opened: Opened,
    clock: &Now,
) -> ColoursView {
    let offers = keys.physical().collect();
    Told {
        s,
        now,
        state,
        offers,
    }
    .view(keys, opened, clock)
}

impl Told<'_> {
    fn has(&self, key: KeyPosition) -> Option<Colour> {
        of(&self.now.keys, key)
    }

    fn chosen(&self, key: KeyPosition) -> Option<Colour> {
        self.state.draft.and_then(|draft| draft.get(&key)).copied()
    }

    fn shows(&self, key: KeyPosition) -> Option<Colour> {
        self.chosen(key).or_else(|| self.has(key))
    }

    /// What it had before the first change here; what it has when nothing was changed.
    fn original(&self, key: KeyPosition) -> Option<Colour> {
        of(&self.now.originals, key).or_else(|| self.has(key))
    }

    fn choice(&self, picks: Picks, one: Option<KeyPosition>) -> Choice {
        let lit = self.offers.iter().map(|o| o.position);
        let lit = lit.filter(|k| self.has(*k).is_some());
        let can = KeySet::of(lit).unwrap_or_default();
        let letter = |n: &&str| {
            let mut offers = self.offers.iter();
            offers.find(|o| names::is_letter(o, n)).map(|o| o.position)
        };
        let wasd: Vec<_> = ["W", "A", "S", "D"].iter().filter_map(letter).collect();
        let has_wasd = wasd.len() == 4 && wasd.iter().all(|k| can.contains(*k));
        let only = |keys: Vec<KeyPosition>| KeySet::of(keys).unwrap_or_default();
        let (now, keys) = match picks {
            Picks::Wasd if has_wasd => (Picked::Wasd, only(wasd)),
            Picks::Own(keys) => {
                let keys = keys.iter().filter(|k| can.contains(*k)).collect();
                (Picked::Several, only(keys))
            }
            Picks::All => (Picked::All, can),
            Picks::One | Picks::Wasd => {
                let one = one.filter(|k| can.contains(*k));
                (Picked::One, only(one.into_iter().collect()))
            }
        };
        Choice {
            now,
            keys,
            can,
            wasd: has_wasd,
        }
    }

    fn names_of(&self, keys: KeySet) -> Vec<String> {
        let these = self.offers.iter().filter(|o| keys.contains(o.position));
        these.map(|o| names::plain_name(o)).collect()
    }

    fn cell(&self, offer: &KeyOffer, keys: &InputKeys, on: KeySet) -> ColourCell {
        let position = offer.position;
        let name = names::plain_name(offer);
        let colour = self.shows(position);
        let does = keys.map.value().and_then(|map| map.action(position));
        let words = colour.map_or_else(
            || "no light of its own".to_owned(),
            |c| name_of(c).to_lowercase(),
        );
        let waits = matches!(self.state.waits, Some(ColourAsk::Save(_)));
        ColourCell {
            position,
            label: format!("{name}, {words}"),
            cap: names::cap_of(offer, does),
            colour,
            pending: waits && self.chosen(position).is_some(),
            on: on.contains(position),
        }
    }

    fn view(&self, keys: &InputKeys, opened: Opened, clock: &Now) -> ColoursView {
        let is_live = self.now.current && self.s.state == InputState::On;
        let free = is_live && self.state.free;
        let first = self.offers.first().map(|o| o.position);
        let choice = self.choice(opened.picks, opened.key.or(first));
        let drawing = drawing(self.s, &self.offers);
        let chosen: Vec<KeyPosition> = choice.keys.iter().collect();
        let names = self.names_of(choice.keys);
        let mut shown: Vec<_> = chosen.iter().filter_map(|k| self.shows(*k)).collect();
        shown.sort_by_key(|c| (c.r, c.g, c.b));
        shown.dedup();
        let colour = match shown.as_slice() {
            [one] => Some(seen_as(*one)),
            _ => None,
        };
        let (line, retry) = self.saving(keys);
        ColoursView {
            keys: (self.offers.iter())
                .map(|o| self.cell(o, keys, choice.keys))
                .collect(),
            count: count(self.now.changed().len()),
            hint: hint_of(&drawing, choice.now),
            drawing,
            title: title_of(&names, choice.now),
            now: self.has_now(&chosen, colour),
            sub: self.originals(&chosen),
            colour,
            enabled: free && !chosen.is_empty(),
            back: self.back(&chosen, free),
            not_sent: self.not_sent(free),
            line,
            retry: retry.filter(|_| free),
            shown: self
                .now
                .shown
                .map(|shown| self.on_the_keyboard(shown, free)),
            brightness: self.brightness(free),
            zones: self.zones(&chosen, free),
            footnote: self.footnote(is_live, clock),
            choice,
        }
    }

    fn brightness(&self, free: bool) -> Option<BrightnessView> {
        const SAVES_ALL: &str = "One click saves all the lights of this profile. Colours or brightness that another program set without \
                                 saving are saved too, or replaced.";
        const TACHYON: &str =
            "Tachyon mode is on: this keyboard goes to 70% at most, so 75% and 100% are refused.";
        let level = self.now.brightness?;
        let percent = (u16::from(level).saturating_mul(100).saturating_add(127)) / 255;
        let it = name(self.s);
        let line = match (&self.state.waits, self.state.ended) {
            (Some(ColourAsk::Brightness), _) => WriteLine::Waiting(format!(
                "Waiting for {it} to confirm the brightness\u{2026}"
            )),
            (None, Some((ColourAsk::Brightness, end))) => match end {
                Ok(Painted::Confirmed) => WriteLine::None,
                Ok(Painted::NotConfirmed(_)) => WriteLine::NotConfirmed {
                    text: format!(
                        "{it} did not confirm the brightness. Above is what it said last."
                    ),
                },
                Err(error) => WriteLine::Refused(sentence(&error.to_string())),
            },
            _ => WriteLine::None,
        };
        Some(BrightnessView {
            note: match self.now.most_brightness {
                Some(_) => format!("{SAVES_ALL} {TACHYON}"),
                None => SAVES_ALL.to_owned(),
            },
            now: format!("Now {percent}%"),
            on: LEVELS.iter().position(|(_, l)| *l == level),
            back: self.now.original_brightness.filter(|old| *old != level),
            enabled: free,
            line,
        })
    }

    fn zones(&self, chosen: &[KeyPosition], free: bool) -> Option<ZonesView> {
        // No row and no chip of them while they are not changed from here.
        if !ZONES_ARE_CHANGED {
            return None;
        }
        if self.now.zones.keys.is_empty() {
            return None;
        }
        let it = name(self.s);
        let rows = (0_u8..)
            .zip(&self.now.zones.looks)
            .map(|(zone, (look, more))| {
                let number = u16::from(zone).saturating_add(1);
                let effect = ZONE_EFFECTS.iter().find(|(n, _)| *n == look.effect);
                let shows = match (look.effect, effect) {
                    (0, _) => "nothing",
                    (_, Some((_, words))) => words,
                    (_, None) => "an effect of the keyboard's own",
                };
                let keys = self.now.zones.keys.iter().filter(|z| z.1 == zone).count();
                let turns = match more {
                    0 => String::new(),
                    1 => " Another effect takes turns with it, set in the maker's app; choosing one here takes that out.".to_owned(),
                    n => format!(" {n} more effects take turns with it, set in the maker's app; choosing one here takes them out."),
                };
                ZoneRow {
                    zone,
                    title: format!("Zone {number}: {shows}"),
                    sub: format!("{} in it.{turns}", keys_in_words(keys)),
                    effects: ZONE_EFFECTS
                        .iter()
                        .map(|(n, words)| (*n, *words, *n == look.effect))
                        .collect(),
                    colour: seen_as(look.colour),
                    look: *look,
                }
            })
            .collect();
        let line = match (&self.state.waits, self.state.ended) {
            (Some(ColourAsk::Zones), _) => {
                WriteLine::Waiting(format!("Waiting for {it} to confirm the zones\u{2026}"))
            }
            (_, Some((ColourAsk::Zones, end))) => match end {
                Ok(Painted::Confirmed) => WriteLine::None,
                Ok(Painted::NotConfirmed(_)) => WriteLine::NotConfirmed {
                    text: format!("{it} did not confirm the zones. Above is what it said last."),
                },
                Err(error) => WriteLine::Refused(sentence(&error.to_string())),
            },
            (
                Some(
                    ColourAsk::Save(_)
                    | ColourAsk::Show
                    | ColourAsk::OldEffect
                    | ColourAsk::Brightness,
                )
                | None,
                _,
            ) => WriteLine::None,
        };
        Some(ZonesView {
            rows,
            keys: chosen.to_vec(),
            enabled: free,
            shown: if self.now.zones.shown {
                ("The keyboard shows the zones", false)
            } else {
                ("The keyboard shows something else", true)
            },
            back: self.now.zones.changed,
            line,
            footnote: format!(
                "The keyboard keeps this itself. A change is stored at once, and what the keyboard had before the first one here is kept on this \
                 computer. {ZONES_NOT_TRIED}"
            ),
        })
    }

    fn has_now(&self, chosen: &[KeyPosition], colour: Option<Colour>) -> String {
        if chosen.is_empty() {
            return "Choose keys in the drawing first".to_owned();
        }
        let Some(colour) = colour else {
            return "These keys have different colours".to_owned();
        };
        let is_draft = chosen.iter().any(|k| self.chosen(*k).is_some());
        let which = if is_draft { "Chosen" } else { "Has now" };
        format!("{which}: {}", name_of(colour).to_lowercase())
    }

    fn not_sent(&self, free: bool) -> Option<NotSent> {
        let n = self.state.draft.map(BTreeMap::len).filter(|n| *n > 0)?;
        let text = if matches!(self.state.waits, Some(ColourAsk::Save(_))) {
            "Sent, not confirmed yet.".to_owned()
        } else {
            let keys = keys_in_words(n);
            let too = if self.now.shown.is_some() {
                ""
            } else {
                " Saving also keeps colours and brightness that were chosen elsewhere and not saved, or replaces them."
            };
            format!(
                "Not sent yet: {keys}. The keyboard stores them all at once when you save.{too}"
            )
        };
        Some(NotSent {
            text,
            enabled: free,
        })
    }

    fn footnote(&self, is_live: bool, clock: &Now) -> String {
        if is_live && self.now.shown.is_none() {
            let lights = if dc_api::input_devices::key_lights_seen(self.s.ids) {
                String::new()
            } else {
                format!("{KEY_LIGHTS_NOT_SEEN} ")
            };
            return format!(
                "The keyboard keeps this itself, in the profile in use, also on another computer. These colours are seen while its effect is \
                 the one for single colours, which is chosen in the maker's app. Saving stores all the lights of the profile, so colours or \
                 brightness that another program chose and did not save are kept too, or replaced. {lights}{KEY_COLOURS_NOT_TRIED} A change counts only \
                 when the keyboard confirms it."
            );
        }
        if is_live {
            return format!(
                "The keyboard keeps this itself, also on another computer. How bright the keys are is the brightness on the page before. Its memory \
                 takes only so many saves, so choose all colours first. {KEY_COLOURS_NOT_TRIED} A change counts only when the keyboard confirms it."
            );
        }
        let from = day_time(self.now.read_at, clock);
        format!("Values from {from}. {}", off_note(self.s))
    }

    /// What the chosen keys had before the first change here.
    fn originals(&self, chosen: &[KeyPosition]) -> Option<String> {
        if chosen.is_empty() {
            return None;
        }
        let differs = |k: &KeyPosition| self.original(*k) != self.shows(*k);
        if !chosen.iter().any(differs) {
            return Some("Not changed here.".to_owned());
        }
        let mut all: Vec<_> = chosen.iter().filter_map(|k| self.original(*k)).collect();
        all.dedup();
        Some(match (all.as_slice(), chosen) {
            ([one], [_]) => format!("The original is {}.", name_of(*one).to_lowercase()),
            ([one], _) => format!("Their originals are {}.", name_of(*one).to_lowercase()),
            (_, _) => {
                "Their originals are different colours: each key gets its own back.".to_owned()
            }
        })
    }

    fn back(&self, chosen: &[KeyPosition], free: bool) -> (&'static str, Option<ColourStep>) {
        let words = if chosen.len() > 1 {
            "Put the originals back"
        } else {
            "Put the original back"
        };
        let old = chosen.iter().filter_map(|k| {
            let old = self.original(*k)?;
            (self.shows(*k) != Some(old)).then_some((*k, old))
        });
        let old: Vec<_> = old.collect();
        (
            words,
            (free && !old.is_empty()).then_some(ColourStep::Pick(old)),
        )
    }

    /// The line about saving, and what tries it again.
    fn saving(&self, keys: &InputKeys) -> (WriteLine, Option<ColourStep>) {
        let it = name(self.s);
        if let Some(ColourAsk::Save(n)) = self.state.waits {
            let text = format!("Waiting for {it} to confirm {}\u{2026}", keys_in_words(n));
            return (WriteLine::Waiting(text), None);
        }
        let Some((ColourAsk::Save(_), end)) = self.state.ended else {
            return (WriteLine::None, None);
        };
        let failed = |text| (WriteLine::NotConfirmed { text }, Some(ColourStep::Save));
        match end {
            Ok(Painted::Confirmed) => (WriteLine::None, None),
            Ok(Painted::NotConfirmed(wrong))
                if wrong.is_empty() && self.now.stores_before_reading() =>
            {
                failed(format!(
                    "{it} did not confirm the change, and can have stored it or a part of it. The page shows what it says now."
                ))
            }
            Ok(Painted::NotConfirmed(wrong)) if wrong.is_empty() => failed(format!(
                "{it} did not confirm the colours. What its keys have now is not known until it is read again."
            )),
            Ok(Painted::NotConfirmed(wrong)) => {
                let wrong = KeySet::of(wrong.iter().copied()).unwrap_or_default();
                let physical = keys.physical().filter(|o| wrong.contains(o.position));
                let names: Vec<_> = physical.map(names::plain_name).collect();
                let kept = if self.now.stores_before_reading() {
                    ". It had already stored the change, so what it did take is kept. Putting the originals back undoes it."
                } else {
                    ", and none was stored."
                };
                failed(format!(
                    "{it} did not take the colour of {}{kept} The drawing has what you chose.",
                    few(&names)
                ))
            }
            Err(error) => (WriteLine::Refused(sentence(&error.to_string())), None),
        }
    }

    fn on_the_keyboard(&self, is_shown: bool, free: bool) -> ShownRow {
        let it = name(self.s);
        let button = match (is_shown, self.now.other_effect) {
            (false, _) => Some(("Show them", ColourStep::Show)),
            (true, true) => Some(("Put the old effect back", ColourStep::OldEffect)),
            (true, false) => None,
        };
        let (line, retry) = match (self.state.waits, self.state.ended) {
            (Some(ColourAsk::Show | ColourAsk::OldEffect), _) => {
                let text = format!("Waiting for {it} to confirm the effect\u{2026}");
                (WriteLine::Waiting(text), None)
            }
            (None, Some((ask @ (ColourAsk::Show | ColourAsk::OldEffect), end))) => {
                let again = if ask == ColourAsk::Show {
                    ColourStep::Show
                } else {
                    ColourStep::OldEffect
                };
                match end {
                    Ok(Painted::Confirmed) => (WriteLine::None, None),
                    Ok(Painted::NotConfirmed(_)) => {
                        let text =
                            format!("{it} did not confirm the effect. Above is what it said last.");
                        (WriteLine::NotConfirmed { text }, Some(again))
                    }
                    Err(error) => (WriteLine::Refused(sentence(&error.to_string())), None),
                }
            }
            (Some(ColourAsk::Save(_) | ColourAsk::Zones | ColourAsk::Brightness), _)
            | (
                None,
                Some((ColourAsk::Save(_) | ColourAsk::Zones | ColourAsk::Brightness, _)) | None,
            ) => (WriteLine::None, None),
        };
        ShownRow {
            title: if is_shown {
                "The keyboard shows these colours"
            } else {
                "The keyboard shows something else"
            },
            sub: if is_shown {
                "Its effect is \"Colour of each key\"."
            } else {
                "Its effect is another one now. These colours are seen while it is \"Colour of each key\"."
            },
            button,
            enabled: free,
            line,
            retry: retry.filter(|_| free),
        }
    }
}
