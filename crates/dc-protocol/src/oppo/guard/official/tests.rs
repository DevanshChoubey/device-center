//! What the maker's own list opens (docs/oppo-id-audit.md, "Opened by the maker's own list"). Every
//! byte here is typed out from that list (`protocolIndex`: a noise mode's bit is `1 << index`, a
//! preset's byte the index itself), never from our tables.

use super::super::*;
use crate::oppo::bitmap::Capabilities;
use crate::oppo::gestures::{Gesture, Side};
use crate::oppo::models::{OppoEqPreset, model_by_product_id};

fn model(id: u32) -> &'static OppoModel {
    model_by_product_id(id).unwrap()
}

/// The whole frame, laid out by hand: `AA <len> 00 00 <command LE> <seq> <payload length LE> <payload>`.
fn frame(command: u16, payload: &[u8]) -> Vec<u8> {
    let n = u8::try_from(payload.len()).unwrap();
    let [low, high] = command.to_le_bytes();
    let length = n.checked_add(7).unwrap();
    let mut out = vec![0xAA, length, 0x00, 0x00, low, high, 0x01, n, 0x00];
    out.extend_from_slice(payload);
    out
}

/// The noise control bytes after `01 01` that the maker's list opens.
const NOISE: &[(u32, &[&[u8]])] = &[
    (
        0x06_3414,
        &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x20], &[0x10]],
    ),
    (0x06_7052, &[&[0x01], &[0x02], &[0x08]]),
    (0x06_0C14, &[&[0x10], &[0x04]]),
    (
        0x06_3014,
        &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x20], &[0x10]],
    ),
    (0x06_4C14, &[&[0x02], &[0x04], &[0x01]]),
    (
        0x06_6414,
        &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x20], &[0x10]],
    ),
    (0x06_7414, &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x10]]),
    (0x05_0C10, &[&[0x02], &[0x04], &[0x01]]),
    (0x06_4010, &[&[0x02], &[0x04], &[0x01]]),
    (0x06_5010, &[&[0x02], &[0x04], &[0x01]]),
    (
        0x06_6810,
        &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x20], &[0x10]],
    ),
    (
        0x06_7C10,
        &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x20], &[0x10]],
    ),
    (
        0x06_9C10,
        &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x20], &[0x10]],
    ),
    (0x06_A010, &[&[0x02], &[0x04], &[0x01]]),
    (
        0x06_BC10,
        &[
            &[0x01],
            &[0x04],
            &[0x80],
            &[0x40],
            &[0x20],
            &[0x10],
            &[0x00, 0x08],
        ],
    ),
    (0x06_E810, &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x10]]),
    (0x06_F010, &[&[0x02], &[0x04], &[0x01]]),
    (
        0x05_2052,
        &[&[0x01], &[0x02], &[0x20], &[0x04], &[0x10], &[0x08]],
    ),
    (0x06_0812, &[&[0x01], &[0x02], &[0x04], &[0x08]]),
    (
        0x06_3812,
        &[&[0x01], &[0x02], &[0x20], &[0x04], &[0x10], &[0x08]],
    ),
    (0x06_4012, &[&[0x01], &[0x02], &[0x04], &[0x10], &[0x08]]),
    (
        0x06_7452,
        &[&[0x01], &[0x02], &[0x20], &[0x04], &[0x10], &[0x08]],
    ),
    (
        0x06_7852,
        &[&[0x01], &[0x02], &[0x20], &[0x04], &[0x10], &[0x08]],
    ),
];

type Presets = &'static [(u8, OppoEqPreset)];

