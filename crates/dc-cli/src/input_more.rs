//! `dcx input more`: the knobs, the layout options and the times for tapping and holding of a keyboard.

use std::fmt::Write as _;

use dc_api::WriteOutcome;
use dc_api::input_devices::{
    ExtraTakes, ExtraView, InputDevices, extra_code, extra_name, extra_sub, extra_title,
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
        .find(|v| extra_name(v.which) == name);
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
        WriteOutcome::NotConfirmed => {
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
        say("This device has no knobs, layout options or times that Device Center knows.")?;
    }
    for view in &all {
        say(&line(view))?;
    }
    Ok(0)
}

fn line(view: &ExtraView) -> String {
    let now = view.value.as_ref().map(|v| extra_value(&view.takes, *v));
    let now = now.unwrap_or_else(|_| "not known".to_owned());
    let mut text = format!("{}: {now}", extra_name(view.which));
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
        ExtraTakes::Keys => "what `dcx input key` takes, such as volume-up or f5".to_owned(),
    }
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
        ExtraTakes::Keys => extra_code(key_change(text)?)?,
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
    }
}
