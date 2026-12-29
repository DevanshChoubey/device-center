//! What two separate public sources open (docs/oppo-id-audit.md, "Opened with two public sources").
//! Every byte here is typed out from the sources of its row, never from our tables: `PairFree`'s
//! copy of the maker's data (629c134, `data/oneplus/devices.json` and `realme.json`: a noise mode's
//! bit is `1 << index`, a preset's byte its `index`, a switch's byte its number, a gesture function its
//! `wire`), and the second source the row names.

use super::super::super::gestures::{Gesture, Side};
use super::super::*;
use crate::oppo::bitmap::Capabilities;
use crate::oppo::models::{OppoEqPreset, model_by_product_id};

fn model(id: u32) -> &'static OppoModel {
    model_by_product_id(id).unwrap()
}

/// A bitmap that lists gestures (bit 3), switch changes (7) and the earbuds' own 3D audio (43), and none of
/// the disputed bits (41, 47, 49): nine bytes, as the captured answers.
fn settled() -> Capabilities {
    // The status, then bits 0 to 7 (3 and 7), and bits 40 to 47 (43).
    let reply = [0x00, 0b1000_1000, 0, 0, 0, 0, 0b0000_1000, 0, 0, 0];
    Capabilities::from_reply(&reply).unwrap()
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

/// The noise control bytes after `01 01`, for each model whose noise control two sources open.
const NOISE: &[(u32, &[&[u8]])] = &[
    // Enco Free4: off 0, transparency 2, smart 7, light 6, moderate 5, strong 4, automatic 11.
    (
        0x06_8C10,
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
    // Enco Air5s: no moderate.
    (0x06_C810, &[&[0x01], &[0x04], &[0x80], &[0x40], &[0x10]]),
    // Enco Air4: noise cancelling 0, off 1, transparency 2.
    (0x06_9010, &[&[0x01], &[0x02], &[0x04]]),
];

/// The equalizer presets, with the maker's names.
const PRESETS: &[(u32, &[(u8, OppoEqPreset)])] = &[
    (0x06_3810, NATURE_BASS_VOCALS),
    (0x06_7010, NATURE_BASS_VOCALS),
    (0x06_4810, NATURE_BASS_VOCALS),
    (
        0x06_A850,
        &[
            (0, OppoEqPreset::Balanced),
            (1, OppoEqPreset::Vocal),
            (2, OppoEqPreset::BassBoost),
        ],
    ),
    (0x06_5C10, NATURE_BASS_INSPIRATION),
    (0x06_6010, NATURE_BASS_INSPIRATION),
    (
        0x06_D810,
        &[
            (0, OppoEqPreset::UltimateSound),
            (1, OppoEqPreset::Vocal),
            (2, OppoEqPreset::ThunderingBass),
        ],
    ),
    (
        0x06_1410,
        &[
            (0, OppoEqPreset::Default),
            (1, OppoEqPreset::DynaudioSimpleClear),
            (2, OppoEqPreset::DynaudioWarmSoft),
        ],
    ),
    (
        0x06_2010,
        &[
            (0, OppoEqPreset::Classic),
            (1, OppoEqPreset::DynamicBass),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::Clear),
        ],
    ),
    (
        0x06_EC10,
        &[
            (0, OppoEqPreset::DynaudioOriginal),
            (1, OppoEqPreset::CrispHighs),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::ThunderingBass),
            (7, OppoEqPreset::DynaudioHighRes),
        ],
    ),
    (0x06_C410, ULTIMATE_BASS_VOCALS),
    (
        0x06_8C10,
        &[
            (0, OppoEqPreset::UltimateSound),
            (1, OppoEqPreset::Vocal),
            (2, OppoEqPreset::ThunderingBass),
        ],
    ),
    (0x06_C810, ULTIMATE_BASS_VOCALS),
    (
        0x06_E010,
        &[
            (0, OppoEqPreset::UltimateSound),
            (2, OppoEqPreset::Vocal),
            (3, OppoEqPreset::Vibrant),
            (4, OppoEqPreset::Dynaudio),
        ],
    ),
    (0x06_5052, REALME),
    (0x06_1C12, REALME),
    (0x06_2014, &[(3, OppoEqPreset::Bold)]),
    (0x06_3414, &[(3, OppoEqPreset::Bold)]),
    (0x05_0C14, &[(2, OppoEqPreset::Bold)]),
    (0x05_1014, &[(2, OppoEqPreset::Bold)]),
    (0x06_2414, &[(2, OppoEqPreset::Bold)]),
    (0x06_2C14, &[(1, OppoEqPreset::Bold)]),
    (
        0x06_4014,
        &[(1, OppoEqPreset::Bold), (7, OppoEqPreset::Dynaudio)],
    ),
    (
        0x06_7814,
        &[(1, OppoEqPreset::Bold), (7, OppoEqPreset::Dynaudio)],
    ),
    (0x06_8010, &[(1, OppoEqPreset::Bold)]),
];