/// The presets that the maker's list opens, by its numbers and names, and the models that have them.
const PRESETS: &[(&[u32], Presets)] = &[
    (
        &[0x06_2814],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::Bass),
            (2, OppoEqPreset::Bold),
        ],
    ),
    (
        &[0x06_E410],
        &[(3, OppoEqPreset::Vibrant), (4, OppoEqPreset::Dynaudio)],
    ),
    (
        &[
            0x06_6C12, 0x05_0C12, 0x05_1812, 0x05_1C52, 0x05_2052, 0x06_3812, 0x06_4012, 0x06_6012,
            0x06_7452, 0x06_7852,
        ],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::DeepBass),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::ClearBass),
        ],
    ),
    (
        &[0x06_1414, 0x06_1814, 0x06_3014],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::Bass),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::Bold),
        ],
    ),
    (
        &[0x06_1C14],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::Bass),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::Gentle),
        ],
    ),
    (
        &[0x06_4814],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::Bold),
            (2, OppoEqPreset::Bass),
        ],
    ),
    (
        &[0x06_4C14],
        &[
            (3, OppoEqPreset::Balanced),
            (4, OppoEqPreset::Vocal),
            (5, OppoEqPreset::Bass),
        ],
    ),
    (
        &[0x06_5C14, 0x06_B810],
        &[
            (0, OppoEqPreset::Default),
            (1, OppoEqPreset::Vibrant),
            (2, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x06_6054, 0x06_6414, 0x06_7414],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::Bass),
            (2, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x05_0C10],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::BassBoost),
            (2, OppoEqPreset::Bold),
            (3, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x06_3010],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::BassBoost),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::Gentle),
        ],
    ),
    (
        &[
            0x06_3410, 0x06_4410, 0x06_4C10, 0x06_6810, 0x06_6C10, 0x06_7810, 0x06_7C10, 0x06_8810,
            0x06_9010, 0x06_A010, 0x06_F010,
        ],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::BassBoost),
            (2, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x06_4010],
        &[
            (0, OppoEqPreset::Classic),
            (1, OppoEqPreset::DynamicBass),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::Clear),
        ],
    ),
    (
        &[0x06_5010],
        &[
            (0, OppoEqPreset::RenoDawn),
            (1, OppoEqPreset::BassBoost),
            (2, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x06_5810],
        &[
            (0, OppoEqPreset::RenoSunriseGlow),
            (1, OppoEqPreset::BassBoost),
            (2, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x06_8410],
        &[
            (0, OppoEqPreset::RenoPurpleGalaxy),
            (1, OppoEqPreset::BassBoost),
            (2, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x06_9850, 0x06_A450, 0x06_AC50, 0x06_B050, 0x06_B450],
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::Vocal),
            (2, OppoEqPreset::BassBoost),
        ],
    ),
    (
        &[0x06_9C10],
        &[
            (0, OppoEqPreset::GalacticMonologue),
            (1, OppoEqPreset::BassBoost),
            (2, OppoEqPreset::Vocal),
        ],
    ),
    (
        &[0x06_BC10, 0x06_C010],
        &[
            (0, OppoEqPreset::UltimateSound),
            (1, OppoEqPreset::Vocal),
            (2, OppoEqPreset::ThunderingBass),
            (3, OppoEqPreset::Dynaudio),
        ],
    ),
    (
        &[0x06_E810, 0x06_F450],
        &[
            (0, OppoEqPreset::UltimateSound),
            (1, OppoEqPreset::ThunderingBass),
            (2, OppoEqPreset::Vocal),
        ],
    ),
];

/// The presets of the tables above that `id` has.
pub(in crate::oppo) fn presets_of(id: u32) -> Presets {
    let mut all = PRESETS.iter();
    all.find(|(models, _)| models.contains(&id))
        .map_or(&[], |(_, presets)| *presets)
}

