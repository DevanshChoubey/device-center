// The facts are from the projects named beside each entry, read on 2026-12-25; `docs/xiaomi-id-audit.md`
// says of each source what kind it is. The table is ours.

//! What was opened because two separate sources agree on it, with both sources beside it.
//!
//! The changes this app took before are argued in `docs/xiaomi-id-audit.md`, "Changes per model". The
//! ones added when one of the two sources no longer had to be a real pair are here: each source lists
//! the change for the model itself, never for a sister model, and neither takes it from the other.

use crate::wire::Source;

/// A change two sources agree on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The noise control mode: attribute 4 of the target info, `0`, `1` or `2`.
    NoiseControl,
    /// The equalizer preset, config `0x07`.
    EqPreset,
    /// The single, double and triple tap, config `0x02`.
    Taps,
}

impl Change {
    /// The id the sources name: the opcode of the target info change, or the config id.
    #[must_use]
    pub const fn id(self) -> u16 {
        match self {
            Self::NoiseControl => 0x08,
            Self::EqPreset => 0x07,
            Self::Taps => 0x02,
        }
    }
}

/// One change of one model, and the two sources that give it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agreed {
    /// The model's name in the table.
    pub model: &'static str,
    /// The change.
    pub change: Change,
    /// Whether a project says it was made on a real pair of this model. Where none does, the app and
    /// `dcx` say that nobody has tried it.
    pub tried: bool,
    /// Two sources that do not take it from each other.
    pub sources: [Source; 2],
}

macro_rules! source {
    ($repo:literal, $commit:literal, $at:literal, $name:literal, $id:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!("https://github.com/", $repo, "/blob/", $commit, "/", $at),
            date: "2026-12-25",
        }
    };
}

/// The product list of the maker's own app.
macro_rules! app_list {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "Omega-Destroyer/PairFree",
            "629c1344a354dc25a29b02ee1e3cf8718f97fafa",
            $at,
            $name,
            $id
        )
    };
}

/// Gadgetbridge, read in a copy: its own site was not reachable from where the table was made.
macro_rules! gadgetbridge {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "Alessio-Olivieri/gadgetbridge-gear-s3",
            "06b2c449b82da01345df5139daa90a4d6f7cccc7",
            $at,
            $name,
            $id
        )
    };
}

/// Written for and tried on a real Redmi Buds 5.
macro_rules! xiaomi_buds {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "SKVhacks/Xiaomi-Buds",
            "bc2f29ef874344c77164bf94764a32fbddcdaf57",
            $at,
            $name,
            $id
        )
    };
}

/// Written for and tried on a real Redmi Buds 8.
macro_rules! buds_bar {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "ChristianVeneko/redmi-buds-bar",
            "8c2bedbd5e438e81e5ca07319eb513aba1c9c146",
            $at,
            $name,
            $id
        )
    };
}

/// Written for and tried on a real Xiaomi `OpenWear` (507F), firmware 1.0.4.7.
macro_rules! xiaomi_pods {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "403bug/XiaomiPods",
            "39577a9679205d4f4a6868a9ba96b0c830fbc08a",
            $at,
            $name,
            $id
        )
    };
}

use Change::{EqPreset, NoiseControl, Taps};

