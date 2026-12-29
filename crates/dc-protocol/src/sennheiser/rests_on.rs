// Facts (which model has which setting) from the maker's own app: Sennheiser Smart Control 4.9.4 keeps one product file for each
// model, `assets/app/<model>.json`, whose `properties` are what the app reads and writes on it. Omega-Destroyer/PairFree
// (GPL-3.0) publishes them as data, `data/sennheiser/devices.json`, with the commands and values of each property in
// `commands.json`, commit 629c1344, read 2026-12-26. No code taken.

//! What the settings opened on the maker's word rest on: one row for each model and setting.
//!
//! One official source is enough (`docs/engineering-rules.md`, H2). A setting that a real device of the model was seen to take has
//! its sources at its list in [`super::models`] instead. Not here, although the files have them: the transparency switch of
//! the Accentum Plus (its dial does the same), the touch lock of the Momentum Sport, which a real one
//! does otherwise, aptX Lossless, the compatibility and the eco mode, which change the link itself.

use super::messages::{Dial, Switch};
use super::models::Feature;
use super::picks::Pick;
use crate::wire::{Basis, Source};

/// A setting a model takes, and what that rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rests {
    /// The model id.
    pub model: &'static str,
    /// The setting.
    pub feature: Feature,
    /// The command that changes it.
    pub command: u16,
    /// The source.
    pub on: Basis,
}

/// A property of a model's product file. `$line` is where PairFree's copy has it.
macro_rules! official {
    ($model:literal, $file:literal, $feature:expr, $command:literal, $property:literal, $line:literal) => {
        Rests {
            model: $model,
            feature: $feature,
            command: $command,
            on: Basis::Official {
                app: "Sennheiser Smart Control 4.9.4",
                place: concat!($file, ", properties, ", $property),
                read_in: Source::Command {
                    name: $property,
                    id: $command,
                    url: concat!(
                        "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/sennheiser/devices.json#L",
                        $line
                    ),
                    date: "2026-12-26",
                },
            },
        }
    };
}

/// The same of Smart Control 4.9.3: `$line` is where `hellzyeahh/earshot`'s notes (MIT) have it.
macro_rules! noted {
    ($model:literal, $file:literal, $feature:expr, $command:literal, $property:literal, $line:literal) => {
        Rests {
            model: $model,
            feature: $feature,
            command: $command,
            on: Basis::Official {
                app: "Sennheiser Smart Control 4.9.3",
                place: concat!($file, ", ", $property),
                read_in: Source::Command {
                    name: $property,
                    id: $command,
                    url: concat!(
                        "https://github.com/hellzyeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/",
                        "docs/research/research_notes/Top%20brand%20headset%20protocols/sennheiser.md#L",
                        $line
                    ),
                    date: "2026-12-29",
                },
            },
        }
    };
}

/// The older headphones, Smart Control 4.9.4: `$line` is where `PairFree`'s `gaia2.json` has the property. The command is the older one.
macro_rules! older {
    ($model:literal, $file:literal, $feature:expr, $command:literal, $property:literal, $line:literal) => {
        Rests {
            model: $model,
            feature: $feature,
            command: $command,
            on: Basis::Official {
                app: "Sennheiser Smart Control 4.9.4",
                place: concat!($file, ", properties, ", $property),
                read_in: Source::Command {
                    name: $property,
                    id: $command,
                    url: concat!(
                        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/sennheiser/gaia2.json#L",
                        $line
                    ),
                    date: "2026-12-29",
                },
            },
        }
    };
}

/// The headphones of [`super::nautilus`]: `$line` is where `nautilus.json` has the change, and the command is its
/// [`super::nautilus::Sent::code`].
macro_rules! nautilus {
    ($model:literal, $file:literal, $feature:expr, $command:literal, $property:literal, $line:literal) => {
        Rests {
            model: $model,
            feature: $feature,
            command: $command,
            on: Basis::Official {
                app: "Sennheiser Smart Control 4.9.4",
                place: concat!($file, ", properties, ", $property),
                read_in: Source::Command {
                    name: $property,
                    id: $command,
                    url: concat!(
                        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/sennheiser/nautilus.json#L",
                        $line
                    ),
                    date: "2026-12-29",
                },
            },
        }
    };
}