/// The switches that the maker's list opens, by their byte: the list's numbers 4, 6, 8, 9, 11, 17, 26, 27, 29.
const SWITCHES: &[(u32, &[u8])] = &[
    (0x06_7014, &[0x1D]),
    (0x06_2014, &[0x04, 0x11, 0x1D, 0x0B]),
    (0x06_3C14, &[0x1D]),
    (0x06_2814, &[0x1D]),
    (0x06_7814, &[0x1D]),
    (0x06_3414, &[0x04, 0x11, 0x1D, 0x0B]),
    (0x05_0C14, &[0x1D]),
    (0x05_1014, &[0x1D]),
    (0x06_2414, &[0x1D]),
    (0x06_3810, &[0x06]),
    (0x06_C410, &[0x04, 0x1D, 0x0B]),
    (0x06_8010, &[0x06]),
    (0x06_6010, &[0x11]),
    (0x06_EC10, &[0x1D]),
    (0x06_1012, &[0x06]),
    (0x06_1C12, &[0x11, 0x08, 0x1D]),
    (0x06_3412, &[0x09, 0x08, 0x1D]),
    (0x06_3012, &[0x09, 0x08, 0x1D]),
    (0x06_6C12, &[0x1A, 0x09, 0x08]),
    (0x06_5C12, &[0x06, 0x11]),
    (0x06_7052, &[0x11, 0x1B]),
    (0x06_6452, &[0x09, 0x08]),
    (0x06_0C14, &[0x04, 0x11, 0x0B]),
    (0x06_1C14, &[0x06]),
    (0x06_3014, &[0x04, 0x06, 0x11, 0x1D, 0x0B]),
    (0x06_4814, &[0x06]),
    (0x06_4C14, &[0x06, 0x11, 0x1D, 0x0B]),
    (0x06_6054, &[0x11]),
    (0x06_6414, &[0x04, 0x11, 0x1D, 0x0B]),
    (0x06_7414, &[0x04, 0x11, 0x1D, 0x0B]),
    (0x05_0C10, &[0x1D]),
    (0x06_0C10, &[0x04]),
    (0x06_1C10, &[0x09]),
    (0x06_3C10, &[0x04, 0x0B]),
    (0x06_4010, &[0x04, 0x06, 0x11]),
    (0x06_4410, &[0x06]),
    (0x06_4C10, &[0x06, 0x11]),
    (0x06_5010, &[0x04, 0x06]),
    (0x06_5810, &[0x06, 0x11]),
    (0x06_6810, &[0x04, 0x06, 0x11, 0x1D, 0x0B]),
    (0x06_6C10, &[0x06]),
    (0x06_7410, &[0x04, 0x0B]),
    (0x06_7810, &[0x06, 0x11]),
    (0x06_7C10, &[0x04, 0x06, 0x11, 0x0B]),
    (0x06_8410, &[0x06]),
    (0x06_8810, &[0x06]),
    (0x06_8C10, &[0x0B]),
    (0x06_9010, &[0x06, 0x11, 0x0B]),
    (0x06_9850, &[0x11]),
    (0x06_9C10, &[0x04, 0x06, 0x11, 0x0B]),
    (0x06_A010, &[0x06, 0x11, 0x0B]),
    (0x06_A450, &[0x06, 0x11]),
    (0x06_AC50, &[0x11]),
    (0x06_B050, &[0x06, 0x11]),
    (0x06_B450, &[0x06, 0x11]),
    (0x06_B810, &[0x04, 0x06, 0x11]),
    (0x06_BC10, &[0x04, 0x06, 0x11, 0x0B]),
    (0x06_C810, &[0x1D]),
    (0x06_E010, &[0x04, 0x06]),
    (0x06_E810, &[0x04, 0x11, 0x1D, 0x0B]),
    (0x06_F010, &[0x06, 0x11, 0x0B]),
    (0x06_F450, &[0x06, 0x11]),
    (0x05_0C12, &[0x06, 0x11, 0x08, 0x1D]),
    (0x05_1812, &[0x06, 0x11, 0x1B, 0x08]),
    (0x05_1C52, &[0x06, 0x11, 0x1B, 0x08]),
    (0x05_2052, &[0x06, 0x11, 0x1A, 0x09, 0x1B, 0x08]),
    (0x06_0812, &[0x1A, 0x08]),
    (0x06_3812, &[0x04, 0x06, 0x1A, 0x09, 0x08, 0x1D]),
    (0x06_4012, &[0x06, 0x11, 0x1A, 0x09, 0x1B]),
    (0x06_6012, &[0x06, 0x11, 0x1B]),
    (0x06_7452, &[0x04, 0x06, 0x11, 0x1A, 0x09, 0x1B, 0x08]),
    (0x06_7852, &[0x04, 0x06, 0x11, 0x1A, 0x09, 0x1B, 0x08]),
    (0x05_0812, &[0x1D]),
];

