//! What one device does to have again what is kept of it.

use dc_core::DeviceId;

use super::kept::{Before, Kept, Whose};
use super::plan::{Change, Deed, Losses, Plan, Shows, away, current, partly_read};
use super::words;
use crate::input_devices::{InputSetting, InputSnapshot, LightEffect};

/// What something else set on `device` since its lights were kept: values that a put back would undo. The person is to
/// see them first; [`Run::back`](super::Run::back) takes what they saw.
#[must_use]
pub fn changes_elsewhere(device: &InputSnapshot, kept: &Kept) -> Vec<InputSetting> {
    kept.elsewhere(device)
}

/// The same as a sentence without its full stop; `None` when nothing did, or it cannot be told.
#[must_use]
pub fn changed_elsewhere(device: &InputSnapshot, kept: &Kept) -> Option<String> {
    let found = kept.elsewhere(device);
    (!found.is_empty()).then(|| words::elsewhere(&found))
}

/// What is kept of a device, in all its profiles: "Breathing, #FF3B30". To be said before it is given up.
#[must_use]
pub fn what_is_kept(kept: &Kept, id: DeviceId) -> String {
    words::kept(&kept.all_before(id))
}

/// Why nothing of `device` can be put back now.
fn nothing_kept(kept: &Kept, whose: &Whose) -> String {
    if kept.has(whose) {
        return words::OTHER_PROFILE.to_owned();
    }
    let other = kept.other_model(whose);
    other.map_or_else(|| words::NOTHING_KEPT.to_owned(), words::other_model)
}

/// What `device` does to have again what is kept of it.
#[must_use]
pub fn plan_back(device: &InputSnapshot, kept: &Kept) -> Plan {
    if let Some(why) = away(&device.state) {
        return Plan::LeftOut(why.to_owned());
    }
    let Some(settings) = &device.settings else {
        return Plan::NotRead;
    };
    let whose = Whose::of(device);
    let lights = kept.lights(&whose);
    if lights.is_empty() {
        return Plan::LeftOut(nothing_kept(kept, &whose));
    }
    // What it has again, or never lost; what is sent; and what was not kept.
    let (mut has, mut sends, mut lost) = (Vec::new(), Vec::new(), Vec::new());
    for light in lights {
        let now = light.field().and_then(|f| current(settings, f));
        match (now, &light.before) {
            (Some(now), before) if before.is(now) => has.push((now, before)),
            (_, Before::Kept { sets, .. }) => sends.push((sets, &light.before)),
            (_, before @ (Before::Lost(_) | Before::Moved(_))) => lost.push(before),
        }
    }
    if has.is_empty() && sends.is_empty() {
        return Plan::LeftOut(words::lost(&lost));
    }
    // A light that is off may take nothing else, so it goes off last; one that is on comes on first.
    let order = |s: &InputSetting| {
        if let InputSetting::Light(_, light) = s {
            if light.effect == LightEffect::Off {
                2
            } else {
                0
            }
        } else {
            1
        }
    };
    let mut all: Vec<_> = has.iter().chain(&sends).copied().collect();
    all.sort_by_key(|(s, _)| order(s));
    sends.sort_by_key(|(s, _)| order(s));
    let mut line = words::as_before(&all);
    if sends.iter().any(|(s, _)| partly_read(settings, s)) {
        line.push_str(words::PARTLY);
    }
    if !lost.is_empty() {
        line = format!("{line}. {}", words::lost(&lost));
    }
    for (before, _) in &sends {
        let offer = settings.offers.iter().find(|o| o.field == before.field());
        if !offer.is_some_and(|o| o.takes(before)) {
            let why = offer.and_then(|o| o.read_only.as_deref());
            let why = why.unwrap_or(words::NOT_TAKEN);
            return Plan::LeftOut(why.trim_end_matches('.').to_owned());
        }
    }
    let targets = all.iter().map(|(s, _)| (*s).clone()).collect();
    let shows = Shows::Same;
    if sends.is_empty() {
        return Plan::Nothing {
            line,
            shows,
            targets,
        };
    }
    let change = |(before, _): &(&InputSetting, &Before)| Change {
        sends: (*before).clone(),
        becomes: (*before).clone(),
        before: None,
    };
    Plan::Does(Deed {
        changes: sends.iter().map(change).collect(),
        targets,
        line,
        shows,
        no_way_back: None,
        loses: Losses::default(),
    })
}
