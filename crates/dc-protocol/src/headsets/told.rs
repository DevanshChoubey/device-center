//! What a headset only tells: nothing here changes it.

use super::models::{Family, Model};

/// Something a headset tells beside its battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// How full the battery is that charges in the base.
    SpareBattery,
    /// The same, of a base that says a percentage.
    SpareLevel,
    /// Noise cancelling, ambient sound or neither.
    NoiseControl,
    /// How much ambient sound comes through.
    AmbientLevel,
    /// Whether the microphone is muted with the headset's own button.
    Microphone,
}

impl Told {
    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::SpareBattery | Self::SpareLevel => "Battery in the base",
            Self::NoiseControl => "Noise control",
            Self::AmbientLevel => "Ambient sound level",
            Self::Microphone => "Microphone",
        }
    }

    /// A value in words.
    #[must_use]
    pub fn words(self, value: u8) -> String {
        let word = match (self, value) {
            // It says the same for a base without one.
            (Self::SpareBattery | Self::SpareLevel, 0) => "None, or empty",
            (Self::SpareBattery, 1 | 2) => "Low",
            (Self::SpareBattery, 3..=5) => "Normal",
            (Self::SpareBattery, 6 | 7) => "High",
            (Self::SpareBattery, 8) => "Full",
            (Self::SpareLevel, 1..=100) => return format!("{value} %"),
            (Self::NoiseControl | Self::AmbientLevel, 0) => "Off",
            (Self::NoiseControl, 1) => "Ambient sound",
            (Self::NoiseControl, 2) => "Noise cancelling",
            (Self::AmbientLevel, 1..=10) => return format!("{value} of 10"),
            (Self::Microphone, 0) => "On",
            (Self::Microphone, 1) => "Muted",
            _ => return format!("Value {value}"),
        };
        word.to_owned()
    }

    /// Its place in the answer to `B0`, on a Nova Pro Wireless with the report number counted.
    ///
    /// Official: `SteelSeries`' own descriptions, in elegos/Linux-Arctis-Manager 1ccd4e4,
    /// `daemon/device-configs/base_arctis_nova_pro_wireless.yaml` L235-L255, `base_arctis_nova_7_gen2.yaml` L109-L138 and
    /// `base_arctis_nova_elite.yaml` L206-L227.
    #[must_use]
    pub fn read(self, model: &Model, report: &[u8]) -> Option<u8> {
        let (pro, elite) = (
            model.family == Family::NovaPro,
            model.family == Family::NovaElite,
        );
        let place = match self {
            Self::SpareBattery | Self::SpareLevel => 7,
            Self::AmbientLevel => 8,
            Self::NoiseControl => 10,
            // The same place on all.
            Self::Microphone => 9,
        };
        let ours = match report {
            [0x06, 0xB0, ..] => pro,
            [0x01, 0xB0, ..] => elite,
            [0xB0, ..] => !pro && !elite,
            _ => false,
        };
        report.get(place).copied().filter(|_| ours)
    }
}

/// What `model` tells.
#[must_use]
pub fn told(model: &Model) -> &'static [Told] {
    if model.family == Family::NovaPro {
        &[
            Told::NoiseControl,
            Told::AmbientLevel,
            Told::Microphone,
            Told::SpareBattery,
        ]
    } else if model.family == Family::NovaElite {
        &[Told::Microphone, Told::SpareLevel]
    } else if model.family == Family::NovaPercent {
        &[Told::Microphone]
    } else {
        &[]
    }
}

#[cfg(test)]
mod tests {
    use super::super::models::find;
    use super::*;

    // Made up, in the layouts named above; the second is observed: an Arctis Nova 7 (22A1), Linux, 2026-09-06, the capture in
    // Linux-Arctis-Manager ce07325 `daemon/device-configs/nova_7_gen2.yaml`.
    #[test]
    fn it_is_read_from_the_status() {
        let pro = find(0x1038, 0x12E0).unwrap();
        let status = [6, 0xB0, 0, 0, 1, 2, 8, 6, 5, 1, 2, 10, 0, 0, 8, 8];
        let words = |what: Told| what.words(what.read(pro, &status).unwrap());
        assert_eq!(
            told(pro).iter().map(|t| words(*t)).collect::<Vec<_>>(),
            ["Noise cancelling", "5 of 10", "Muted", "High"]
        );
        let seven = find(0x1038, 0x22A1).unwrap();
        let real = [0xB0, 0x03, 0x64, 0x03, 0x63, 0x64, 0, 0, 1, 0];
        assert_eq!(Told::Microphone.read(seven, &real), Some(0));
        assert_eq!(Told::Microphone.read(pro, &real), None);
        assert_eq!(Told::Microphone.read(seven, &real[..9]), None);
        assert_eq!(Told::Microphone.words(7), "Value 7");
        assert_eq!(told(find(0x1038, 0x2202).unwrap()), []);
    }
}