/// A tap or hold, by its byte, and the function bytes the list has for it.
type Functions = (u8, &'static [u8]);

/// The gestures that the maker's list opens (`action_byte` and `wire`), and the models that have them. The voice
/// assistant (3) and switching devices (13) are never written, nor the Buds' and Buds Z's previous track (4).
const GESTURES: &[(&[u32], &[Functions])] = &[
    (&[0x06_0414, 0x06_0814], &[(0x02, &[0x01, 0x05])]),
    (&[0x06_0C10], &[(0x02, &[0x00, 0x01, 0x05, 0x06])]),
    (
        &[0x06_1414, 0x06_1814],
        &[
            (0x01, &[0x00, 0x01]),
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x05, 0x06]),
        ],
    ),
    (
        &[0x06_1C10],
        &[
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x11]),
            (0x04, &[0x00, 0x0B, 0x0C]),
        ],
    ),
    (
        &[
            0x06_1C14, 0x06_2014, 0x06_2814, 0x06_3014, 0x06_4814, 0x06_4C14, 0x06_6054, 0x06_6414,
            0x06_6810, 0x06_7410, 0x06_7414, 0x06_7C10, 0x06_9010, 0x06_9850, 0x06_9C10, 0x06_A010,
            0x06_A450, 0x06_AC50, 0x06_B050, 0x06_B450, 0x06_BC10, 0x06_C010, 0x06_C810, 0x06_E810,
            0x06_F010, 0x06_F450,
        ],
        &[
            (0x01, &[0x00, 0x01]),
            (0x02, &[0x00, 0x01, 0x05, 0x06, 0x11]),
            (0x03, &[0x00, 0x05, 0x06, 0x11]),
        ],
    ),
    (
        &[0x06_2810],
        &[
            (0x01, &[0x00, 0x01]),
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x11]),
            (0x04, &[0x00, 0x0B, 0x0C]),
        ],
    ),
    (
        &[
            0x06_3010, 0x06_4410, 0x06_4C10, 0x06_5810, 0x06_6C10, 0x06_7810, 0x06_8410, 0x06_8810,
        ],
        &[
            (0x01, &[0x00, 0x01]),
            (0x02, &[0x00, 0x01, 0x05, 0x06, 0x11]),
            (0x03, &[0x00, 0x05, 0x06, 0x11]),
            (0x04, &[0x00, 0x0B, 0x0C]),
        ],
    ),
    (
        &[0x06_3812, 0x06_4012, 0x06_7452, 0x06_7852],
        &[
            (0x02, &[0x00, 0x01, 0x06]),
            (0x03, &[0x00, 0x05, 0x06, 0x0B, 0x0C, 0x11]),
            (0x04, &[0x00, 0x08, 0x11]),
        ],
    ),
    (
        &[0x06_3C10],
        &[
            (0x01, &[0x00, 0x01, 0x05, 0x06]),
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x01, 0x05, 0x06]),
        ],
    ),
    (
        &[0x06_4010, 0x06_5010],
        &[
            (0x01, &[0x00, 0x01]),
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x11]),
        ],
    ),
    (
        &[0x06_6012],
        &[
            (0x02, &[0x00, 0x01, 0x06]),
            (0x03, &[0x00, 0x05, 0x06, 0x0B, 0x0C, 0x11]),
        ],
    ),
    (
        &[0x06_B810],
        &[
            (0x02, &[0x00, 0x01, 0x05, 0x06, 0x11]),
            (0x03, &[0x00, 0x05, 0x06, 0x0B, 0x0C, 0x11]),
            (0x04, &[0x00, 0x0B, 0x0C]),
        ],
    ),
    (
        &[0x06_E010],
        &[
            (0x02, &[0x00, 0x01, 0x05, 0x06, 0x11]),
            (0x03, &[0x00, 0x05, 0x06, 0x0B, 0x0C, 0x11]),
        ],
    ),
];

fn gestures_of(id: u32) -> &'static [Functions] {
    let mut all = GESTURES.iter();
    all.find(|(models, _)| models.contains(&id))
        .map_or(&[], |(_, gestures)| *gestures)
}

