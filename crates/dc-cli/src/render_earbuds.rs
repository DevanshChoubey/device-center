//! What `dcx` prints for the settings of the devices in `dc_api::earbuds`.

use dc_api::DeviceSnapshot;
use dc_api::earbuds::{
    Choice, EarbudsReadings, EarbudsSetting, OwnCurve, model_of, settings_not_tried,
};
use dc_core::Freshness;

use crate::render::{reading, unrecognised, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(s: &DeviceSnapshot, e: &EarbudsReadings) -> Vec<(String, String)> {
    let model = model_of(s);
    let shown_only = model
        .iter()
        .flat_map(|m| m.offers())
        .filter_map(|o| Some((o.what.label(), o.only_shown?.to_owned())));
    let settings = e.settings.iter().map(|setting| {
        let text = reading(&setting.reading, |w| write_state(w, |c| words(*c)));
        (setting.what.label(), text)
    });
    let mut lines: Vec<(String, String)> = settings.collect();
    let mut said = Vec::new();
    for (label, why) in shown_only {
        // Said once: a model may show all its gestures only, for one reason.
        if !said.contains(&why) {
            lines.push(("Note".to_owned(), format!("{label}: {why}")));
            said.push(why);
        }
    }
    lines.extend(
        e.curve
            .as_ref()
            .map(|own| ("Your own equalizer".to_owned(), curve(own))),
    );
    lines.extend(
        model
            .and_then(settings_not_tried)
            .map(|text| ("Changes".to_owned(), text)),
    );
    lines
}

/// A gain in tenths of a dB, as `equalizer-curve` takes it.
fn gain(tenths: i8) -> String {
    let sign = if tenths < 0 { "-" } else { "" };
    let size = tenths.unsigned_abs();
    match size % 10 {
        0 => format!("{sign}{}", size / 10),
        part => format!("{sign}{}.{part}", size / 10),
    }
}

/// What is said of the equalizer of the person's own.
fn curve(own: &OwnCurve) -> String {
    let decibels = |tenths: i8| i32::from(tenths) / 10;
    let range = format!(
        "{:+} to {:+} dB, set with `dcx set <device> earbuds equalizer-curve`",
        decibels(own.lowest),
        decibels(own.highest)
    );
    let mut text = match &own.reading {
        Some(said) => {
            let value = reading(said, |w| write_state(w, |c| words(*c)));
            let hz: Vec<String> = own
                .frequencies
                .iter()
                .map(|f| (f / 10).to_string())
                .collect();
            format!("{value}. Bands at {} Hz, {range}.", hz.join(", "))
        }
        None => format!(
            "{} sliders, {range}. The earbuds cannot say how it is set.",
            own.frequencies.len()
        ),
    };
    let shown = own.reading.as_ref().and_then(|said| said.value());
    let differs = |old| shown.is_some_and(|w| *w.shown() != Choice::Curve(old));
    if let Some(old) = own.before.filter(|old| differs(*old)) {
        let gains: Vec<String> = old.steps().iter().map(|g| gain(*g)).collect();
        text = format!(
            "{text} Before the first change: put it back with `dcx set <device> earbuds equalizer-curve {}`.",
            gains.join(",")
        );
    }
    if let Some(sent) = own.sent {
        let sent = Choice::Curve(sent.curve).label();
        text = format!("{text} Sent on this link: {sent}; not confirmed.");
    }
    if own.untried {
        text.push_str(" As far as we know, nobody has tried this on this model yet.");
    }
    text
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    e: &EarbudsReadings,
    setting: EarbudsSetting,
) -> Result<(String, Freshness), String> {
    let reading = e
        .get(setting.what)
        .ok_or_else(|| "this model does not have the setting".to_owned())?;
    crate::confirmed(reading, |c| words(*c))
}

fn words(choice: Choice) -> String {
    if let Choice::Unknown(raw) = choice {
        unrecognised(raw)
    } else {
        choice.label()
    }
}

#[cfg(test)]
mod gain_tests {
    use super::gain;

    // As `equalizer-curve` reads them back: tenths where there are any, and the sign of a gain under 1 dB.
    #[test]
    fn a_gain_is_written_as_the_command_takes_it() {
        let words: Vec<String> = [29, 30, 0, -5, -35].into_iter().map(gain).collect();
        assert_eq!(words, ["2.9", "3", "0", "-0.5", "-3.5"]);
    }
}
