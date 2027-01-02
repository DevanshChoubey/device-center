//! `dcx input colours`: the colour of each key, on keyboards that keep one for every light.

use std::io::Write as _;

use clap::Subcommand;
use dc_api::Ticket;
use dc_api::input_devices::{
    Colour, InputDevices, InputKeys, KEY_COLOURS_NOT_TRIED, KEY_LIGHTS_NOT_SEEN, KeyColours,
    KeyPosition, Painted, ZONE_EFFECTS, ZONES_ARE_CHANGED, ZONES_NOT_TRIED, ZoneLook,
    has_key_colours,
};
use dc_core::DeviceId;

use crate::args_input::colour;
use crate::input::{failed, find};
use crate::input_keys::key_of;
use crate::{Failure, NOT_CONFIRMED, USAGE, say};

/// What to do with them.
#[derive(Debug, Clone, Subcommand)]
pub(crate) enum ColoursCommand {
    /// Give keys a colour, all in one go. The keyboard stores them once, and keeps its effect.
    Set {
        /// A key as `dcx input keys` lists it, or `all`, and six hex digits: w=ff0000 a=ff0000.
        #[arg(required = true, value_name = "KEY=COLOUR", value_parser = pair)]
        keys: Vec<(String, Colour)>,
    },
    /// Put back the colours that keys had before the first change here.
    Back {
        /// The keys; without any, all that were changed.
        keys: Vec<String>,
    },
    /// Choose the effect that shows these colours.
    Show,
    /// Choose the effect again that the keyboard had before the first change here.
    OldEffect,
    /// Set the brightness of the whole light, in percent, on a Wooting.
    Brightness {
        /// 0 to 100.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=100))]
        percent: u8,
    },
    /// Put keys in a zone, on a keyboard that has zones.
    // Closed until the owner says yes (`ZONES_ARE_CHANGED`).
    #[command(hide = !ZONES_ARE_CHANGED)]
    Zone {
        /// 1 or 2.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=2))]
        zone: u8,
        /// Keys as `dcx input keys` lists them.
        #[arg(required = true)]
        keys: Vec<String>,
    },
    /// Have a zone show one effect. Effects that the maker's app had in turn with it are taken out; zones-back brings them again.
    // Closed until the owner says yes (`ZONES_ARE_CHANGED`).
    #[command(hide = !ZONES_ARE_CHANGED)]
    ZoneEffect {
        /// 1 or 2.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=2))]
        zone: u8,
        /// The effect: one-colour, breathing, all-colours, moving, typing-heat, pressed-key or splash.
        #[arg(value_parser = effect_of)]
        effect: u8,
        /// Its colour, six hex digits.
        #[arg(value_parser = colour)]
        colour: Colour,
        /// From 0 to 255.
        #[arg(long, default_value_t = 127)]
        speed: u8,
    },
    /// Choose the effect that shows the zones.
    // Closed until the owner says yes (`ZONES_ARE_CHANGED`).
    #[command(hide = !ZONES_ARE_CHANGED)]
    ShowZones,
    /// Put back the zones and their effects of before the first change here.
    // Closed until the owner says yes (`ZONES_ARE_CHANGED`).
    #[command(hide = !ZONES_ARE_CHANGED)]
    ZonesBack,
}

/// The words of `dcx` for the effects of [`ZONE_EFFECTS`], in their order.
const EFFECT_WORDS: [&str; 7] = [
    "one-colour",
    "breathing",
    "all-colours",
    "moving",
    "typing-heat",
    "pressed-key",
    "splash",
];

fn effect_of(text: &str) -> Result<u8, String> {
    let at = EFFECT_WORDS.iter().position(|word| *word == text);
    let found = at.and_then(|at| ZONE_EFFECTS.get(at));
    found
        .map(|(number, _)| *number)
        .ok_or_else(|| format!("an effect is one of {}", EFFECT_WORDS.join(", ")))
}