/// "Nature Balance", "Bass boost", "Clear vocals".
const NATURE_BASS_VOCALS: &[(u8, OppoEqPreset)] = &[
    (0, OppoEqPreset::Balanced),
    (1, OppoEqPreset::BassBoost),
    (2, OppoEqPreset::Vocal),
];
/// "Nature Balance", "Bass boost", "Natural Inspiration".
const NATURE_BASS_INSPIRATION: &[(u8, OppoEqPreset)] = &[
    (0, OppoEqPreset::Balanced),
    (1, OppoEqPreset::BassBoost),
    (2, OppoEqPreset::NaturalInspiration),
];
/// "Ultimate sound", "Thundering bass", "Pure vocals".
const ULTIMATE_BASS_VOCALS: &[(u8, OppoEqPreset)] = &[
    (0, OppoEqPreset::UltimateSound),
    (1, OppoEqPreset::ThunderingBass),
    (2, OppoEqPreset::Vocal),
];
/// "Nature Balance", "Bass Boost", "Clear Vocals", "Clear Bass": the four of every newer realme model,
/// which this app calls as it does on the others.
const REALME: &[(u8, OppoEqPreset)] = &[
    (0, OppoEqPreset::Balanced),
    (1, OppoEqPreset::DeepBass),
    (2, OppoEqPreset::Vocal),
    (3, OppoEqPreset::ClearBass),
];

/// The switches, by their byte.
const SWITCHED: &[(u32, &[u8])] = &[
    (0x06_2012, &[0x1A, 0x09, 0x08, 0x1D]),
    (0x06_1C12, &[0x06, 0x0B, 0x1B, 0x04, 0x09, 0x1A]),
    (0x06_3C12, &[0x09, 0x1D]),
    (0x06_5014, &[0x1D]),
    (0x06_8C10, &[0x04, 0x06]),
    (0x06_C010, &[0x04, 0x06, 0x0B, 0x11]),
    (0x06_C810, &[0x04, 0x0B, 0x11]),
    (0x06_3C10, &[0x06]),
    (0x06_0812, &[0x04, 0x0B, 0x11, 0x06]),
    (0x06_1812, &[0x06]),
    (0x06_5414, &[0x0B, 0x11]),
    (0x05_1412, &[0x11]),
    (0x06_5052, &[0x11, 0x06]),
    (0x06_7410, &[0x11]),
    (0x06_E010, &[0x11]),
    (0x20_0006, &[0x06]),
];

/// A tap or hold, by its byte, and function bytes.
type Functions = (u8, &'static [u8]);

/// The gestures: for each tap or hold (its byte) the function bytes both sources list.
const TOUCHED: &[(u32, &[Functions])] = &[
    // Enco Air: the maker's `double` 3 1 5 6 0, `triple` 3 0 17, `hold` 11 12 0; the assistant (3) is
    // never written.
    (
        0x06_1810,
        &[
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x11]),
            (0x04, &[0x00, 0x0B, 0x0C]),
        ],
    ),
    (
        0x06_3410,
        &[
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x11]),
            (0x04, &[0x00, 0x0B, 0x0C]),
        ],
    ),
    (0x06_0020, REALME_TAPS),
    (0x06_5052, REALME_TAPS),
    // Buds Air 5 Pro: `double` 1 6 3 0, `triple` 5 6 11 12 3 17 0. The other source calls 0B, 0C and
    // 11 something else, so they stay out.
    (
        0x06_1C12,
        &[(0x02, &[0x00, 0x01, 0x06]), (0x03, &[0x00, 0x05, 0x06])],
    ),
    // Enco Free4: `single` 1 0, `double` 3 1 5 6 0 17, `triple` 3 5 6 0 17.
    (
        0x06_8C10,
        &[
            (0x01, &[0x00, 0x01]),
            (0x02, &[0x00, 0x01, 0x05, 0x06]),
            (0x03, &[0x00, 0x05, 0x06]),
        ],
    ),
];

