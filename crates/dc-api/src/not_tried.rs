//! The sentence about changes that two separate sources describe and that nobody was seen to make on this model of earbuds or
//! headphones, the same in the app and in `dcx`. Mice, keyboards and USB headsets have theirs beside their own settings, with
//! the same words.

use dc_core::DeviceClass;
use dc_protocol::bose::{guard as bose, models::BOSE_MODELS};
use dc_protocol::{edifier, galaxy, nothing, sony};

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;

/// The settings that can be changed on the model of `s` and that no real one was seen to take, from the protocol's own lists.
/// Empty for a model with none, and for one no list knows.
fn settings(s: &DeviceSnapshot) -> Vec<String> {
    let mut all: Vec<_> = of_the_model(s).iter().map(|n| (*n).to_owned()).collect();
    all.extend(crate::sony::listed_not_tried(s));
    // Edifier's taps and holds rest on its app alone; no real one was seen to take a change.
    let edifier_touch = s.edifier.as_ref().is_some_and(|e| !e.touch.is_empty());
    if edifier_touch || crate::touch::touch_not_tried(s) {
        all.push("touch controls".to_owned());
    }
    // The same for the power-off timers of Edifier and of the CMF Headphone Pro.
    let nothing_timer = s
        .nothing
        .as_ref()
        .is_some_and(|n| n.power_off.value().is_some());
    let edifier_timer = s
        .edifier
        .as_ref()
        .is_some_and(|e| !e.power_off_choices.is_empty());
    if nothing_timer || edifier_timer {
        all.push("power-off timer".to_owned());
    }
    if s.galaxy.is_some() {
        let model = galaxy::models::GALAXY_MODELS
            .iter()
            .find(|m| Some(m.name) == s.model);
        let more = model.map_or_else(Vec::new, |m| galaxy::messages::more_not_tried(m.id));
        all.extend(more.into_iter().map(ToOwned::to_owned));
    }
    all.extend(bose_not_tried(s).map(ToOwned::to_owned));
    all.extend(crate::bose_own::not_tried(s));
    all
}

/// Only what the device said it has: a setting without a value cannot be changed.
fn bose_not_tried(s: &DeviceSnapshot) -> impl Iterator<Item = &'static str> {
    let model = BOSE_MODELS.iter().find(|m| Some(m.name) == s.model);
    let named = model.map_or_else(Vec::new, |m| bose::not_tried(m.id));
    named.into_iter().filter(|name| {
        s.bose.as_ref().is_some_and(|b| match *name {
            "equalizer" => b.eq.value().is_some(),
            "sidetone" => b.sidetone.value().is_some(),
            "auto pause" => b.auto_pause.value().is_some(),
            "auto answer" => b.auto_answer.value().is_some(),
            "auto transparency" => b.auto_transparency.value().is_some(),
            "voice prompts" => b.voice_prompts.value().is_some(),
            _ => false,
        })
    })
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
    if s.pixel.is_some() {
        let pixel = dc_protocol::pixel::models::PIXEL_MODELS
            .iter()
            .find(|m| Some(m.name) == s.model);
        return pixel.map_or(&[], |m| m.not_tried());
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

    // `galaxy::messages::BASES`: what only an app was read for. The gestures were changed on a real Buds3 Pro.
    #[test]
    fn the_settings_of_the_newer_galaxy_models_are_named_too() {
        let model = galaxy::models::GALAXY_MODELS
            .iter()
            .find(|m| m.name == "Galaxy Buds3 Pro")
            .unwrap();
        let mut s = of(model.name, DeviceClass::Earbuds);
        let unread = dc_core::ReadError::NotReadYet;
        crate::galaxy_snapshot::galaxy_unreadable(&mut s, model, &unread);
        let named = settings(&s);
        for name in ["siren detection", "own equalizer curve"] {
            assert!(named.iter().any(|n| n == name), "{named:?}");
        }
        assert!(!named.iter().any(|n| n == "touch gestures"), "{named:?}");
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
                    "noise control" => GalaxyFeature::NoiseControl,
                    "noise cancelling level" => GalaxyFeature::AncLevel,
                    "ambient level" => GalaxyFeature::AmbientLevel,
                    "stereo balance" => GalaxyFeature::StereoBalance,
                    "sidetone" => GalaxyFeature::Sidetone,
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
