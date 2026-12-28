//! `dcx input send`: a mouse that never says how it is set. What was sent is never called what the mouse has.

use clap::ValueEnum;
use dc_api::input_devices::{
    InputDevices, Sending, Unread, not_tried_to_send, unread_line, unread_offers, unread_title,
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
    /// How deep all magnetic keys must go, in millimetres: 1.8.
    Depth,
    /// Rapid trigger for all magnetic keys: on or off.
    RapidTrigger,
}

impl What {
    fn of(what: Unread) -> Self {
        match what {
            Unread::PollingRate => Self::PollingRate,
            Unread::Dpi => Self::Dpi,
            Unread::SleepAfter => Self::Sleep,
            Unread::DimAfter => Self::Dim,
            Unread::PressDepth => Self::Depth,
            Unread::RapidTrigger => Self::RapidTrigger,
        }
    }

    fn unread(self) -> Unread {
        match self {
            Self::PollingRate => Unread::PollingRate,
            Self::Dpi => Unread::Dpi,
            Self::Sleep => Unread::SleepAfter,
            Self::Dim => Unread::DimAfter,
            Self::Depth => Unread::PressDepth,
            Self::RapidTrigger => Unread::RapidTrigger,
        }
    }

    fn word(self) -> String {
        self.to_possible_value()
            .map_or_else(String::new, |v| v.get_name().to_owned())
    }
}

/// A number, `never` or `off`, which are 0, or `on`, which is 1. One with a decimal place is in millimetres: hundredths of one.
pub(crate) fn value_of(text: &str) -> Result<u16, String> {
    if ["never", "off"]
        .iter()
        .any(|w| text.eq_ignore_ascii_case(w))
    {
        return Ok(0);
    }
    if text.eq_ignore_ascii_case("on") {
        return Ok(1);
    }
    let number = match text.split_once('.') {
        Some((whole, tenths)) if tenths.len() == 1 => format!("{whole}{tenths}0").parse().ok(),
        Some(_) => None,
        None => text.parse().ok(),
    };
    let number = number.filter(|n| *n != 0);
    number.ok_or_else(|| "give a number, never, on or off".to_owned())
}

const NEVER_SAYS: &str = "This device never says how these are set, so nobody can check what is sent, and there is no old value to put back.";

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    asked: Option<(What, u16)>,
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
    let what = what.unread();
    if !offers
        .iter()
        .any(|o| o.what == what && o.values.contains(&value))
    {
        let text =
            format!("This value is not offered. `dcx input send \"{query}\"` lists what is.");
        return Err(Failure::new(USAGE, text));
    }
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
    format!("Sent: {line}. The device does not say whether it took it.")
}

/// After a change: the mouse keeps everything it has now.
pub(crate) fn keep(devices: &InputDevices, query: &str) -> Result<(), Failure> {
    let id = find(devices, query)?.peripheral.id;
    if !devices.can_keep(id) {
        let text = "Nothing was sent to keep it: Device Center knows no way for this device, or it keeps its changes by itself.";
        return Err(Failure::new(1, text));
    }
    let ticket = devices.send_unread(id, Sending::Keep);
    ticket.wait().map_err(|e| failed(&e))?;
    say(
        "Sent: keep everything it has now, also what another program set. The mouse does not say whether it did: unplug it once and look.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_a_number_or_never() {
        assert_eq!(value_of("never"), Ok(0));
        assert_eq!(value_of("500"), Ok(500));
        assert_eq!((value_of("on"), value_of("Off")), (Ok(1), Ok(0)));
        assert_eq!((value_of("1.8"), value_of("0.2")), (Ok(180), Ok(20)));
        for text in ["", "0", "-1", "fast", "70000", "1.85", "1.", "0.0"] {
            assert!(value_of(text).is_err(), "{text}");
        }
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