/// `double` and `triple` 1 6 5 11 12 3 0.
const REALME_TAPS: &[Functions] = &[
    (0x02, &[0x00, 0x01, 0x05, 0x06, 0x0B, 0x0C]),
    (0x03, &[0x00, 0x01, 0x05, 0x06, 0x0B, 0x0C]),
];

/// Whether the tables above have the change `request` makes on `m`: what other tests of the guard may
/// except from the rule they pin. Never read from the list of the guard.
pub(in crate::oppo) fn typed(m: &OppoModel, request: &Request) -> bool {
    let id = m.product_id;
    match request {
        Request::SetNoiseControl(set) => NOISE
            .iter()
            .any(|(model, modes)| *model == id && modes.contains(set)),
        Request::SetEqPreset(preset) | Request::SetModelEqPreset(_, preset) => PRESETS
            .iter()
            .any(|(model, all)| *model == id && all.iter().any(|(p, _)| p == preset)),
        Request::SetFeatureSwitch(feature, _) => SWITCHED
            .iter()
            .any(|(model, all)| *model == id && all.contains(&feature.id())),
        Request::SetGesture {
            gesture, function, ..
        } => TOUCHED.iter().any(|(model, all)| {
            *model == id
                && all
                    .iter()
                    .any(|(act, functions)| *act == gesture.act() && functions.contains(function))
        }),
        Request::Handshake
        | Request::RegisterNotification
        | Request::ProductId
        | Request::Version
        | Request::Battery
        | Request::NoiseControl
        | Request::FeatureSwitches(_)
        | Request::EqPreset
        | Request::BassLevel
        | Request::Gestures
        | Request::CustomEqList
        | Request::Hosts
        | Request::Find(_)
        | Request::BassTones
        | Request::SetBass { .. } => false,
    }
}

/// Sent on a link that settles every gate, with exactly these bytes.
fn goes_out(m: &OppoModel, request: &Request, command: u16, payload: &[u8]) {
    assert_eq!(
        write_off_on_link(m, request, Some(&settled())),
        None,
        "{} {request:?}",
        m.name
    );
    assert_eq!(
        request.encode(1),
        Ok(frame(command, payload)),
        "{} {request:?}",
        m.name
    );
}

#[test]
fn what_two_sources_open_goes_out_with_their_bytes() {
    for (id, modes) in NOISE {
        let m = model(*id);
        assert_eq!(m.noise.len(), modes.len(), "{}", m.name);
        for bytes in *modes {
            let mut payload = vec![0x01, 0x01];
            payload.extend_from_slice(bytes);
            goes_out(m, &Request::SetNoiseControl(bytes), 0x0404, &payload);
        }
    }
    for (id, presets) in PRESETS {
        let m = model(*id);
        for (preset, name) in *presets {
            assert_eq!(m.preset_of(*preset), *name, "{}", m.name);
            goes_out(m, &set_eq_preset(m, *preset), 0x0406, &[*preset]);
        }
    }
    for (id, switches) in SWITCHED {
        let m = model(*id);
        for switch in *switches {
            let feature = Feature::from_id(*switch).unwrap();
            assert!(m.has(feature), "{} {feature:?}", m.name);
            for (on, byte) in [(true, 0x01), (false, 0x00)] {
                let request = Request::SetFeatureSwitch(feature, on);
                goes_out(m, &request, 0x0403, &[*switch, byte]);
            }
        }
    }
    for (id, gestures) in TOUCHED {
        let m = model(*id);
        for (act, functions) in *gestures {
            let gesture = Gesture::ALL.into_iter().find(|g| g.act() == *act).unwrap();
            let row = m.gestures().unwrap();
            for function in *functions {
                let offered = row.offered(gesture);
                assert!(offered.iter().any(|a| a.byte(false) == *function));
                for (side, dev) in [(Side::Left, 0x01), (Side::Right, 0x02)] {
                    let request = Request::SetGesture {
                        side,
                        gesture,
                        buttons: 0b10,
                        function: *function,
                    };
                    goes_out(m, &request, 0x0401, &[1, dev, 0x01, *act, *function]);
                }
            }
        }
    }
}