fn word_of(number: u8) -> &'static str {
    let at = ZONE_EFFECTS.iter().position(|(n, _)| *n == number);
    at.and_then(|at| EFFECT_WORDS.get(at))
        .map_or("an effect of the keyboard's own", |word| word)
}

fn pair(text: &str) -> Result<(String, Colour), String> {
    let both = text.rsplit_once('=').filter(|(key, _)| !key.is_empty());
    let (key, hex) = both.ok_or("give a key and a colour, such as w=ff0000")?;
    Ok((key.to_owned(), colour(hex)?))
}

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    command: Option<&ColoursCommand>,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    if !has_key_colours(&device) {
        let text = "Device Center knows no colours of single keys for this device. `dcx input status` shows its light.";
        return Err(Failure::new(1, text));
    }
    let id = device.peripheral.id;
    devices.read_keys(id).wait().map_err(|e| failed(&e))?;
    let read = devices.read_key_colours(id).wait();
    read.map_err(|e| failed(&e))?;
    let device = find(devices, query)?;
    let no_keys = || Failure::new(1, "The keyboard did not say which keys it has.");
    let keys = device.keys.as_ref().ok_or_else(no_keys)?;
    let now = said(devices, id)?;
    let Some(command) = command else {
        return list(keys, &now, device.ids);
    };
    if let Some(warning) = warning(command, now.stores_before_reading()) {
        writeln!(std::io::stderr().lock(), "{warning}")?;
    }
    let of_zones = matches!(
        command,
        ColoursCommand::Zone { .. }
            | ColoursCommand::ZoneEffect { .. }
            | ColoursCommand::ShowZones
            | ColoursCommand::ZonesBack
    );
    if of_zones && !ZONES_ARE_CHANGED {
        let text = "Changing the zones is not offered yet: it waits for the owner's yes.";
        return Err(Failure::new(1, text));
    }
    let Some(ticket) = send(devices, id, keys, &now, command)? else {
        return Ok(0);
    };
    let about_zones = matches!(
        command,
        ColoursCommand::Zone { .. }
            | ColoursCommand::ZoneEffect { .. }
            | ColoursCommand::ShowZones
            | ColoursCommand::ZonesBack
    );
    match ticket.wait().map_err(|e| failed(&e))? {
        Painted::Confirmed => {
            say("Confirmed by the keyboard.")?;
            let after = said(devices, id)?;
            if about_zones {
                if !after.zones.shown {
                    say(ZONES_HIDDEN)?;
                }
                say(ZONES_NOT_TRIED)?;
            } else if after.shown == Some(false) {
                say(HIDDEN)?;
            }
            Ok(0)
        }
        Painted::NotConfirmed(wrong) if wrong.is_empty() => {
            say("The keyboard did not confirm it. What it has now is not known.")?;
            Ok(NOT_CONFIRMED)
        }
        Painted::NotConfirmed(wrong) => {
            let names: Vec<&str> = wrong.iter().map(|key| name(keys, *key)).collect();
            let names = names.join(", ");
            let stored = if now.stores_before_reading() {
                "The change was already stored, so what it did take is kept; `dcx input colours <device> back` puts the old colours back."
            } else {
                "It was not told to store any of them."
            };
            say(&format!(
                "The keyboard did not take the colour of: {names}. {stored}"
            ))?;
            Ok(NOT_CONFIRMED)
        }
    }
}

/// What to know before a change that saves more than was asked for, on a keyboard that stores all the lights of the profile at once.
fn warning(command: &ColoursCommand, stores_before_reading: bool) -> Option<&'static str> {
    let saves = matches!(
        command,
        ColoursCommand::Set { .. }
            | ColoursCommand::Back { .. }
            | ColoursCommand::Brightness { .. }
    );
    (saves && stores_before_reading).then_some(
        "This saves all the lights of this profile. Colours or brightness that another program set without saving are saved too, or \
         replaced.",
    )
}