/// Whether the tables above have the change `request` makes on `m`: what other tests of the guard may
/// except from the rule they pin. Never read from the list of the guard.
pub(in crate::oppo) fn typed(m: &OppoModel, request: &Request) -> bool {
    if let Request::SetNoiseControl(set) = request {
        let mut rows = NOISE.iter();
        return rows.any(|(id, modes)| *id == m.product_id && modes.contains(set));
    }
    if let Request::SetFeatureSwitch(feature, _) = request {
        let mut rows = SWITCHES.iter();
        return rows.any(|(id, ids)| *id == m.product_id && ids.contains(&feature.id()));
    }
    if let Request::SetGesture {
        gesture, function, ..
    } = request
    {
        let mut rows = gestures_of(m.product_id).iter();
        return rows.any(|(act, all)| *act == gesture.act() && all.contains(function));
    }
    let (Request::SetEqPreset(id) | Request::SetModelEqPreset(_, id)) = request else {
        return false;
    };
    presets_of(m.product_id).iter().any(|(p, _)| p == id)
}

/// A bitmap of two bytes with only the bits `bits` (below 16) set.
fn bitmap(bits: &[u8]) -> Capabilities {
    let mut reply = [0_u8; 3];
    for bit in bits {
        let byte = if *bit < 8 { 1 } else { 2 };
        reply[byte] |= 1 << (bit % 8);
    }
    Capabilities::from_reply(&reply).unwrap()
}

/// Every change of the tables above, with the command and payload it must send.
fn changes() -> Vec<(&'static OppoModel, Request, u16, Vec<u8>)> {
    let mut all = Vec::new();
    for (id, modes) in NOISE {
        for bytes in *modes {
            let payload = [&[0x01, 0x01], *bytes].concat();
            all.push((model(*id), Request::SetNoiseControl(bytes), 0x0404, payload));
        }
    }
    for (models, presets) in PRESETS {
        for id in *models {
            for (preset, name) in *presets {
                let m = model(*id);
                assert_eq!(m.preset_of(*preset), *name, "{}", m.name);
                all.push((m, set_eq_preset(m, *preset), 0x0406, vec![*preset]));
            }
        }
    }
    all
}

/// The same for the switches and the gestures.
fn more_changes() -> Vec<(&'static OppoModel, Request, u16, Vec<u8>)> {
    let mut all = Vec::new();
    for (id, ids) in SWITCHES {
        for switch in *ids {
            let feature = Feature::from_id(*switch).unwrap();
            assert!(model(*id).has(feature), "{id:06X} {feature:?}");
            for (on, byte) in [(true, 0x01), (false, 0x00)] {
                let request = Request::SetFeatureSwitch(feature, on);
                all.push((model(*id), request, 0x0403, vec![*switch, byte]));
            }
        }
    }
    for (models, gestures) in GESTURES {
        for (id, (act, functions)) in models
            .iter()
            .flat_map(|id| gestures.iter().map(move |g| (id, g)))
        {
            let gesture = Gesture::ALL.into_iter().find(|g| g.act() == *act).unwrap();
            for function in *functions {
                for (side, bud) in [(Side::Left, 0x01), (Side::Right, 0x02)] {
                    let request = Request::SetGesture {
                        side,
                        gesture,
                        buttons: 0b10,
                        function: *function,
                    };
                    all.push((
                        model(*id),
                        request,
                        0x0401,
                        vec![1, bud, 0x01, *act, *function],
                    ));
                }
            }
        }
    }
    all
}

// Bits 3 (gestures) and 7 (switches) are set, the disputed 41 and 49 are read clear.
#[test]
fn the_switches_and_gestures_of_the_makers_list_go_out_with_their_bytes() {
    let link = Capabilities::from_reply(&[0x00, 0b1000_1000, 0, 0, 0, 0, 0, 0]).unwrap();
    let nothing = Capabilities::from_reply(&[0; 8]).unwrap();
    for (m, request, command, payload) in more_changes() {
        let name = m.name;
        assert_eq!(
            write_off_on_link(m, &request, Some(&link)),
            None,
            "{name} {request:?}"
        );
        assert!(
            write_off_on_link(m, &request, Some(&nothing)).is_some(),
            "{name} {request:?}"
        );
        assert_eq!(
            request.encode(1),
            Ok(frame(command, &payload)),
            "{name} {request:?}"
        );
        assert!(untried(m, &request), "{name} {request:?}");
    }
}