/// Everything opened that way.
pub static AGREED: &[Agreed] = &[
    Agreed {
        model: "Redmi Buds 5",
        change: NoiseControl,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L336",
                "noise_ctrl 1, 2, 3 (off, noise cancelling, transparency)",
                0x08
            ),
            xiaomi_buds!(
                "src/XiaomiBuds/Devices/RedmiBuds/BudsProtocol.cs#L223",
                "SoundModePayload",
                0x08
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 5",
        change: EqPreset,
        tried: true,
        sources: [
            app_list!("data/xiaomi/products.json#L336", "effects 0, 6, 5, 1", 0x07),
            xiaomi_buds!(
                "src/XiaomiBuds/Devices/RedmiBuds/BudsModels.cs#L116",
                "EqPresets of the Redmi Buds 5",
                0x07
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 6",
        change: NoiseControl,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L830",
                "noise_ctrl 1, 2, 3 (off, noise cancelling, transparency)",
                0x08
            ),
            gadgetbridge!(
                "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/redmibuds/RedmiBuds6Coordinator.java#L23",
                "getAmbientSoundModes, as RedmiBuds5ProCoordinator L46",
                0x08
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 6",
        change: EqPreset,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L830",
                "effects 0, 6, 5, 1, 10",
                0x07
            ),
            gadgetbridge!(
                "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/redmibuds/RedmiBuds6Coordinator.java#L23",
                "getEqualizerPresets, as RedmiBuds5ProCoordinator L73",
                0x07
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 6",
        change: Taps,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L830",
                "click_action of 4006, 4001 and 4002",
                0x02
            ),
            gadgetbridge!(
                "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/redmibuds/RedmiBuds6Coordinator.java#L23",
                "getSingleTapActions and getTapActions, as RedmiBuds5ProCoordinator L95-L115",
                0x02
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 6 Active",
        change: EqPreset,
        tried: false,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L581",
                "effects 0, 6, 5, 1, 7",
                0x07
            ),
            gadgetbridge!(
                "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/redmibuds/RedmiBuds6ActiveCoordinator.java#L27",
                "getEqualizerPresets",
                0x07
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 6 Active",
        change: Taps,
        tried: false,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L581",
                "click_action of 4006, 4001 and 4002",
                0x02
            ),
            gadgetbridge!(
                "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/redmibuds/RedmiBuds6ActiveCoordinator.java#L49",
                "getSingleTapActions and getTapActions",
                0x02
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 6 Lite",
        change: Taps,
        tried: false,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L638",
                "click_action of 4006, 4001 and 4002",
                0x02
            ),
            gadgetbridge!(
                "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/redmibuds/RedmiBuds6LiteCoordinator.java#L65",
                "getSingleTapActions and getTapActions",
                0x02
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 8",
        change: NoiseControl,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L1817",
                "noise_ctrl 1, 2, 3 (off, noise cancelling, transparency)",
                0x08
            ),
            buds_bar!(
                "Tests/BudsProtocolTests/Fixtures.swift#L19",
                "ancOff, recorded",
                0x08
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 8",
        change: Taps,
        tried: false,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L1817",
                "click_action of 4006, 4001 and 4002",
                0x02
            ),
            buds_bar!(
                "Sources/BudsProtocol/BudsModel.swift#L130",
                "singleTapActions and tapActions",
                0x02
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 8 Active",
        change: Taps,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L1396",
                "click_action of 4006, 4001 and 4002",
                0x02
            ),
            gadgetbridge!(
                "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/redmibuds/RedmiBuds8ActiveCoordinator.java#L60",
                "getSingleTapActions and getTapActions",
                0x02
            ),
        ],
    },
    Agreed {
        model: "Redmi Buds 8 Lite",
        change: NoiseControl,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L1698",
                "noise_ctrl 1, 3, 2 (off, noise cancelling, transparency)",
                0x08
            ),
            source!(
                "cancng/BudsPanel",
                "7aead4c97c33462c536d04a4db04f5f6b11fbe39",
                "MiProtocol.cs#L352",
                "SetAnc, tried on a Redmi Buds 8 Lite",
                0x08
            ),
        ],
    },
    Agreed {
        model: "Xiaomi OpenWear",
        change: EqPreset,
        tried: true,
        sources: [
            app_list!("data/xiaomi/products.json#L708", "effects 0, 6, 1", 0x07),
            xiaomi_pods!(
                "app/src/main/java/io/github/xiaomipods/coloros/SettingsPanel.java#L29",
                "SOUND_MODES",
                0x07
            ),
        ],
    },
    Agreed {
        model: "Xiaomi OpenWear",
        change: Taps,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L708",
                "click_action of 4006, 4001 and 4002",
                0x02
            ),
            xiaomi_pods!(
                "app/src/main/java/io/github/xiaomipods/coloros/XiaomiPodsClient.java#L349",
                "updateGesture",
                0x02
            ),
        ],
    },
    Agreed {
        model: "Xiaomi OpenWear Pro",
        change: EqPreset,
        tried: true,
        sources: [
            app_list!(
                "data/xiaomi/products.json#L1454",
                "effects 21, 14, 15, 1, 6",
                0x07
            ),
            source!(
                "maniacx/BudsLink",
                "583a2a9ed0da6384bb8d6978ae5deb13706ebfb4",
                "src/lib/devices/redmiBuds/deviceConfigs/XiaomiOpenWearStereoPro.js#L12",
                "eqPreset, by the owner of a pair (pull request 186)",
                0x07
            ),
        ],
    },
];

