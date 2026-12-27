//! `dcx input send` sends settings a mouse cannot report. A receipt only confirms delivery.

use clap::{Args, ValueEnum};
use dc_api::input_devices::{
    Colour, InputDevices, LiveLights, LiveZone, Sending, Unread, has_live_lights, live_lights_line,
    not_tried_to_send, unread_line, unread_offers, unread_title, unread_value,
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
}

impl What {
    fn of(what: Unread) -> Self {
        match what {
            Unread::PollingRate => Self::PollingRate,
            Unread::Dpi => Self::Dpi,
            Unread::SleepAfter => Self::Sleep,
            Unread::DimAfter => Self::Dim,
        }
    }

    fn unread(self) -> Unread {
        match self {
            Self::PollingRate => Unread::PollingRate,
            Self::Dpi => Unread::Dpi,
            Self::Sleep => Unread::SleepAfter,
            Self::Dim => Unread::DimAfter,
        }
    }

    fn word(self) -> String {
        self.to_possible_value()
            .map_or_else(String::new, |v| v.get_name().to_owned())
    }
}

/// A number, or `never`, which is 0.
pub(crate) fn value_of(text: &str) -> Result<u16, String> {
    if text.eq_ignore_ascii_case("never") {
        return Ok(0);
    }
    let number = text.parse().ok().filter(|n| *n != 0);
    number.ok_or_else(|| "give a number, or never".to_owned())
}

#[derive(Debug, Clone, Copy, Args)]
pub(crate) struct Lights {
    /// Temporary RGB for the Aerox 3 Wireless Gen 2. Use six hex digits or `off`.
    /// Use `rainbow` to return all zones to the onboard effect (rainbow by default).
    /// To save a choice on the mouse, click Send in Device Center's Lighting panel.
    #[arg(long, value_name = "RRGGBB|off|rainbow", value_parser = light_of, conflicts_with_all = ["what", "keep"])]
    lights: Option<LiveLights>,
    /// Where to send a colour or `off`. Defaults to all three zones.
    #[arg(long, requires = "lights", value_name = "all|top|middle|bottom", value_parser = zone_of)]
    zone: Option<LiveZone>,
}

impl Lights {
    pub(crate) fn request(self) -> Result<Option<LiveLights>, Failure> {
        let zone = self.zone.unwrap_or(LiveZone::All);
        match self.lights {
            Some(LiveLights::Colour { colour, .. }) => {
                Ok(Some(LiveLights::Colour { zone, colour }))
            }
            Some(LiveLights::Rainbow) if zone != LiveZone::All => Err(Failure::new(
                USAGE,
                "Rainbow needs all three zones. Omit --zone or use --zone all.",
            )),
            None | Some(LiveLights::Rainbow) => Ok(self.lights),
        }
    }
}

fn light_of(text: &str) -> Result<LiveLights, String> {
    let colour = match text {
        "rainbow" => return Ok(LiveLights::Rainbow),
        "off" => Colour { r: 0, g: 0, b: 0 },
        hex => crate::args_input::colour(hex).map_err(|e| format!("{e}, `off` or `rainbow`"))?,
    };
    Ok(LiveLights::Colour {
        zone: LiveZone::All,
        colour,
    })
}

fn zone_of(text: &str) -> Result<LiveZone, String> {
    match text {
        "all" => Ok(LiveZone::All),
        "top" => Ok(LiveZone::Top),
        "middle" => Ok(LiveZone::Middle),
        "bottom" => Ok(LiveZone::Bottom),
        _ => Err("give all, top, middle or bottom".to_owned()),
    }
}