/// Asks the keyboard for the change of `command`; `None` when there is nothing to change.
fn send(
    devices: &InputDevices,
    id: DeviceId,
    keys: &InputKeys,
    now: &KeyColours,
    command: &ColoursCommand,
) -> Result<Option<Ticket<Painted>>, Failure> {
    Ok(Some(match command {
        ColoursCommand::Set { keys: wanted } => {
            devices.paint_keys(id, wanted_of(keys, now, wanted)?)
        }
        ColoursCommand::Back { keys: named } => {
            let all: Result<Vec<_>, _> = named.iter().map(|key| key_of(keys, key)).collect();
            let all = if named.is_empty() {
                now.changed()
            } else {
                all?
            };
            if all.is_empty() {
                say("No key has another colour than before the first change here.")?;
                return Ok(None);
            }
            devices.put_key_colours_back(id, all)
        }
        ColoursCommand::Show => devices.show_key_colours(id),
        ColoursCommand::OldEffect => devices.put_effect_back(id),
        ColoursCommand::Brightness { percent } => {
            let level = (u16::from(*percent).saturating_mul(255).saturating_add(50)) / 100;
            let level = u8::try_from(level).unwrap_or(u8::MAX);
            devices.set_key_brightness(id, level)
        }
        ColoursCommand::Zone { zone, keys: named } => {
            let all: Result<Vec<_>, _> = named.iter().map(|key| key_of(keys, key)).collect();
            devices.put_keys_in_zone(id, all?, zone.saturating_sub(1))
        }
        ColoursCommand::ZoneEffect {
            zone,
            effect,
            colour,
            speed,
        } => {
            let look = ZoneLook {
                effect: *effect,
                colour: *colour,
                speed: *speed,
            };
            devices.set_zone_look(id, zone.saturating_sub(1), look)
        }
        ColoursCommand::ShowZones => devices.show_zones(id),
        ColoursCommand::ZonesBack => devices.put_zones_back(id),
    }))
}

const ZONES_HIDDEN: &str = "The keyboard shows another effect now, so the zones are not seen. `dcx input colours <device> show-zones` changes that.";

const WOOTING_LIGHTS: &str = "These colours are seen while its effect is the one for single colours, which is chosen in the maker's app. Saving stores all the lights of the profile: colours or brightness that another program chose and did not save are kept too, or replaced.";

const HIDDEN: &str = "The keyboard shows another effect now, so these colours are not seen. `dcx input colours <device> show` changes that.";

fn said(devices: &InputDevices, id: DeviceId) -> Result<KeyColours, Failure> {
    let no_answer = || Failure::new(1, "The keyboard did not say which colours its keys have.");
    devices.key_colours(id).ok_or_else(no_answer)
}

fn name(keys: &InputKeys, key: KeyPosition) -> &str {
    let offer = keys.offers.iter().find(|o| o.position == key);
    offer.map_or("a key without a name", |o| o.name.as_str())
}

fn wanted_of(
    keys: &InputKeys,
    now: &KeyColours,
    wanted: &[(String, Colour)],
) -> Result<Vec<(KeyPosition, Colour)>, Failure> {
    let mut all: Vec<(KeyPosition, Colour)> = Vec::new();
    for (key, colour) in wanted {
        let these: Vec<KeyPosition> = if key.eq_ignore_ascii_case("all") {
            now.keys.iter().map(|(key, _)| *key).collect()
        } else {
            vec![key_of(keys, key)?]
        };
        for key in these {
            if !now.keys.iter().any(|(k, _)| *k == key) {
                let text = format!("{} has no light of its own.", name(keys, key));
                return Err(Failure::new(USAGE, text));
            }
            // The last one that is named counts: all=0000ff w=ff0000.
            all.retain(|(k, _)| *k != key);
            all.push((key, *colour));
        }
    }
    Ok(all)
}