/// The entry for `change` of the model of this name, if it was opened because two sources agree.
#[must_use]
pub fn agreed(model: &str, change: Change) -> Option<&'static Agreed> {
    AGREED
        .iter()
        .find(|a| a.model == model && a.change == change)
}

#[cfg(test)]
mod tests {
    use super::super::messages::{ConfigSet, GestureKind, Request};
    use super::super::models::XIAOMI_MODELS;
    use super::*;

    // Every value an entry opens, as this app writes it, against the bytes its sources write. Typed out:
    // the start `FE DC BA`, the kind and the opcode, the length, our number 4, the payload, `EF`.
    // provenance: noise control: observed by others, redmi-buds-bar Fixtures.swift:19-20 (8c2bedb), and
    // the payload in Xiaomi-Buds BudsProtocol.cs:223 (bc2f29e) and BudsPanel MiProtocol.cs:352
    // (7aead4c). Presets: Xiaomi-Buds BudsProtocol.cs:225 and XiaomiPods XiaomiPodsClient.java:361
    // (39577a9). Taps: XiaomiPodsClient.java:349-352 and BudsPanel MiProtocol.cs:356. The values are
    // those of the entries' sources, read again 2026-12-25
    #[test]
    fn what_two_sources_agree_on_is_written_as_they_write_it() {
        let written = |change| {
            let bytes = Request::Set(change).encode(4).unwrap();
            let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
            hex.concat()
        };
        for a in AGREED {
            let model = XIAOMI_MODELS.iter().find(|m| m.name == a.model).unwrap();
            let changes = &model.caps.changes;
            match a.change {
                Change::NoiseControl => {
                    for (mode, bytes) in [
                        (0, "FEDCBAC408000404020400EF"),
                        (1, "FEDCBAC408000404020401EF"),
                        (2, "FEDCBAC408000404020402EF"),
                    ] {
                        assert_eq!(written(ConfigSet::NoiseControl(mode)), bytes);
                    }
                }
                Change::EqPreset => {
                    let known = [
                        (0x00, "FEDCBAC4F200050403000700EF"),
                        (0x01, "FEDCBAC4F200050403000701EF"),
                        (0x05, "FEDCBAC4F200050403000705EF"),
                        (0x06, "FEDCBAC4F200050403000706EF"),
                        (0x07, "FEDCBAC4F200050403000707EF"),
                        (0x0A, "FEDCBAC4F20005040300070AEF"),
                        (0x0E, "FEDCBAC4F20005040300070EEF"),
                        (0x0F, "FEDCBAC4F20005040300070FEF"),
                        (0x15, "FEDCBAC4F200050403000715EF"),
                    ];
                    for preset in changes.eq_presets {
                        let (_, bytes) = known.iter().find(|(p, _)| p == preset).unwrap();
                        assert_eq!(written(ConfigSet::EqPreset(*preset)), *bytes);
                    }
                }
                Change::Taps => {
                    for (kind, start) in [
                        (GestureKind::Single, "FEDCBAC4F200070405000204"),
                        (GestureKind::Double, "FEDCBAC4F200070405000201"),
                        (GestureKind::Triple, "FEDCBAC4F200070405000202"),
                    ] {
                        for action in changes.gestures.of(kind) {
                            let left = ConfigSet::Gesture {
                                kind,
                                left: *action,
                                right: 0xFF,
                            };
                            assert_eq!(written(left), format!("{start}0{action}FFEF"));
                            let right = ConfigSet::Gesture {
                                kind,
                                left: 0xFF,
                                right: *action,
                            };
                            assert_eq!(written(right), format!("{start}FF0{action}EF"));
                        }
                    }
                }
            }
        }
    }
}
