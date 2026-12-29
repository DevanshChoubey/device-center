//! `dcx input colours`: the colour of each key, on keyboards that keep one for every light.

use clap::Subcommand;
use dc_api::input_devices::{
    Colour, InputDevices, InputKeys, KEY_COLOURS_NOT_TRIED, KeyColours, KeyPosition, Painted,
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
    let ticket = match command {
        None => return list(keys, &now),
        Some(ColoursCommand::Set { keys: wanted }) => {
            devices.paint_keys(id, wanted_of(keys, &now, wanted)?)
        }
        Some(ColoursCommand::Back { keys: named }) => {
            let all: Result<Vec<_>, _> = named.iter().map(|key| key_of(keys, key)).collect();
            let all = if named.is_empty() {
                now.changed()
            } else {
                all?
            };
            if all.is_empty() {
                say("No key has another colour than before the first change here.")?;
                return Ok(0);
            }
            devices.put_key_colours_back(id, all)
        }
        Some(ColoursCommand::Show) => devices.show_key_colours(id),
        Some(ColoursCommand::OldEffect) => devices.put_effect_back(id),
    };
    match ticket.wait().map_err(|e| failed(&e))? {
        Painted::Confirmed => {
            say("Confirmed by the keyboard.")?;
            if !said(devices, id)?.shown {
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
            say(&format!(
                "The keyboard did not take the colour of: {names}. It was not told to store any of them."
            ))?;
            Ok(NOT_CONFIRMED)
        }
    }
}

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

fn list(keys: &InputKeys, now: &KeyColours) -> Result<u8, Failure> {
    let hex = |c: &Colour| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    for (key, colour) in &now.keys {
        let old = now.originals.iter().find(|(k, c)| k == key && c != colour);
        let old = old.map_or_else(String::new, |(_, c)| format!(" (was {})", hex(c)));
        say(&format!("{}: {}{old}", name(keys, *key), hex(colour)))?;
    }
    say(if now.shown {
        "The keyboard shows these colours."
    } else {
        HIDDEN
    })?;
    say(KEY_COLOURS_NOT_TRIED)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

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
