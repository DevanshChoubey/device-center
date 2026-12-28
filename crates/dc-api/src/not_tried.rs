//! The sentence about changes that two separate sources describe and that nobody was seen to make on this model of earbuds or
//! headphones, the same in the app and in `dcx`. Mice, keyboards and USB headsets have theirs beside their own settings, with
//! the same words.

use dc_core::DeviceClass;
use dc_protocol::{edifier, galaxy, nothing, sony};

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;

/// The settings that can be changed on the model of `s` and that no real one was seen to take, from the protocol's own lists.
/// Empty for a model with none, and for one no list knows.
fn settings(s: &DeviceSnapshot) -> Vec<String> {
    let mut all: Vec<_> = of_the_model(s).iter().map(|n| (*n).to_owned()).collect();
    all.extend(crate::sony::listed_not_tried(s));
    all
}

fn of_the_model(s: &DeviceSnapshot) -> &'static [&'static str] {
    // A Nothing or CMF name can stand for two product ids, so the id the device reported decides.
    let id = s.nothing.as_ref().and_then(|n| n.model_id.value());
    if let Some(id) = id.and_then(|text| u16::from_str_radix(text, 16).ok()) {
        return nothing::guard::not_tried(id);
    }
    if let Some(model) = crate::sennheiser::model_of(s) {
        return model.not_tried();
    }
    if s.edifier.is_some() {
        return s.model.map_or(&[][..], edifier::catalog::not_tried);
    }
    let sony = s.model.map_or(&[][..], sony::rests_on::not_tried);
    if !sony.is_empty() {
        return sony;
    }
    galaxy::models::GALAXY_MODELS
        .iter()
        .find(|m| Some(m.name) == s.model)
        .map_or(&[], |m| galaxy::messages::not_tried(m.id))
}

impl DeviceSnapshot {
    /// That nobody has tried some changes of the settings on this model; `None` when each that can be made was seen.
    #[must_use]
    pub fn settings_not_tried(&self) -> Option<String> {
        let new = settings(self);
        let it = match self.class {
            Some(DeviceClass::Headphones) => "headphones confirm",
            Some(DeviceClass::Earbuds) => "earbuds confirm",
            Some(
                DeviceClass::Watch
                | DeviceClass::Band
                | DeviceClass::Ring
                | DeviceClass::Mic
                | DeviceClass::Other,
            )
            | None => "device confirms",
        };
        (!new.is_empty()).then(|| {
            format!(
                "{NOT_TRIED_START} these changes on this model yet: {}. A change counts only when the {it} it.",
                new.join(", ")
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use dc_core::DeviceId;

    use super::*;
    use crate::galaxy_gate::{GalaxyFeature, galaxy_can_set_feature};

    fn of(model: &'static str, class: DeviceClass) -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            None,
            Some(model),
            Some(class),
        )
    }

    #[test]
    fn the_sentence_names_what_nobody_was_seen_to_change_on_the_model() {
        assert_eq!(
            of("Galaxy Buds Pro", DeviceClass::Earbuds)
                .settings_not_tried()
                .unwrap(),
            "As far as we know, nobody has tried these changes on this model yet: equalizer, low latency, noise control \
             cycle. A change counts only when the earbuds confirm it."
        );
        // A real one took each of its changes.
        assert_eq!(
            of("Galaxy Buds2", DeviceClass::Earbuds).settings_not_tried(),
            None
        );
        let unknown =
            DeviceSnapshot::not_connected(DeviceId::from_bytes([1; 16]), None, None, None);
        assert_eq!(unknown.settings_not_tried(), None, "no model");
    }

    #[test]
    fn a_galaxy_setting_named_there_can_be_changed() {
        for model in &galaxy::models::GALAXY_MODELS {
            let s = of(model.name, DeviceClass::Earbuds);
            for name in settings(&s) {
                let feature = match name.as_str() {
                    "equalizer" => GalaxyFeature::Eq,
                    "low latency" => GalaxyFeature::LowLatency,
                    "noise control cycle" => GalaxyFeature::NoiseCycle,
                    other => panic!("no feature for {other}"),
                };
                assert_eq!(
                    galaxy_can_set_feature(&s, feature),
                    Ok(()),
                    "{} {name}",
                    model.name
                );
            }
        }
    }
}
