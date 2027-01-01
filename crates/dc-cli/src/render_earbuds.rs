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

/// What is said of the equalizer that is sent and never read back.
fn curve(own: &OwnCurve) -> String {
    let mut text = format!(
        "{} sliders, {:+} to {:+} dB, sent with `dcx set <device> earbuds equalizer-curve`. The earbuds cannot say how it is set.",
        own.frequencies.len(),
        own.lowest,
        own.highest
    );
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