#[test]
fn what_the_makers_list_opens_goes_out_with_its_bytes() {
    for (m, request, command, payload) in changes() {
        let bits = bitmap(&[8, 10]);
        for link in [None, Some(&bits)] {
            let off = write_off_on_link(m, &request, link);
            assert_eq!(off, None, "{} {request:?}", m.name);
        }
        let sent = request.encode(1);
        assert_eq!(sent, Ok(frame(command, &payload)), "{} {request:?}", m.name);
        assert!(untried(m, &request), "{} {request:?}", m.name);
    }
}

// Bit 8 is noise control, bit 10 the equalizer (`PairFree` docs/oneplus/CAPABILITIES.md L15, L17,
// 629c134). A reply of the status alone says nothing about either.
#[test]
fn earbuds_that_leave_the_command_out_are_not_written() {
    let silent = Capabilities::from_reply(&[0x00]).unwrap();
    for (m, request, command, _) in changes() {
        let other = bitmap(&[if command == 0x0404 { 10 } else { 8 }]);
        let off = write_off_on_link(m, &request, Some(&other));
        assert_eq!(off, Some(NOT_LISTED), "{} {request:?}", m.name);
        assert_eq!(write_off_on_link(m, &request, Some(&silent)), None);
    }
}

// The list of the guard has the rows of the tables above and nothing else, each mode of a row is a mode
// of the model, and nothing is opened twice.
#[test]
fn the_list_has_what_was_checked_and_no_more() {
    let mut noise = 0;
    let mut presets = 0;
    let mut switches = 0;
    let mut gestures = 0;
    for row in official() {
        let m = model(row.model);
        assert_eq!(m.product_id, row.model, "a row's own id");
        for other in TWO_SOURCES.iter().filter(|t| t.model == row.model) {
            let twice = match (row.what, other.what) {
                (Opened::Switches(open), Opened::Switch(switch)) => open.contains(&switch),
                (one, two) => std::mem::discriminant(&one) == std::mem::discriminant(&two),
            };
            assert!(!twice, "{} {:?}", m.name, other.what);
        }
        match row.what {
            Opened::Noise(modes) => {
                let sets: Vec<&[u8]> = modes.iter().map(|n| m.noise_of(*n).unwrap().set).collect();
                let (_, typed) = NOISE.iter().find(|(id, _)| *id == row.model).unwrap();
                assert_eq!(sets, *typed, "{}", m.name);
                noise += 1;
            }
            Opened::Equalizer(ids) => {
                let typed: Vec<u8> = presets_of(row.model).iter().map(|(id, _)| *id).collect();
                assert_eq!(ids, typed, "{}", m.name);
                presets += 1;
            }
            Opened::Switches(open) => {
                let (_, typed) = SWITCHES.iter().find(|(id, _)| *id == row.model).unwrap();
                let ids: Vec<u8> = open.iter().map(|f| f.id()).collect();
                assert_eq!(ids, *typed, "{}", m.name);
                switches += 1;
            }
            Opened::Gestures(open, actions) => {
                let typed = gestures_of(row.model);
                let acts: Vec<u8> = open.iter().map(|g| g.act()).collect();
                let typed_acts: Vec<u8> = typed.iter().map(|(act, _)| *act).collect();
                assert_eq!(acts, typed_acts, "{}", m.name);
                for (gesture, (_, functions)) in open.iter().zip(typed) {
                    let offered = m.gestures().unwrap().offered(*gesture).into_iter();
                    let mut bytes: Vec<u8> = offered
                        .filter(|a| actions.contains(a))
                        .map(|a| a.byte(m.old_track_bytes()))
                        .collect();
                    bytes.sort_unstable();
                    assert_eq!(bytes, *functions, "{} {gesture:?}", m.name);
                    assert!(functions.len() > 1, "{}: no way back", m.name);
                }
                gestures += 1;
            }
            Opened::Switch(_) => panic!("{}: a row of the maker's list has `Switches`", m.name),
        }
    }
    assert_eq!(noise, NOISE.len());
    let models: usize = PRESETS.iter().map(|(models, _)| models.len()).sum();
    assert_eq!(presets, models);
    assert_eq!(switches, SWITCHES.len());
    let models: usize = GESTURES.iter().map(|(models, _)| models.len()).sum();
    assert_eq!(gestures, models);
}