const fn pick(pick: Pick) -> Feature {
    Feature::Pick(pick)
}

const NOISE: Feature = Feature::NoiseCancelling;
const TRANSPARENCY: Feature = Feature::Switch(Switch::Transparency);
const PAUSE: Feature = Feature::Switch(Switch::PauseInTransparency);
const ON_HEAD: Feature = Feature::Switch(Switch::OnHead);
const SMART_PAUSE: Feature = Feature::Switch(Switch::SmartPause);
const ANSWER: Feature = Feature::Switch(Switch::AutoAnswer);
const COMFORT: Feature = Feature::Switch(Switch::ComfortCall);
const POWER_OFF: Feature = Feature::PowerOff;
const SIDETONE: Feature = Feature::Sidetone;
const LEVEL: Feature = Feature::TransparencyLevel(Dial::Transparency);
const SOUND: Feature = Feature::SoundMode;
const PROMPTS: Feature = Feature::Prompts;
const TAP: Feature = Feature::TapSensitivity;
const EQUALIZER: Feature = Feature::Equalizer;
const BASS: Feature = Feature::Switch(Switch::BassBoost);
const TOUCH: Feature = Feature::Switch(Switch::Touch);
const LATENCY: Feature = Feature::Switch(Switch::LowLatency);
const PROTECTION: Feature = Feature::Switch(Switch::BatteryProtection);

