//! `dcx input more`: the knobs, the layout options and the times for tapping and holding of a keyboard.

use std::fmt::Write as _;

use dc_api::WriteOutcome;
use dc_api::input_devices::{
    Extra, ExtraTakes, ExtraView, InputDevices, extra_code, extra_name, extra_sub, extra_title,
    extra_value, key_change,
};
use dc_core::DeviceId;

use crate::input::{failed, find};
use crate::{Failure, NOT_CONFIRMED, USAGE, say};

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    name: Option<&str>,
    value: Option<&str>,
) -> Result<u8, Failure> {
    let id = find(devices, query)?.peripheral.id;
    let read = devices.read_extras(id);
    read.wait().map_err(|e| failed(&e))?;
    let Some(name) = name else {
        return list(devices, id);
    };
    let view = all_of(devices, id)
        .into_iter()
        .find(|v| extra_name(v.which, &v.label) == name);
    let view = view.ok_or_else(|| {
        let text =
            format!("This device has no {name}. `dcx input more \"{query}\"` lists what it has.");
        Failure::new(USAGE, text)
    })?;
    let Some(value) = value else {
        say(&line(&view))?;
        return Ok(0);
    };
    let ticket = if value.eq_ignore_ascii_case("original") {
        devices.put_extra_back(id, view.which)
    } else {
        let number = number(&view.takes, value);
        let number = number.ok_or_else(|| {
            let text = format!(
                "It does not take \"{value}\". It takes {}.",
                takes(&view.takes)
            );
            Failure::new(USAGE, text)
        })?;
        devices.set_extra(id, view.which, number)
    };
    match ticket.wait().map_err(|e| failed(&e))? {
        WriteOutcome::Confirmed => {
            say("Confirmed")?;
            Ok(0)
        }
        WriteOutcome::NotStored | WriteOutcome::NotConfirmed => {
            say("The keyboard did not confirm it. Read it again to see what it has now.")?;
            Ok(NOT_CONFIRMED)
        }
    }
}

fn all_of(devices: &InputDevices, id: DeviceId) -> Vec<ExtraView> {
    devices.extras(id).map_or_else(Vec::new, |e| e.all)
}

fn list(devices: &InputDevices, id: DeviceId) -> Result<u8, Failure> {
    let all = all_of(devices, id);
    if all.is_empty() {
        say("This device has nothing more that Device Center knows.")?;
    }
    for view in &all {
        say(&line(view))?;
    }
    Ok(0)
}

fn line(view: &ExtraView) -> String {
    let now = view.value.as_ref().map(|v| extra_value(&view.takes, *v));
    let now = now.unwrap_or_else(|_| "not known".to_owned());
    let mut text = format!("{}: {now}", extra_name(view.which, &view.label));
    if let Some(original) = view.original.filter(|_| view.is_changed()) {
        // Writing to a `String` cannot fail.
        let _ = write!(text, " (original: {})", extra_value(&view.takes, original));
    }
    let _ = write!(
        text,
        "\n  {}. {}.",
        extra_title(view),
        extra_sub(view.which)
    );
    let _ = match view.read_only {
        Some(why) => write!(text, " It cannot be changed: {why}."),
        None => write!(text, " Takes {}.", takes(&view.takes)),
    };
    text
}

fn takes(takes: &ExtraTakes) -> String {
    match takes {
        ExtraTakes::Switch => "on or off".to_owned(),
        ExtraTakes::Range { min, max, step, .. } => format!("{min} to {max} in steps of {step}"),
        ExtraTakes::Choices(all) => {
            let names: Vec<&str> = all.iter().map(|(_, name)| name.as_str()).collect();
            names.join(", ")
        }
        ExtraTakes::Stored { .. } => {
            "own, for its own function, or what `dcx input key` takes, such as esc or f13"
                .to_owned()
        }
        ExtraTakes::Place => {
            "nothing here: `dcx input leave` sends the device to another computer".to_owned()
        }
        ExtraTakes::Keys => "what `dcx input key` takes, such as volume-up or f5".to_owned(),
    }
}

/// `dcx input leave`: without `yes`, only what would happen.
pub(crate) fn leave(
    devices: &InputDevices,
    query: &str,
    computer: u8,
    yes: bool,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    devices.read_extras(id).wait().map_err(|e| failed(&e))?;
    let place = computer.saturating_sub(1);
    let all = all_of(devices, id);
    let view = all.iter().find(|v| v.which == Extra::Place(place));
    let Some(view) = view else {
        let text = "This device does not say that it can be with other computers.";
        return Err(Failure::new(1, text));
    };
    if view.value != Ok(1) {
        let now = view.value.as_ref().map(|v| extra_value(&view.takes, *v));
        let now = now.unwrap_or_else(|_| "the device does not say what is there".to_owned());
        return Err(Failure::new(
            1,
            format!("Computer {computer}: {now}. Nothing was sent."),
        ));
    }
    if !yes {
        let name = device.peripheral.name.as_deref().unwrap_or("this device");
        say(&format!(
            "Device: {name}\nPart: the whole device\nEffect: it leaves this computer at once and connects to computer {computer}\nWay back: \
             the key or button for this computer on the device\nNothing was sent. Add --yes to switch."
        ))?;
        return Ok(0);
    }
    devices
        .send_to_computer(id, place)
        .wait()
        .map_err(|e| failed(&e))?;
    say("Sent. The device does not say whether it arrived there.")?;
    Ok(0)
}

/// What a person typed, as a value.
fn number(takes: &ExtraTakes, text: &str) -> Option<u32> {
    let number = match takes {
        ExtraTakes::Switch => match text.to_lowercase().as_str() {
            "on" => 1,
            "off" => 0,
            _ => return None,
        },
        ExtraTakes::Range { .. } => text.parse().ok()?,
        ExtraTakes::Choices(all) => {
            let named = |(_, name): &&(u32, String)| name.eq_ignore_ascii_case(text);
            all.iter().find(named)?.0
        }
        ExtraTakes::Stored { .. } if text.eq_ignore_ascii_case("own") => 0,
        ExtraTakes::Keys | ExtraTakes::Stored { .. } => extra_code(takes, key_change(text)?)?,
        ExtraTakes::Place => return None,
    };
    takes.takes(number).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_typed_as_they_are_listed() {
        assert_eq!(number(&ExtraTakes::Switch, "On"), Some(1));
        let range = ExtraTakes::Range {
            min: 100,
            max: 500,
            step: 5,
            unit: "ms",
        };
        assert_eq!(number(&range, "200"), Some(200));
        for wrong in ["201", "99", "fast", ""] {
            assert_eq!(number(&range, wrong), None);
        }
        let names = ExtraTakes::Choices(vec![(0, "6U".to_owned()), (1, "7U".to_owned())]);
        assert_eq!(number(&names, "7u"), Some(1));
        assert_eq!(number(&names, "8u"), None);
        assert!(number(&ExtraTakes::Keys, "volume-up").is_some());
        assert_eq!(number(&ExtraTakes::Keys, "original"), None);
        let own = ExtraTakes::Stored {
            keys: true,
            media: false,
        };
        assert_eq!(number(&own, "Own"), Some(0));
        assert!(number(&own, "f13").is_some());
        assert_eq!(number(&own, "mute"), None);
        assert_eq!(number(&ExtraTakes::Place, "1"), None);
    }
}
