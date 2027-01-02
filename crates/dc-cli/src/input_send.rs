//! `dcx input send`: a mouse that never says how it is set. What was sent is never called what the mouse has.

use clap::ValueEnum;
use dc_api::input_devices::{
    InputDevices, KEEP_PROFILE_WARNING, LIGHT_COLOURS, Sending, Unread,
    keeps_by_switching_profiles, not_tried_to_send, unread_line, unread_offers, unread_title,
    unread_value,
};

use crate::input::{failed, find};
use crate::{Failure, USAGE, say};

/// What can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum What {
    /// How often it reports to the computer, in times a second.
    PollingRate,
    /// Its resolution. Takes the place of all DPI steps stored in it.
    Dpi,
    /// Minutes until it sleeps, or `never`.
    Sleep,
    /// Seconds until its lights get dark, or `never`. Also sets full brightness and turns their smart mode off.
    Dim,
    /// The upper light of an Aerox 3 Wireless: off, red, orange, yellow, green, cyan, blue, purple, pink or white.
    TopLight,
    /// The middle one, with the same colours.
    MiddleLight,
    /// The lower one, with the same colours.
    BottomLight,
}

impl What {
    fn of(what: Unread) -> Self {
        match what {
            Unread::PollingRate => Self::PollingRate,
            Unread::Dpi => Self::Dpi,
            Unread::SleepAfter => Self::Sleep,
            Unread::DimAfter => Self::Dim,
            Unread::TopLight => Self::TopLight,
            Unread::MiddleLight => Self::MiddleLight,
            Unread::BottomLight => Self::BottomLight,
        }
    }

    fn unread(self) -> Unread {
        match self {
            Self::PollingRate => Unread::PollingRate,
            Self::Dpi => Unread::Dpi,
            Self::Sleep => Unread::SleepAfter,
            Self::Dim => Unread::DimAfter,
            Self::TopLight => Unread::TopLight,
            Self::MiddleLight => Unread::MiddleLight,
            Self::BottomLight => Unread::BottomLight,
        }
    }

    fn word(self) -> String {
        self.to_possible_value()
            .map_or_else(String::new, |v| v.get_name().to_owned())
    }
}

/// A value as it is typed: which of the two it is says for what it can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Given {
    /// A number, or `never` which is 0.
    Number(u16),
    /// The name of a colour of a light, by its place in the list.
    Colour(u16),
}

impl Given {
    /// The value for `what`: a colour only for a light, and a light only by the name of a colour.
    fn for_setting(self, what: What) -> Option<u16> {
        let light = matches!(what, What::TopLight | What::MiddleLight | What::BottomLight);
        match self {
            Self::Number(value) => (!light).then_some(value),
            Self::Colour(value) => light.then_some(value),
        }
    }
}

/// A number, `never`, or the name of a colour of a light.
pub(crate) fn value_of(text: &str) -> Result<Given, String> {
    if text.eq_ignore_ascii_case("never") {
        return Ok(Given::Number(0));
    }
    let colour = LIGHT_COLOURS
        .iter()
        .position(|(name, _)| text.eq_ignore_ascii_case(name));
    if let Some(at) = colour.and_then(|at| u16::try_from(at).ok()) {
        return Ok(Given::Colour(at));
    }
    let number = text.parse().ok().filter(|n| *n != 0);
    number
        .map(Given::Number)
        .ok_or_else(|| "give a number, never, or the colour of a light".to_owned())
}

const NEVER_SAYS: &str = "This mouse never says how it is set, so nobody can check what is sent, and there is no old value to put back.";

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    asked: Option<(What, Given)>,
    keep: bool,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let offers = unread_offers(&device);
    if offers.is_empty() {
        let text = "Nothing is sent to this device without a check. `dcx input status` shows its settings.";
        return Err(Failure::new(1, text));
    }
    let Some((what, value)) = asked else {
        say(NEVER_SAYS)?;
        for offer in offers {
            let of = |v: &u16| unread_value(offer.what, *v).to_lowercase();
            let values: Vec<String> = offer.values.iter().map(of).collect();
            let (title, sub) = unread_title(offer.what);
            let name = What::of(offer.what).word();
            say(&format!("{name}: {}\n  {title}. {sub}.", values.join(", ")))?;
        }
        say(not_tried_to_send(&device))?;
        return Ok(0);
    };
    let fits = value.for_setting(what);
    let what = what.unread();
    let offered = fits.filter(|value| {
        offers
            .iter()
            .any(|o| o.what == what && o.values.contains(value))
    });
    let Some(value) = offered else {
        let text =
            format!("This value is not offered. `dcx input send \"{query}\"` lists what is.");
        return Err(Failure::new(USAGE, text));
    };
    let ticket = devices.send_unread(device.peripheral.id, Sending::Value(what, value));
    ticket.wait().map_err(|e| failed(&e))?;
    say(&sent(what, value))?;
    if keep {
        self::keep(devices, query)?;
    }
    Ok(0)
}

fn sent(what: Unread, value: u16) -> String {
    let line = unread_line(what, value);
    format!("Sent: {line}. The mouse does not say whether it took it.")
}

/// After a change: the mouse keeps everything it has now.
pub(crate) fn keep(devices: &InputDevices, query: &str) -> Result<(), Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    if !devices.can_keep(id) {
        let text = "Nothing was sent to keep it: Device Center knows no way for this device, or it keeps its changes by itself.";
        return Err(Failure::new(1, text));
    }
    let switches = keeps_by_switching_profiles(&device);
    if switches {
        say(KEEP_PROFILE_WARNING)?;
    }
    let ticket = devices.send_unread(id, Sending::Keep);
    ticket.wait().map_err(|e| failed(&e))?;
    if switches {
        return say(
            "The mouse returned to its original profile. Switch it off and on to check that the settings stayed.",
        );
    }
    say(
        "Sent: keep everything it has now, also what another program set. The mouse does not say whether it did: unplug it once and look.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_a_number_or_never() {
        assert_eq!(value_of("never"), Ok(Given::Number(0)));
        assert_eq!(value_of("500"), Ok(Given::Number(500)));
        for text in ["", "0", "-1", "fast", "70000"] {
            assert!(value_of(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_colour_is_a_value_of_a_light_only() {
        let red = value_of("red").unwrap();
        assert_eq!(red.for_setting(What::Sleep), None, "red is not one minute");
        assert!(red.for_setting(What::TopLight).is_some());
        assert_eq!(value_of("1").unwrap().for_setting(What::TopLight), None);
    }

    #[test]
    fn what_was_sent_is_never_called_confirmed() {
        for what in What::value_variants() {
            assert_eq!(What::of(what.unread()), *what);
            let text = sent(what.unread(), 5);
            assert!(text.contains("does not say whether it took it"), "{text}");
            assert!(!text.to_lowercase().contains("confirmed"));
        }
    }
}