/// The rows.
#[rustfmt::skip]
pub const RESTS_ON: &[Rests] = &[
    official!("M4AEBT", "m4.json", SIDETONE, 0x0805, "SidetoneState", "741"),
    official!("ACAEBT", "ac1.json", ON_HEAD, 0x0400, "Setting_OnHeadDetection", "32"),
    official!("ACAEBT", "ac1.json", ANSWER, 0x080A, "Setting_AutoCall", "33"),
    official!("ACAEBT", "ac1.json", COMFORT, 0x0814, "Setting_ComfortCall", "34"),
    official!("ACAEBT", "ac1.json", SIDETONE, 0x0805, "SidetoneState", "38"),
    official!("ACAEBT", "ac1.json", POWER_OFF, 0x0600, "Config_SetTimer", "44"),
    official!("ACPAEBT", "acp1.json", PAUSE, 0x1800, "TransparentHearingMode", "96"),
    official!("ACPAEBT", "acp1.json", ON_HEAD, 0x0400, "Setting_OnHeadDetection", "97"),
    official!("ACPAEBT", "acp1.json", SMART_PAUSE, 0x080C, "Setting_SmartPause", "98"),
    official!("ACPAEBT", "acp1.json", ANSWER, 0x080A, "Setting_AutoCall", "99"),
    official!("ACPAEBT", "acp1.json", COMFORT, 0x0814, "Setting_ComfortCall", "100"),
    official!("ACPAEBT", "acp1.json", SIDETONE, 0x0805, "SidetoneState", "104"),
    official!("ATW1", "atw1.json", NOISE, 0x1A04, "ANC_Status", "159"),
    official!("ATW1", "atw1.json", TRANSPARENCY, 0x1804, "TransparentHearing_Status", "161"),
    official!("ATW1", "atw1.json", PAUSE, 0x1800, "TransparentHearingMode", "162"),
    official!("ATW1", "atw1.json", SMART_PAUSE, 0x080C, "Setting_SmartPause", "163"),
    official!("ATW1", "atw1.json", ANSWER, 0x080A, "Setting_AutoCall", "164"),
    official!("ATW1", "atw1.json", SIDETONE, 0x0805, "SidetoneState", "170"),
    official!("ATW1", "atw1.json", POWER_OFF, 0x0600, "Config_SetTimer", "176"),
    official!("MTW3", "tw3.json", NOISE, 0x1A04, "ANC_Status", "943"),
    official!("MTW3", "tw3.json", TRANSPARENCY, 0x1804, "TransparentHearing_Status", "945"),
    official!("MTW3", "tw3.json", PAUSE, 0x1800, "TransparentHearingMode", "946"),
    official!("MTW3", "tw3.json", SMART_PAUSE, 0x080C, "Setting_SmartPause", "947"),
    official!("MTW3", "tw3.json", ANSWER, 0x080A, "Setting_AutoCall", "948"),
    official!("MTW3", "tw3.json", POWER_OFF, 0x0600, "Config_SetTimer", "956"),
    official!("MTW4", "tw4.json", PAUSE, 0x1800, "TransparentHearingMode", "1064"),
    official!("MTW4", "tw4.json", SMART_PAUSE, 0x080C, "Setting_SmartPause", "1065"),
    official!("MTW4", "tw4.json", ANSWER, 0x080A, "Setting_AutoCall", "1066"),
    official!("MTW4", "tw4.json", SIDETONE, 0x0805, "SidetoneState", "1072"),
    official!("MSPORT1", "msport1.json", PAUSE, 0x1800, "TransparentHearingMode", "801"),
    official!("MSPORT1", "msport1.json", SMART_PAUSE, 0x080C, "Setting_SmartPause", "802"),
    official!("MSPORT1", "msport1.json", ANSWER, 0x080A, "Setting_AutoCall", "803"),
    official!("MSPORT1", "msport1.json", SIDETONE, 0x0805, "SidetoneState", "809"),
    official!("MSPORT1", "msport1.json", POWER_OFF, 0x0600, "Config_SetTimer", "818"),
    noted!("ACAEBT", "ac1.json", SOUND, 0x0803, "Sound mode", "390"),
    noted!("ACAEBT", "ac1.json", EQUALIZER, 0x1001, "user-eq-2, SET slider", "456"),
    noted!("ACAEBT", "ac1.json", BASS, 0x1008, "user-eq-2, SET sub-mode", "458"),
    noted!("ACAEBT", "ac1.json", PROMPTS, 0x0801, "Prompt mode", "388"),
    noted!("ACAEBT", "ac1.json", TOUCH, 0x1606, "Touch controls off", "398"),
    noted!("ACAEBT", "ac1.json", LATENCY, 0x0817, "Low-latency mode", "393"),
    noted!("ACPAEBT", "acp1.json", SOUND, 0x0803, "Sound mode", "390"),
    noted!("ACPAEBT", "acp1.json", PROMPTS, 0x0801, "Prompt mode", "388"),
    noted!("ACPAEBT", "acp1.json", TOUCH, 0x1606, "Touch controls off", "398"),
    noted!("ATW1", "atw1.json", LEVEL, 0x1802, "Transparent hearing level (TW)", "377"),
    noted!("ATW1", "atw1.json", SOUND, 0x0803, "Sound mode", "390"),
    noted!("ATW1", "atw1.json", EQUALIZER, 0x1001, "user-eq-2, SET slider", "456"),
    noted!("ATW1", "atw1.json", BASS, 0x1008, "user-eq-2, SET sub-mode", "458"),
    noted!("ATW1", "atw1.json", PROMPTS, 0x0801, "Prompt mode", "388"),
    noted!("ATW1", "atw1.json", TOUCH, 0x1606, "Touch controls off", "398"),
    noted!("ATW1", "atw1.json", LATENCY, 0x0817, "Low-latency mode", "393"),
    noted!("ATW1", "atw1.json", PROTECTION, 0x060A, "Battery protection", "397"),
    noted!("MTW3", "tw3.json", LEVEL, 0x1802, "Transparent hearing level (TW)", "377"),
    noted!("MTW3", "tw3.json", SOUND, 0x0803, "Sound mode", "390"),
    noted!("MTW3", "tw3.json", PROMPTS, 0x0801, "Prompt mode", "388"),
    noted!("MTW3", "tw3.json", TOUCH, 0x1606, "Touch controls off", "398"),
    noted!("MTW3", "tw3.json", LATENCY, 0x0817, "Low-latency mode", "393"),
    noted!("MTW4", "tw4.json", SOUND, 0x0803, "Sound mode", "390"),
    noted!("MTW4", "tw4.json", PROMPTS, 0x0801, "Prompt mode", "388"),
    noted!("MTW4", "tw4.json", TOUCH, 0x1606, "Touch controls off", "398"),
    noted!("MTW4", "tw4.json", LATENCY, 0x0817, "Low-latency mode", "393"),
    noted!("MTW4", "tw4.json", PROTECTION, 0x060A, "Battery protection", "397"),
    noted!("MSPORT1", "msport1.json", LEVEL, 0x1802, "Transparent hearing level (TW)", "377"),
    noted!("MSPORT1", "msport1.json", SOUND, 0x0803, "Sound mode", "390"),
    noted!("MSPORT1", "msport1.json", EQUALIZER, 0x1001, "user-eq-2, SET slider", "456"),
    noted!("MSPORT1", "msport1.json", BASS, 0x1008, "user-eq-2, SET sub-mode", "458"),
    noted!("MSPORT1", "msport1.json", PROMPTS, 0x0801, "Prompt mode", "388"),
    noted!("MSPORT1", "msport1.json", PROTECTION, 0x060A, "Battery protection", "397"),
    noted!("MSPORT1", "msport1.json", TAP, 0x2600, "Tap sensitivity", "400"),
    older!("CX 350BT", "cx350.json", SOUND, 0x0706, "AudioMode", "61"),
    older!("HD 250BT", "hd250.json", SOUND, 0x0706, "AudioMode", "216"),
    older!("HD 350BT", "hd350.json", SOUND, 0x0706, "AudioMode", "371"),
    older!("HD 350BT", "hd350.json", SIDETONE, 0x0707, "SidetoneState", "450"),
    older!("HD 450BT", "hd450.json", SOUND, 0x0706, "AudioMode", "557"),
    older!("HD 450BT", "hd450.json", SIDETONE, 0x0707, "SidetoneState", "636"),
    older!("HD 450SE", "hd450se.json", SOUND, 0x0706, "AudioMode", "743"),
    older!("HD 450SE", "hd450se.json", SIDETONE, 0x0707, "SidetoneState", "822"),
    older!("HD 458BT", "hd458.json", SOUND, 0x0706, "AudioMode", "929"),
    older!("HD 458BT", "hd458.json", SIDETONE, 0x0707, "SidetoneState", "1008"),
    older!("IE 80S BT", "ie80.json", PROMPTS, 0x0701, "Setting_AudioPromptMode", "1074"),
    older!("IE 80S BT", "ie80.json", ANSWER, 0x0604, "Setting_AutoCall", "1105"),
    older!("IE 80S BT", "ie80.json", SMART_PAUSE, 0x0602, "Setting_SmartPause", "1135"),
    older!("IE 80S BT", "ie80.json", POWER_OFF, 0x0109, "Config_SetTimer", "1191"),
    nautilus!("MOMENTUM 3", "m3.json", pick(Pick::NoisePlace), 0x1708, "anc_mode", "69"),
    nautilus!("MOMENTUM 3", "m3.json", SMART_PAUSE, 0xEF01, "proximity", "192"),
    nautilus!("MOMENTUM 3", "m3.json", PROMPTS, 0x0701, "prompt_mode", "237"),
    nautilus!("MOMENTUM 3", "m3.json", pick(Pick::Language), 0x0702, "prompt_language", "279"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::NoiseMode), 0x1703, "anc_state", "803"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::Sound), 0x0A07, "sound_preset", "908"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::Boost), 0xFF07, "boost", "984"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::Distance), 0xFF01, "spatial", "1119"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::Reverb), 0xFF03, "reverb", "1029"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::Loudness), 0xFF09, "dlc", "1074"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::CallEnhancement), 0x0A03, "call_enhancement", "844"),
    nautilus!("PXC 550", "pxc550.json", SMART_PAUSE, 0xEF01, "proximity", "674"),
    nautilus!("PXC 550", "pxc550.json", PROMPTS, 0x0701, "prompt_mode", "719"),
    nautilus!("PXC 550", "pxc550.json", pick(Pick::Language), 0x0702, "prompt_language", "761"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::NoiseMode), 0x1703, "anc_state", "1416"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::Sound), 0x0A07, "sound_preset", "1610"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::Boost), 0xFF07, "boost", "1724"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::Distance), 0xFF01, "spatial", "1859"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::Reverb), 0xFF03, "reverb", "1769"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::Loudness), 0xFF09, "dlc", "1814"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::CallEnhancement), 0x0A03, "call_enhancement", "1457"),
    nautilus!("PXC 550-II", "pxc550II.json", SMART_PAUSE, 0xEF01, "proximity", "1287"),
    nautilus!("PXC 550-II", "pxc550II.json", PROMPTS, 0x0701, "prompt_mode", "1332"),
    nautilus!("PXC 550-II", "pxc550II.json", pick(Pick::Language), 0x0702, "prompt_language", "1374"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sennheiser::models::{SENNHEISER_MODELS, SennheiserModel};

    fn model(id: &str) -> &'static SennheiserModel {
        SENNHEISER_MODELS.iter().find(|m| m.id == id).unwrap()
    }

    // The owner's rule of 2026-12-25 (H2): an entry without a source fails, and so does one that opens nothing.
    #[test]
    fn every_row_names_its_source_and_opens_its_setting() {
        for (i, r) in RESTS_ON.iter().enumerate() {
            let label = format!("{} {}", r.model, r.feature.name());
            assert_eq!(r.on.lacks(r.command), None, "{label}");
            assert!(model(r.model).changes(r.feature), "{label}");
            let same = |o: &&Rests| o.model == r.model && o.feature == r.feature;
            assert_eq!(RESTS_ON.iter().skip(i).filter(same).count(), 1, "{label}");
        }
    }

    // Nobody was seen to take what rests on the app alone, and the app and `dcx` say so.
    #[test]
    fn what_rests_on_the_app_alone_is_said_to_be_untried() {
        for r in RESTS_ON {
            assert!(
                model(r.model).not_tried().contains(&r.feature.name()),
                "{} {}",
                r.model,
                r.feature.name()
            );
        }
    }

    // provenance: derived-doc, the same published files, `sidetone_max` (devices.json L60, L126, L192, L763, L834, L1095): typed out
    // here from the file, not from our table. The Momentum 5: a real one took 0 to 4 (`guard::setting_allowed`).
    #[test]
    fn each_model_has_the_highest_sidetone_of_its_file() {
        let highest: Vec<_> = SENNHEISER_MODELS
            .iter()
            .filter(|m| m.changes(Feature::Sidetone))
            .map(|m| (m.id, m.sidetone_max))
            .collect();
        assert_eq!(
            highest,
            [
                ("M4AEBT", 4),
                ("ACAEBT", 2),
                ("ACPAEBT", 4),
                ("ATW1", 2),
                ("MTW4", 2),
                ("M5AEBT", 4),
                ("MSPORT1", 2),
                // gaia2.json L450-L455 and the like: off 0, min 1, max 2
                ("HD 350BT", 2),
                ("HD 450BT", 2),
                ("HD 450SE", 2),
                ("HD 458BT", 2),
            ]
        );
    }
}
