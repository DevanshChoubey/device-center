//! What one device does to have again what is kept of it.

use dc_core::DeviceId;

use super::kept::{Before, Edit, Kept, One, Whose};
use super::plan::{Change, Deed, Losses, OWN_LIGHTS, Plan, Shows, away, current, partly_read};
use super::words;
use crate::input_devices::{InputSetting, InputSnapshot, LightEffect, ToldLights};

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

/// What is kept under another port or connection and may be of a device that is here. Nobody can tell that for certain
/// but the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MayBeSame {
    /// The device as it was then.
    pub was: DeviceId,
    /// The one that is here.
    pub is: DeviceId,
    /// What is kept, as a sentence without its full stop.
    pub text: String,
    /// Makes it that of the one that is here. Only when the person says so.
    pub edit: Edit,
}

/// Every such pair among `devices`. A device that is here and on under its own id is never another one.
#[must_use]
pub fn may_be_same(devices: &[InputSnapshot], kept: &Kept) -> Vec<MayBeSame> {
    let on = |d: &&InputSnapshot| away(&d.state).is_none();
    let here: &Vec<DeviceId> = &devices.iter().filter(on).map(|d| d.peripheral.id).collect();
    let of = |device: &InputSnapshot| {
        let settings = device.settings.as_ref();
        let known = settings.is_some_and(|s| kept.knows_profile(s, &Whose::of(device)));
        let pairs = if known {
            kept.same_as(device)
        } else {
            Vec::new()
        };
        let is = device.peripheral.id;
        let pairs = pairs
            .into_iter()
            .filter(move |(was, _)| *was == is || !here.contains(was));
        pairs.map(move |(was, edit)| MayBeSame {
            was,
            is,
            text: words::may_be_same(&what_is_kept(kept, was)),
            edit,
        })
    };
    devices.iter().filter(on).flat_map(of).collect()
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

/// The place of a setting when several go back.
fn order(setting: &InputSetting) -> u8 {
    if let InputSetting::Light(_, light) = setting {
        if light.effect == LightEffect::Off {
            2
        } else {
            0
        }
    } else {
        1
    }
}

/// The same for a keyboard that never says what its lights show: it is told to show its own again.
fn told_back(device: &InputSnapshot, kept: &Kept) -> Plan {
    let whose = Whose::of(device);
    if kept.lights(&whose).is_empty() {
        return Plan::LeftOut(nothing_kept(kept, &whose));
    }
    Plan::Tells(Deed {
        changes: vec![Change {
            sends: OWN_LIGHTS,
            becomes: OWN_LIGHTS,
            before: None,
            saw: None,
        }],
        targets: Vec::new(),
        line: words::OWN.to_owned(),
        shows: Shows::Same,
        no_way_back: None,
        loses: Losses::default(),
    })
}

/// What to say of a device that is not here, when it has its own lights again without being told.
#[must_use]
pub fn own_by_itself(kept: &Kept, id: DeviceId) -> Option<&'static str> {
    kept.only_told(id).then_some(words::OWN_BY_ITSELF)
}

/// What `device` does to have again what is kept of it.
#[must_use]
pub fn plan_back(device: &InputSnapshot, kept: &Kept) -> Plan {
    if let Some(why) = away(&device.state) {
        return Plan::LeftOut(why.to_owned());
    }
    match device.told_lights {
        ToldLights::No => {}
        ToldLights::NotLooked => return Plan::NotRead,
        ToldLights::Cannot(why) => return Plan::LeftOut(words::capitalised(why)),
        ToldLights::Can { .. } => return told_back(device, kept),
    }
    let Some(settings) = &device.settings else {
        return Plan::NotRead;
    };
    let whose = Whose::of(device);
    if !kept.knows_profile(settings, &whose) {
        return Plan::LeftOut(words::NO_PROFILE.to_owned());
    }
    let lights = kept.lights(&whose);
    if lights.is_empty() {
        return Plan::LeftOut(nothing_kept(kept, &whose));
    }
    // Without what it has now nobody can tell whether something else changed it: it slept since it was read, or did not
    // say it.
    let unread = |l: &One| l.field().is_some_and(|f| current(settings, f).is_none());
    if lights.iter().any(unread) {
        return Plan::NotRead;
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
        saw: current(settings, before.field()).cloned(),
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