// The list has the rows of the tables above and nothing else.
#[test]
fn the_list_has_what_was_checked_and_no_more() {
    for row in TWO_SOURCES {
        let m = model(row.model);
        assert_eq!(m.product_id, row.model, "a row's own id");
        match row.what {
            Opened::Noise(modes) => {
                let (_, bytes) = NOISE.iter().find(|(id, _)| *id == row.model).unwrap();
                let sets: Vec<&[u8]> = modes.iter().map(|n| m.noise_of(*n).unwrap().set).collect();
                assert_eq!(sets.len(), bytes.len(), "{}", m.name);
                assert!(sets.iter().all(|s| bytes.contains(s)), "{}", m.name);
            }
            Opened::Equalizer(ids) => {
                let (_, presets) = PRESETS.iter().find(|(id, _)| *id == row.model).unwrap();
                let typed: Vec<u8> = presets.iter().map(|(id, _)| *id).collect();
                assert_eq!(ids, typed, "{}", m.name);
            }
            Opened::Switch(feature) => {
                let (_, ids) = SWITCHED.iter().find(|(id, _)| *id == row.model).unwrap();
                assert!(ids.contains(&feature.id()), "{} {feature:?}", m.name);
            }
            Opened::Switches(_) => panic!("{}: a row has one `Switch`", m.name),
            Opened::Gestures(gestures, actions) => {
                let (_, typed) = TOUCHED.iter().find(|(id, _)| *id == row.model).unwrap();
                let acts: Vec<u8> = gestures.iter().map(|g| g.act()).collect();
                let typed_acts: Vec<u8> = typed.iter().map(|(act, _)| *act).collect();
                assert_eq!(acts, typed_acts, "{}", m.name);
                for (act, functions) in *typed {
                    let gesture = Gesture::ALL.into_iter().find(|g| g.act() == *act).unwrap();
                    let mut open: Vec<u8> = m
                        .gestures()
                        .unwrap()
                        .offered(gesture)
                        .into_iter()
                        .filter(|a| actions.contains(a))
                        .map(|a| a.byte(false))
                        .collect();
                    open.sort_unstable();
                    assert_eq!(open, *functions, "{} {act}", m.name);
                }
            }
        }
    }
    let count = |what: fn(&Opened) -> bool| TWO_SOURCES.iter().filter(|r| what(&r.what)).count();
    assert_eq!(count(|w| matches!(w, Opened::Noise(_))), NOISE.len());
    assert_eq!(count(|w| matches!(w, Opened::Equalizer(_))), PRESETS.len());
    let switches: usize = SWITCHED.iter().map(|(_, ids)| ids.len()).sum();
    assert_eq!(count(|w| matches!(w, Opened::Switch(_))), switches);
    assert_eq!(count(|w| matches!(w, Opened::Gestures(..))), TOUCHED.len());
}

