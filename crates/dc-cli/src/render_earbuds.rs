//! What `dcx` prints for the settings of SOUNDPEATS, TRUEFREE and `EarFun` devices.

use dc_api::DeviceSnapshot;
use dc_api::earbuds::{Choice, EarbudsReadings, EarbudsSetting, model_of, settings_not_tried};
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
        model
            .and_then(settings_not_tried)
            .map(|text| ("Changes".to_owned(), text)),
    );
    lines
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