// The rule of 2026-12-25: each entry names the maker's app, the place in it and a pinned public reading.
#[test]
fn each_entry_names_the_makers_app_and_the_place() {
    for row in official() {
        let id = match row.what {
            Opened::Noise(_) => 0x0404,
            Opened::Equalizer(_) => 0x0406,
            Opened::Switch(_) | Opened::Switches(_) => 0x0403,
            Opened::Gestures(..) => 0x0401,
        };
        assert_eq!(row.basis.lacks(id), None, "{:06X}", row.model);
        let crate::wire::Basis::Official { app, read_in, .. } = row.basis else {
            panic!("{:06X} rests on something else", row.model);
        };
        let crate::wire::Source::Command { url, .. } = read_in else {
            panic!("{:06X} has no public reading", row.model);
        };
        assert!(url.contains("#L") && !url.contains("PN-"), "{url}");
        let realme = model(row.model).brand == dc_core::Brand::Realme;
        assert_eq!(app.starts_with("realme Link"), realme, "{url}");
        assert_eq!(url.contains("realme.json"), realme, "{url}");
    }
}

// What the maker's list does not settle: a real pair says otherwise, two readings differ, or the entry
// is about another form of the command (docs/oppo-id-audit.md, "What stays closed, and why").
#[test]
fn what_is_disputed_stays_closed() {
    // Nord Buds 2, Enco X2, realme Buds Air Pro, Buds Wireless 3 (`200005`).
    for id in [0x06_2414, 0x06_3C10, 0x20_0006, 0x20_0005] {
        let m = model(id);
        assert_ne!(m.noise, []);
        for noise in m.noise {
            assert!(write_off(m, &Request::SetNoiseControl(noise.set)).is_some());
        }
    }
    // The Enco X2 restarted when dual connection was turned on (cnnceart/FlymeEars README.md:147, c10d596); the
    // Enco Free2's, Buds Pro 2's and Buds Pro 2R's owners say that game mode does not work; 3D audio of OnePlus and OPPO goes
    // through `0422`; high-res audio drops the link; the Enco X4's owner says that gestures do not work.
    let all = Capabilities::from_reply(&[0x00, 0xFF, 0xFF]).unwrap();
    let closed = |id, request| {
        let off = write_off_on_link(model(id), &request, Some(&all));
        assert!(off.is_some(), "{id:06X} {request:?}");
    };
    let on = |feature| Request::SetFeatureSwitch(feature, true);
    closed(0x06_3C10, on(Feature::DualConnection));
    // On the Enco Free4 an owner only ever wrote the value it already had (Xocks/Enco-Free4-Control-for-macOS 0a665dc,
    // docs/Feature_Status.md L21): closed until somebody shows the change on a real pair.
    closed(0x06_8C10, on(Feature::DualConnection));
    for id in [0x06_2010, 0x06_2014, 0x06_3414] {
        closed(id, on(Feature::GameMode));
    }
    for id in [0x06_8C10, 0x06_C010, 0x06_BC10, 0x06_7414] {
        closed(id, on(Feature::SpatialAudio));
    }
    for row in official() {
        closed(row.model, on(Feature::HighRes));
        let find = write_off(model(row.model), &Request::Find(true)).is_some();
        assert_eq!(
            find,
            !FIND_WRITES.contains(&row.model),
            "no model was added"
        );
    }
    closed(
        0x06_EC10,
        Request::SetGesture {
            side: Side::Left,
            gesture: Gesture::DoubleTap,
            buttons: 0b10,
            function: 0x01,
        },
    );
    // Enco X2, realme Buds T01, T110, Air 3, Q2s, Wireless 2S and 2 Neo: no preset is offered. The Open
    // Buds and Enco Clip have a fourth one only in some copies or some versions of the app.
    for id in [
        0x06_3C10, 0x06_4412, 0x06_2812, 0x06_0812, 0x06_0C12, 0x05_0412, 0xC7_0A6D,
    ] {
        for preset in 0..=3 {
            let m = model(id);
            let listed = m.eq_presets.iter().any(|(_, p)| *p == preset);
            assert!(!listed || write_off(m, &set_eq_preset(m, preset)).is_some());
        }
    }
    for id in [0x06_5C14, 0x06_B810] {
        assert!(write_off(model(id), &set_eq_preset(model(id), 3)).is_some());
    }
}