// The rule itself: two sources, both public and pinned, of two projects, one of them the maker's data
// and the other not; two copies of the maker's data are one source. Or the maker's data alone, which is enough.
#[test]
fn each_row_has_two_separate_public_sources_or_the_makers_data() {
    let project = |url: &str| {
        let path = url.strip_prefix("https://github.com/").unwrap().to_owned();
        let (project, rest) = path.split_once("/blob/").unwrap();
        let (commit, file) = rest.split_once('/').unwrap();
        assert!(commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(file.contains("#L"), "{url}");
        project.to_owned()
    };
    for row in TWO_SOURCES {
        assert_eq!(row.first.kind, Evidence::MakersData, "{}", row.first.url);
        let mut sources = vec![row.first];
        match row.second {
            Second::Public(second) => {
                assert_ne!(project(row.first.url), project(second.url));
                assert_ne!(second.kind, Evidence::MakersData, "{}", second.url);
                sources.push(second);
            }
            // The maker's data alone: `PairFree`'s reading names the apps and the places (H2: official).
            Second::TriedElsewhere => {
                assert!(row.first.url.contains("/PairFree/blob/"));
                assert!(!row.untried());
            }
        }
        for source in sources {
            assert!(!source.url.contains("PN-") && !source.url.contains("private"));
        }
    }
}

// Only Gadgetbridge's lists of gestures: no owner says a change was made there.
#[test]
fn what_nobody_is_known_to_have_tried_is_marked() {
    let mut found: Vec<u32> = TWO_SOURCES
        .iter()
        .filter(|r| r.untried())
        .map(|r| r.model)
        .collect();
    found.sort_unstable();
    assert_eq!(found, [0x06_0020, 0x06_1810, 0x06_3410]);
    let tap = Request::SetGesture {
        side: Side::Left,
        gesture: Gesture::DoubleTap,
        buttons: 0b10,
        function: 0x01,
    };
    assert!(untried(model(0x06_1810), &tap));
    assert!(!untried(model(0x06_8C10), &tap));
    assert!(!untried(model(0x06_5414), &tap));
}

// What stays closed beside an opened setting: one source, sources that disagree, or known harm.
#[test]
fn the_rest_of_these_models_stays_closed() {
    let closed = |id, request: &Request| {
        let m = model(id);
        assert!(
            write_off_on_link(m, request, Some(&settled())).is_some(),
            "{} {request:?}",
            m.name
        );
    };
    let on = |f| Request::SetFeatureSwitch(f, true);
    // Turning dual connection on restarted a real Enco X2 (cnnceart/FlymeEars README.md:147, c10d596).
    closed(0x06_3C10, &on(Feature::DualConnection));
    // On the Enco Free4 only the value it already had was written (Xocks/Enco-Free4-Control-for-macOS
    // docs/Feature_Status.md:21, 0a665dc).
    closed(0x06_8C10, &on(Feature::DualConnection));
    // 3D audio dropped the link of a real Enco Free4 Dynaudio (biu-ykxl/oppo-enco-controller
    // docs/VERIFIED.md:83, 4cfd976), and goes another way on the Air5s and Clip2.
    for id in [0x06_8C10, 0x06_C010, 0x06_C810, 0x06_E010] {
        closed(id, &on(Feature::SpatialAudio));
    }
    // Two sources disagree about the bytes: off and noise cancelling of the Enco Buds3 Pro+, and the
    // kind byte of the Buds Air Pro (01 or 02). What an Enco X2 reports after `04` is not on record, and a real
    // Enco X3 took it for its other transparency (JonathanChan-geek/EncoX3-Mac
    // docs/evidence/2026-09-23-anc-verified.md:10, 1aec5e6).
    for id in [0x06_A010, 0x20_0006, 0x06_2414, 0x06_3C10] {
        for noise in model(id).noise {
            closed(id, &Request::SetNoiseControl(noise.set));
        }
    }
    // High-res audio stays closed everywhere, and no earbuds were added to those that ring.
    for row in TWO_SOURCES {
        closed(row.model, &on(Feature::HighRes));
    }
    for id in [0x06_5052, 0x06_8C10, 0x06_C010, 0x06_0812, 0x05_1412] {
        closed(id, &Request::Find(true));
    }
}

// Without the link's word an opened change that needs it is not sent: gestures (bit 3), the hearing
// profile and dual connection (bit 7), game mode (bits 41 and 49).
#[test]
fn an_opened_change_still_needs_what_the_link_says() {
    let tap = Request::SetGesture {
        side: Side::Left,
        gesture: Gesture::DoubleTap,
        buttons: 0b10,
        function: 0x01,
    };
    let on = |f| Request::SetFeatureSwitch(f, true);
    let nothing = Capabilities::from_reply(&[0; 10]).unwrap();
    for (id, request) in [
        (0x06_1810, tap),
        (0x06_C010, on(Feature::HearingProfile)),
        (0x06_C010, on(Feature::DualConnection)),
        (0x06_C010, on(Feature::GameMode)),
    ] {
        let m = model(id);
        assert!(write_off_on_link(m, &request, None).is_some());
        assert!(write_off_on_link(m, &request, Some(&nothing)).is_some());
    }
    let mut disputed = [0_u8; 10];
    disputed[1] = 0b1000_0000;
    disputed[6] = 0b0000_0010;
    let disputed = Capabilities::from_reply(&disputed).unwrap();
    assert_eq!(
        write_off_on_link(model(0x06_C010), &on(Feature::GameMode), Some(&disputed)),
        Some(CAPS_DISPUTED)
    );
}