const NEVER_SAYS: &str = "The mouse cannot report these settings. Device Center cannot check the result or put back the previous value.";

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    asked: Option<(What, u16)>,
    keep: bool,
    lights: Option<LiveLights>,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let offers = unread_offers(&device);
    let rgb = has_live_lights(&device);
    if offers.is_empty() && !rgb {
        let text = "Nothing is sent to this device without a check. `dcx input status` shows its settings.";
        return Err(Failure::new(1, text));
    }
    if let Some(lights) = lights {
        if !rgb {
            return Err(Failure::new(USAGE, "This mouse does not offer --lights."));
        }
        let ticket = devices.send_unread(device.peripheral.id, Sending::Lights(lights));
        ticket.wait().map_err(|e| failed(&e))?;
        say(&sent_lights(lights))?;
        return Ok(0);
    }
    let Some((what, value)) = asked else {
        say(NEVER_SAYS)?;
        if rgb {
            say(
                "  --lights 2f6bff or --lights off for all zones. Add --zone top, middle or bottom to change just one.",
            )?;
            say(
                "  --lights rainbow returns all zones to the onboard effect (rainbow by default).",
            )?;
            say(
                "  --lights is temporary and cannot be used with --keep. To save a choice on the mouse, click Send in Device Center's Lighting panel.",
            )?;
        }
        for offer in offers {
            let of = |v: &u16| unread_value(offer.what, *v).to_lowercase();
            let values: Vec<String> = offer.values.iter().map(of).collect();
            let (title, sub) = unread_title(offer.what);
            let name = What::of(offer.what).word();
            say(&format!("{name}: {}\n  {title}. {sub}.", values.join(", ")))?;
        }
        if !offers.is_empty() {
            say(not_tried_to_send(&device))?;
        }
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

fn sent_lights(lights: LiveLights) -> String {
    let line = live_lights_line(lights);
    format!(
        "Sent {line}. The CLI cannot check the live colours. Look at the mouse. To save a choice, click Send in Device Center's Lighting panel."
    )
}

fn sent(what: Unread, value: u16) -> String {
    let line = unread_line(what, value);
    format!("Sent: {line}. The mouse does not say whether it took it.")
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
    use clap::Parser;

    use super::*;
    use crate::args::{Cli, Command};
    use crate::input::InputCommand;

    // provenance: synthetic command lines from docs/command-line.md. The letters are the user's
    // RRGGBB colour, unrelated to any reading from the mouse.
    #[test]
    fn live_lights_default_to_all_zones_and_never_claim_a_reading() {
        let parse = |args: &[&str]| {
            let cli = Cli::try_parse_from([&["dcx", "input", "send", "abcd"][..], args].concat())
                .unwrap();
            let Command::Input {
                command: InputCommand::Send { lights, .. },
            } = cli.command
            else {
                panic!("expected an input send command");
            };
            lights.request()
        };
        let blue = Colour {
            r: 0x2f,
            g: 0x6b,
            b: 0xff,
        };
        assert_eq!(
            parse(&["--lights", "2f6bff"]).unwrap(),
            Some(LiveLights::Colour {
                zone: LiveZone::All,
                colour: blue
            })
        );
        for (name, zone) in [
            ("top", LiveZone::Top),
            ("middle", LiveZone::Middle),
            ("bottom", LiveZone::Bottom),
            ("all", LiveZone::All),
        ] {
            assert_eq!(
                parse(&["--lights", "#2F6BFF", "--zone", name]).unwrap(),
                Some(LiveLights::Colour { zone, colour: blue })
            );
            assert_eq!(
                parse(&["--zone", name, "--lights", "off"]).unwrap(),
                Some(LiveLights::Colour {
                    zone,
                    colour: Colour { r: 0, g: 0, b: 0 }
                })
            );
        }
        assert_eq!(
            parse(&["--lights", "rainbow"]).unwrap(),
            Some(LiveLights::Rainbow)
        );
        assert_eq!(
            parse(&["--lights", "rainbow", "--zone", "top"])
                .unwrap_err()
                .code,
            USAGE
        );
        assert_eq!(parse(&["polling-rate", "500", "--keep"]).unwrap(), None);
        let text = sent_lights(LiveLights::Rainbow);
        assert!(
            text.contains("onboard") && text.contains("rainbow") && text.contains("cannot check"),
            "{text}"
        );
    }

    #[test]
    fn lights_cannot_be_saved_or_mixed_with_another_change() {
        for args in [
            &["--lights", "red"][..],
            &["--lights", "off", "--zone", "wheel"],
            &["--zone", "middle"],
            &["--lights", "off", "--keep"],
            &["dpi", "500", "--lights", "2f6bff"],
        ] {
            let command = [&["dcx", "input", "send", "abcd"][..], args].concat();
            assert!(Cli::try_parse_from(command).is_err(), "{args:?}");
        }
    }

    #[test]
    fn a_value_is_a_number_or_never() {
        assert_eq!(value_of("never"), Ok(0));
        assert_eq!(value_of("500"), Ok(500));
        for text in ["", "0", "-1", "fast", "70000"] {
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