fn list(keys: &InputKeys, now: &KeyColours, ids: (u16, u16)) -> Result<u8, Failure> {
    let hex = |c: &Colour| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    for (key, colour) in &now.keys {
        let old = now.originals.iter().find(|(k, c)| k == key && c != colour);
        let old = old.map_or_else(String::new, |(_, c)| format!(" (was {})", hex(c)));
        say(&format!("{}: {}{old}", name(keys, *key), hex(colour)))?;
    }
    if let Some(shown) = now.shown {
        say(if shown {
            "The keyboard shows these colours."
        } else {
            HIDDEN
        })?;
    } else {
        if let Some(level) = now.brightness {
            say(&format!(
                "Brightness: {}%",
                u16::from(level).saturating_mul(100).saturating_add(127) / 255
            ))?;
        }
        say(WOOTING_LIGHTS)?;
        if now.most_brightness.is_some() {
            say("Tachyon mode is on: the brightness goes to 70% at most.")?;
        }
        if !dc_api::input_devices::key_lights_seen(ids) {
            say(KEY_LIGHTS_NOT_SEEN)?;
        }
    }
    for (zone, (look, more)) in (1_u8..).zip(&now.zones.looks) {
        let keys = now
            .zones
            .keys
            .iter()
            .filter(|z| z.1 == zone.saturating_sub(1))
            .count();
        let turns = match more {
            0 => String::new(),
            n => format!(", {n} more in turn with it"),
        };
        say(&format!(
            "Zone {zone}: {} {} speed {}{turns}; {keys} keys",
            word_of(look.effect),
            hex(&look.colour),
            look.speed
        ))?;
    }
    if !now.zones.looks.is_empty() {
        if now.zones.shown {
            say("The keyboard shows the zones.")?;
        } else if ZONES_ARE_CHANGED {
            say(ZONES_HIDDEN)?;
        }
    }
    say(KEY_COLOURS_NOT_TRIED)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_does_not_list_what_is_closed() {
        let all = ColoursCommand::augment_subcommands(clap::Command::new("colours"));
        let listed: Vec<&str> = all
            .get_subcommands()
            .filter(|c| !c.is_hide_set())
            .map(clap::Command::get_name)
            .collect();
        assert!(listed.contains(&"set"), "{listed:?}");
        // Listed exactly when they work, so that one switch says both.
        let zones = listed.iter().filter(|name| name.contains("zone")).count();
        assert_eq!(zones, if ZONES_ARE_CHANGED { 4 } else { 0 }, "{listed:?}");
    }

    #[test]
    fn a_change_that_saves_all_lights_is_warned_of() {
        let set = ColoursCommand::Set { keys: Vec::new() };
        let back = ColoursCommand::Back { keys: Vec::new() };
        let dimmer = ColoursCommand::Brightness { percent: 50 };
        for command in [&set, &back, &dimmer] {
            assert!(
                warning(command, true)
                    .is_some_and(|w| w.contains("all the lights of this profile"))
            );
            assert_eq!(warning(command, false), None);
        }
        assert_eq!(warning(&ColoursCommand::Show, true), None);
    }

    #[test]
    fn every_zone_effect_has_a_word_of_its_own() {
        assert_eq!(EFFECT_WORDS.len(), ZONE_EFFECTS.len());
        for ((number, _), word) in ZONE_EFFECTS.iter().zip(EFFECT_WORDS) {
            assert_eq!(effect_of(word), Ok(*number));
            assert_eq!(word_of(*number), word);
        }
        assert!(effect_of("rainbow").is_err());
    }

    #[test]
    fn a_key_and_its_colour_are_one_word() {
        let red = Colour { r: 255, g: 0, b: 0 };
        assert_eq!(pair("w=ff0000"), Ok(("w".to_owned(), red)));
        // The key that types an equals sign.
        assert_eq!(pair("==ff0000"), Ok(("=".to_owned(), red)));
        for wrong in ["w", "=ff0000", "w=red", "w="] {
            assert!(pair(wrong).is_err(), "{wrong}");
        }
    }
}
