//! Tests of the Nothing wire guard: the lists, and that both encode paths obey them.

use std::collections::BTreeSet;

use super::*;
use crate::nothing::custom_eq::{Bands, Curve};
use crate::nothing::frame::{FrameError, encode};
use crate::nothing::gesture::accepted;
use crate::nothing::gesture::{Action, Control, Gesture, GestureWrite, Press};
use crate::nothing::models::{NOTHING_MODELS, model_by_id};

mod makers_list;

/// One of each request, with both equalizer kinds.
const EVERY_REQUEST: [Request; 30] = [
    Request::PowerOff,
    Request::SetPowerOff {
        standby: false,
        minutes: 30,
    },
    Request::Protocol,
    Request::ProtocolSet,
    Request::Model,
    Request::Battery,
    Request::Firmware,
    Request::Anc,
    Request::PersonalizedAnc,
    Request::Eq {
        listening_mode: false,
    },
    Request::Eq {
        listening_mode: true,
    },
    Request::Bass,
    Request::Latency,
    Request::InEar,
    Request::Spatial,
    Request::Dual,
    Request::SetAnc(5),
    Request::SetPersonalizedAnc(true),
    Request::SetEq {
        listening_mode: false,
        raw: 1,
    },
    Request::SetEq {
        listening_mode: true,
        raw: 1,
    },
    Request::SetBass { on: true, level: 1 },
    Request::SetLatency(true),
    Request::SetInEar(true),
    Request::SetSpatial(true),
    Request::SetDual(true),
    Request::CustomEq,
    Request::Gestures,
    Request::PairedDevices,
    Request::SetCustomEq {
        curve: Curve {
            bass: 1,
            mid: 0,
            treble: 0,
        },
        bands: Bands::BudsPro2,
    },
    Request::SetGesture(GestureWrite::Changed(Gesture {
        control: Control::Left,
        press: Press::Double,
        action: Action::Next,
    })),
];

// Rule H2: every id we send has a second source besides BudsLink that gives the same id, at a
// pinned file and line, with the date it was read.
#[test]
fn every_sent_id_has_a_second_source_that_agrees() {
    for s in SENT_IDS {
        let label = format!("{:#06x} {}", s.id, s.budslink);
        assert!(!s.budslink.is_empty(), "{label}");
        assert!(
            s.second.agrees_id(s.id),
            "{label}: {} gives another id",
            s.second.label()
        );
        if let Source::Command {
            name, url, date, ..
        } = s.second
        {
            assert!(!name.is_empty(), "{label}");
            assert!(
                url.starts_with("https://") && url.contains("/blob/") && url.contains("#L"),
                "{label}: {url} is not a pinned file with a line anchor"
            );
            assert!(!url.contains("BudsLink"), "{label}: not a second source");
            // The five ids of the equalizer curve, the gestures and the paired devices were
            // looked up later than the rest.
            let later = [0xC018, 0xC028, 0xC044, 0xF003, 0xF041].contains(&s.id);
            let read = if later { "2026-12-21" } else { "2026-12-05" };
            // The timed power off was opened later still.
            let read = if [0xC011, 0xF00B].contains(&s.id) {
                "2027-01-02"
            } else {
                read
            };
            assert_eq!(date, read, "{label}");
        }
    }
}

#[test]
fn a_source_for_another_id_or_protocol_does_not_agree() {
    let source = Source::Command {
        name: "x",
        id: 0xC007,
        url: "",
        date: "",
    };
    assert!(source.agrees_id(0xC007));
    assert!(!source.agrees_id(0xC008));
    assert!(!source.agrees(0x07, None));
    let galaxy = Source::GalaxyBudsClient {
        name: "x",
        value: 0x61,
    };
    assert!(!galaxy.agrees_id(0x61));
}

// The allowlist is exactly what the port can build: nothing more, nothing less.
#[test]
fn the_allowlist_is_exactly_the_requests_we_build() {
    let built: BTreeSet<u16> = EVERY_REQUEST.iter().map(Request::kind).collect();
    let listed: BTreeSet<u16> = SENT_IDS.iter().map(|s| s.id).collect();
    assert_eq!(built, listed);
    assert_eq!(listed.len(), SENT_IDS.len(), "a duplicate row");
}

// derived-doc: LikelyLucid/nothing-headphone-cli `commands.py` L125, L153-156, L196, L210-273,
// commit e72aa20 (vendor names), read 2026-12-05.
#[test]
fn dangerous_commands_are_never_encoded() {
    let dangerous = [
        0xF002, // find device
        0xF03D, // restore factory settings
        0xF044, 0xF045, 0xF046, // firmware update notices
        0xF066, // delete a paired device
        0xF801, 0xF851, 0xF853, 0xF856, // firmware update
        0xFC01, 0xFC07, 0xFC30, 0xFC56, // test mode, curve, delete recordings
    ];
    for id in dangerous {
        assert!(
            matches!(
                encode(id, 1, &[]),
                Err(FrameError::Refused(Refusal::NeverSent { .. }))
            ),
            "{id:#06x}"
        );
    }
}

// Fails closed: of all 65,536 ids only the listed ones encode, and none is on both lists.
#[test]
fn every_other_id_is_refused() {
    for id in 0..=u16::MAX {
        let sent = SENT_IDS.iter().any(|s| s.id == id);
        assert_eq!(encode(id, 1, &[]).is_ok(), sent, "{id:#06x}");
    }
    assert_eq!(check(0xC006), Err(Refusal::NotListed { id: 0xC006 }));
}

#[test]
fn the_per_model_lists_are_sound() {
    let mut seen = BTreeSet::new();
    for o in OFF_ON_MODEL {
        assert!(model_by_id(o.model).is_some(), "{o:?}: no such model");
        assert!(!o.others.is_empty() && !o.reason.is_empty(), "{o:?}");
        assert!(
            seen.insert((o.model, format!("{:?}", o.feature))),
            "duplicate {o:?}"
        );
    }
    for o in OFF_PRESETS {
        for id in o.models {
            let model = model_by_id(*id).unwrap();
            for preset in o.presets {
                assert!(model.eq.raw(*preset).is_some(), "{id:#06x} {preset:?}");
            }
        }
        assert!(!o.others.is_empty() && !o.reason.is_empty(), "{o:?}");
    }
    for w in WRITES_OFF {
        assert!(model_by_id(w.model).is_some(), "{w:?}: no such model");
        assert!(SENT_IDS.iter().any(|s| s.id == w.id), "{w:?}");
        assert!(!w.others.is_empty() && !w.reason.is_empty(), "{w:?}");
    }
    for w in WRITES_BY_MODEL {
        assert!(SENT_IDS.iter().any(|s| s.id == w.id), "{w:?}");
        assert!(
            w.models.iter().all(|id| model_by_id(*id).is_some()),
            "{w:?}"
        );
        assert!(!w.others.is_empty() && !w.reason.is_empty(), "{w:?}");
    }
}

// Every request, on every model: refused exactly where its feature, its write or its preset is
// turned off.
#[test]
fn a_feature_turned_off_on_a_model_is_refused_there_only() {
    for model in &NOTHING_MODELS {
        for request in EVERY_REQUEST {
            let preset = if let Request::SetEq { raw, .. } = request {
                model.eq.mode(raw)
            } else {
                None
            };
            let expected = feature(request)
                .and_then(|f| off(model, f))
                .or_else(|| write_off(model, request.kind()))
                .or_else(|| preset.and_then(|p| preset_off(model, p)))
                .or_else(|| value_off(model, request));
            match request.frame(Some(model), 1) {
                Ok(_) => assert_eq!(expected, None, "{} {request:?}", model.name),
                Err(FrameError::Refused(Refusal::Disabled { reason })) => {
                    assert_eq!(expected, Some(reason), "{} {request:?}", model.name);
                }
                Err(other) => panic!("{} {request:?}: {other}", model.name),
            }
        }
    }
}

// derived-doc: the rows of docs/nothing-id-audit.md a wrong byte is most likely on (Gadgetbridge
// `CmfBuds2aCoordinator` and `NothingAudioMode` at e5507037 against BudsLink `CMFBuds2A.js`).
#[test]
fn disputed_bytes_never_leave() {
    let buds_2a = model_by_id(0xB185).unwrap();
    for raw in [2, 3, 4] {
        assert!(Request::SetAnc(raw).frame(Some(buds_2a), 1).is_err());
    }
    let headphone_a = model_by_id(0xB186).unwrap();
    let bass = Request::SetBass { on: true, level: 1 };
    assert!(bass.frame(Some(headphone_a), 1).is_err());
    // The same commands are fine where the sources agree.
    let ear = model_by_id(0xB171).unwrap();
    assert!(Request::SetAnc(4).frame(Some(ear), 1).is_ok());
    assert!(bass.frame(Some(ear), 1).is_ok());
}

// derived-doc: 06 on a CMF Buds Neo is the custom preset in BudsLink and Immersion Boost on a real pair (kbmod/earlink, 2748530);
// 00 is Dirac in BudsLink alone. On the CMF Buds Pro 2 (B172) a capture has 00 (arslanovngc/nada `VERIFIED.md` L49, 415eb84).
// The B179 and B187 were refused 00 until 2026-12-25 (`OFF_PRESETS`).
#[test]
fn a_disputed_preset_is_refused_there_only() {
    let set = |raw| Request::SetEq {
        listening_mode: true,
        raw,
    };
    assert!(matches!(
        set(0).frame(model_by_id(0xB193), 1),
        Err(FrameError::Refused(Refusal::Disabled { .. }))
    ));
    assert!(set(1).frame(model_by_id(0xB193), 1).is_ok());
    for id in [0xB168, 0xB172, 0xB179, 0xB187] {
        assert_eq!(
            set(0).frame(model_by_id(id), 9).unwrap(),
            encode(0xF01D, 9, &[0, 0]).unwrap(),
            "{id:04X}"
        );
    }
}

// provenance: observed: the frames the vendor app sent (Omega-Destroyer/PairFree 629c1344 `data/nothing/emulator_vectors.json`
// L36-L58): More bass, more treble, voice, with its sequence numbers.
#[test]
fn a_preset_is_the_frame_the_vendor_app_sent() {
    use crate::nothing::models::EqPreset;
    for (preset, seq, frame) in [
        (EqPreset::MoreBass, 4, "55 60 01 10 f0 02 00 04 03 00 37 58"),
        (
            EqPreset::MoreTreble,
            5,
            "55 60 01 10 f0 02 00 05 02 00 67 08",
        ),
        (EqPreset::Voice, 6, "55 60 01 10 f0 02 00 06 01 00 97 f8"),
    ] {
        for id in [
            0xB155, 0xB157, 0xB162, 0xB163, 0xB164, 0xB171, 0xB173, 0xB174, 0xB181, 0xB183, 0xB186,
            0xB198,
        ] {
            let model = model_by_id(id).unwrap();
            let request = Request::SetEq {
                listening_mode: false,
                raw: model.eq.raw(preset).unwrap(),
            };
            assert_eq!(
                request.frame(Some(model), seq).unwrap(),
                hex(frame),
                "{id:04X}"
            );
        }
    }
}

// provenance: derived-doc: two bytes, the second head tracking: DaanHessen/earctl `src/types.rs` L186-L192, `src/models.rs` L95-L100
// (e31159c7, heard on a B173); ezvk/nadamas `README.md` L93 (4b3b3d95, a B190); lucaciuc/NothingX `PROTOCOL.md` L93-L98 (95fddeca,
// the vendor app). One byte on a B184: chukfinley/nada `docs/PROTOCOL.md` L103-109 (4e7b1a7).
#[test]
fn spatial_audio_is_two_bytes_except_on_a_buds_2_plus_and_one_buds_pro_2() {
    for model in &NOTHING_MODELS {
        let sent = [true, false].map(|on| Request::SetSpatial(on).frame(Some(model), 9));
        let want: Option<[&[u8]; 2]> = match model.id {
            0xB173 | 0xB179 | 0xB190 => Some([&[1, 0], &[0, 0]]),
            // B187: ezvk/nadamas `features.py` L64-L80 (4b3b3d95) and BudsLink.
            0xB184 | 0xB187 => Some([&[1], &[0]]),
            _ => None,
        };
        // A model without it is refused by the session, which looks at the table first.
        if !model.caps.spatial_audio {
            continue;
        }
        match (sent, want) {
            ([Ok(on), Ok(off)], Some([a, b])) => {
                assert_eq!(on, encode(0xF052, 9, a).unwrap(), "{}", model.name);
                assert_eq!(off, encode(0xF052, 9, b).unwrap(), "{}", model.name);
            }
            ([Err(_), Err(_)], None) => {}
            other => panic!("{} {:04X}: {other:?}", model.name, model.id),
        }
    }
}

// derived-doc: the two-byte form of these writes is seen on the Ear (2) (B155,
// Zyrecx/noctalia-plugins `PROTOCOL.md` L168, L242, 3018710) and the Nothing Ear (B171,
// SebastienDuruz/nothing-ear-linux `switches.rs` L67-69, `equalizer.rs`, 613c0c4). A Headphone (1)
// (B170) takes one byte (marc-alexis-com/nothing-toolbox `PROTOCOL.md` L115, L121, eaa27f1), and
// gets one (`a_headphone_1_gets_one_byte`). So do the Ear (3), the CMF Headphone Pro, the CMF Buds 2
// and the CMF Buds 2 Plus (`captured_low_latency_is_one_byte`).
#[test]
fn a_write_with_a_disputed_layout_goes_only_where_it_is_checked() {
    let eq = Request::SetEq {
        listening_mode: false,
        raw: 0,
    };
    let checked: [(Request, &[u16]); 2] = [
        (
            eq,
            &[
                0xB155, 0xB157, 0xB162, 0xB163, 0xB164, 0xB170, 0xB171, 0xB173, 0xB174, 0xB181,
                0xB183, 0xB186, 0xB198,
            ],
        ),
        (
            Request::SetLatency(true),
            &[
                0xB155, 0xB157, 0xB162, 0xB163, 0xB164, 0xB168, 0xB170, 0xB171, 0xB172, 0xB173,
                0xB174, 0xB175, 0xB179, 0xB181, 0xB183, 0xB184, 0xB185, 0xB186, 0xB187, 0xB190,
                0xB193, 0xB198,
            ],
        ),
    ];
    for (write, models) in checked {
        for model in &NOTHING_MODELS {
            assert_eq!(
                write.frame(Some(model), 1).is_ok(),
                models.contains(&model.id),
                "{} {write:?}",
                model.name
            );
        }
    }
    // Reading is not affected.
    let headphone_1 = model_by_id(0xB170);
    assert!(Request::Latency.frame(headphone_1, 1).is_ok());
}

// Before the model is known only the requests every model answers alike go out.
#[test]
fn an_unknown_model_gets_only_the_common_requests() {
    for request in EVERY_REQUEST {
        let common = feature(request).is_none();
        assert_eq!(request.frame(None, 1).is_ok(), common, "{request:?}");
    }
}

// provenance: derived-doc: `F010 [p]` and `F040 [s]`, `1` on and `2` off, confirmed on a Headphone
// (1): marc-alexis-com/nothing-toolbox `docs/PROTOCOL.md` L115, L121, commit eaa27f1. The frame
// around them is `encode`'s, pinned elsewhere.
#[test]
fn a_headphone_1_gets_one_byte() {
    let eq = Request::SetEq {
        listening_mode: false,
        raw: 2,
    };
    for (request, id, payload) in [
        (eq, 0xF010, 2),
        (Request::SetLatency(true), 0xF040, 1),
        (Request::SetLatency(false), 0xF040, 2),
    ] {
        assert_eq!(
            request.frame(model_by_id(0xB170), 9).unwrap(),
            encode(id, 9, &[payload]).unwrap(),
            "{request:?}"
        );
        // Two bytes everywhere else, as before.
        assert_eq!(
            request.frame(model_by_id(0xB155), 9).unwrap(),
            encode(id, 9, &[payload, 0]).unwrap(),
            "{request:?}"
        );
    }
}

/// `text` as bytes.
fn hex(text: &str) -> Vec<u8> {
    text.split(' ')
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

// provenance: observed, by others: ncr/omarchy-headphones `docs/captures` (commit a342576, read
// 2026-12-21), each set and read back on a real device: `nothing-ear-3.txt` L84, L91 (B173, firmware
// 1.0.1.68), `nothing-headphone-pro.txt` L75, L81 (B175), `nothing-cmf-buds-2.txt` L68, L75 (B179).
// The B174: the vendor app itself (Omega-Destroyer/PairFree `data/nothing/reports/B174_1.0.1.28.txt` L140-142, commit 629c1344).
// The B184 takes the same (lucaciuc/NothingX `PROTOCOL.md` L106-108, commit 95fddec), and the B190 (ezvk/nadamas
// `features.py` L134-145, commit 4b3b3d95).
#[test]
fn captured_low_latency_is_one_byte() {
    // And since 2026-12-25 the models at `RESTS_ON`, which the app itself sends one byte.
    for id in [
        0xB157, 0xB163, 0xB164, 0xB172, 0xB173, 0xB174, 0xB175, 0xB179, 0xB183, 0xB184, 0xB186,
        0xB187, 0xB189, 0xB190, 0xB192, 0xB198,
    ] {
        for (on, frame) in [
            (true, "55 60 01 40 f0 01 00 01 01 50 32"),
            (false, "55 60 01 40 f0 01 00 01 02 10 33"),
        ] {
            assert_eq!(
                Request::SetLatency(on).frame(model_by_id(id), 1).unwrap(),
                hex(frame),
                "{id:#06x} {on}"
            );
        }
    }
}

// provenance: derived-doc: `F00F [01 01 00]`, `[01 05 00]` and `[01 07 00]` written to a real CMF
// Buds 2a and read back (abhinavbahadursingh/cmfBuds2 `CLAUDE.md` L91-92, commit 9772e36). The frame
// is from an independent script.
#[test]
fn buds_2a_noise_control_is_sent_as_its_gesture_reports_it() {
    let buds_2a = model_by_id(0xB185);
    assert_eq!(
        Request::SetAnc(1).frame(buds_2a, 9).unwrap(),
        hex("55 60 01 0f f0 03 00 09 01 01 00 fb b7")
    );
    for raw in [5, 7] {
        assert!(Request::SetAnc(raw).frame(buds_2a, 9).is_ok(), "{raw}");
    }
}

// The sources disagree on the levels of a CMF Buds Neo (`WRITES_OFF`): no level is sent,
// nor "off", which carries one. It is still read, and other models are not affected.
#[test]
fn disputed_bass_levels_are_read_and_never_sent() {
    let neo = model_by_id(0xB193).unwrap();
    for (on, level) in [(true, 1), (true, 5), (false, 0)] {
        assert!(matches!(
            Request::SetBass { on, level }.frame(Some(neo), 1),
            Err(FrameError::Refused(Refusal::Disabled { reason })) if reason.contains("Device Center only shows it")
        ));
    }
    assert!(Request::Bass.frame(Some(neo), 1).is_ok());
    assert!(read_only(neo, Feature::Bass).is_some());
    assert_eq!(off(neo, Feature::Bass), None);
    assert_eq!(read_only(model_by_id(0xB172).unwrap(), Feature::Bass), None);
    for model in &NOTHING_MODELS {
        assert_eq!(
            bass_level_disputed(model),
            model.id == 0xB193,
            "{}",
            model.name
        );
    }
}

// provenance: derived-doc: a CMF Headphone Pro takes its presets through `F01D`, and `F010` does
// nothing on it (Zyrecx/noctalia-plugins `PROTOCOL.md` L377-384, L408, commit 3018710).
#[test]
fn a_headphone_pro_takes_its_presets_through_the_listening_mode() {
    let set = |listening_mode| Request::SetEq {
        listening_mode,
        raw: 3,
    };
    let pro = model_by_id(0xB175);
    assert_eq!(
        set(true).frame(pro, 9).unwrap(),
        encode(0xF01D, 9, &[3, 0]).unwrap()
    );
    assert!(set(false).frame(pro, 9).is_err());
}

// provenance: derived-doc, each tried on a real pair: abhinavbahadursingh/cmfBuds2 `FrameTest.kt` L20 (commit 9772e36): the frame of
// level 3; its `Payloads.kt` L217-221: the two bytes of low latency.
#[test]
fn a_buds_2a_gets_twice_the_level_and_two_bytes_of_low_latency() {
    let buds_2a = model_by_id(0xB185);
    assert_eq!(
        Request::SetBass { on: true, level: 3 }
            .frame(buds_2a, 1)
            .unwrap(),
        hex("55 60 01 51 f0 02 00 01 01 06 f7 3f")
    );
    let off = Request::SetLatency(false).frame(buds_2a, 9).unwrap();
    assert_eq!(off, encode(0xF040, 9, &[2, 0]).unwrap());
}

// derived-doc: the vendor's list for each model in Omega-Destroyer/PairFree `data/nothing/devices.json` (commit 629c1344); real pairs
// in kbmod/earlink (2748530) and YTArmen/cmf-buds-linux (1e4dc03).
#[test]
fn the_noise_modes_of_a_neo_and_of_the_first_cmf_buds() {
    for (id, taken) in [
        (0xB193, &[1, 2, 3, 4, 5, 7][..]),
        // The three that a real pair (YTArmen/cmf-buds-linux `README.md` L134) and the vendor's list both have. The real pair
        // takes 2 and 3 too, which the vendor does not list.
        (0xB168, &[1, 5, 7]),
        (0xB185, &[1, 5, 7]),
    ] {
        for raw in 0..=u8::MAX {
            let sent = Request::SetAnc(raw).frame(model_by_id(id), 1);
            assert_eq!(sent.is_ok(), taken.contains(&raw), "{id:04X} {raw}");
        }
    }
    let preset = |raw| {
        Request::SetEq {
            listening_mode: true,
            raw,
        }
        .frame(model_by_id(0xB193), 1)
    };
    let sent: Vec<u8> = (0..=6).filter(|p| preset(*p).is_ok()).collect();
    assert_eq!(sent, [1, 2, 3, 4, 5]);
    assert!(Request::SetDual(true).frame(model_by_id(0xB193), 1).is_ok());
    assert!(
        Request::SetSpatial(true)
            .frame(model_by_id(0xB193), 1)
            .is_err()
    );
}

// The new readings go only to the models a source read them on; in particular not to a Nothing Ear
// (B171), whose recorded connection holds no such request.
#[test]
fn an_unchecked_reading_is_asked_only_where_it_is_checked() {
    let checked: [(Request, &[u16]); 3] = [
        (
            Request::CustomEq,
            &[
                0xB155, 0xB170, 0xB172, 0xB173, 0xB175, 0xB183, 0xB184, 0xB185, 0xB186, 0xB187,
                0xB198,
            ],
        ),
        (
            Request::Gestures,
            &[
                0xB155, 0xB157, 0xB162, 0xB163, 0xB168, 0xB170, 0xB172, 0xB173, 0xB174, 0xB175,
                0xB179, 0xB181, 0xB183, 0xB184, 0xB185, 0xB186, 0xB187, 0xB193, 0xB198,
            ],
        ),
        (Request::PairedDevices, &[0xB170, 0xB172]),
    ];
    for (read, models) in checked {
        for model in &NOTHING_MODELS {
            assert_eq!(
                read.frame(Some(model), 1).is_ok(),
                models.contains(&model.id),
                "{} {read:?}",
                model.name
            );
        }
    }
}

// A model that came after upstream's list takes only the writes with a row of their own.
#[test]
fn a_newer_model_takes_only_the_writes_with_a_source() {
    for model in &EXTRA_MODELS {
        for request in EVERY_REQUEST {
            if request.frame(Some(model), 1).is_err() || !SETS.contains(&request.kind()) {
                continue;
            }
            assert!(rests(model, request.kind()), "{} {request:?}", model.name);
        }
    }
    for id in SETS {
        let clip = model_by_id(0xB189).unwrap();
        assert_eq!(write_off(clip, id).is_none(), rests(clip, id), "{id:#06x}");
    }
}

// Rule H2 of 2026-12-25: one official source, two separate ones, or a run on a real device. An entry with neither fails.
#[test]
fn what_is_opened_by_its_source_has_one() {
    let mut seen = BTreeSet::new();
    for r in RESTS_ON {
        let label = format!("{:04X} {:#06x}", r.model, r.id);
        assert!(model_by_id(r.model).is_some(), "{label}");
        assert!(SETS.contains(&r.id), "{label}");
        assert_eq!(r.on.lacks(r.id), None, "{label}");
        assert!(seen.insert((r.model, r.id)), "{label}: twice");
        // It does open the write, so a row never stands beside a list that keeps it closed.
        let feature = EVERY_REQUEST
            .into_iter()
            .find(|q| q.kind() == r.id)
            .and_then(feature)
            .unwrap();
        let model = model_by_id(r.model).unwrap();
        assert_eq!(off(model, feature), None, "{label}");
        assert_eq!(write_off(model, r.id), None, "{label}");
    }
}

// Every official row against the maker's list itself: the model's row names the setting, and has the numbers we send.
#[test]
fn every_official_row_is_on_the_makers_list() {
    for r in RESTS_ON {
        // H2: what one real one took is not enough for a change by itself.
        assert!(
            !matches!(r.on, Basis::Seen(_)),
            "{:04X} {:#06x}",
            r.model,
            r.id
        );
        let Basis::Official { .. } = r.on else {
            continue;
        };
        let row = makers_list::LIST.iter().find(|l| l.id == r.model).unwrap();
        let label = format!("{:04X} {:#06x}", r.model, r.id);
        match r.id {
            kind::LATENCY_SET => assert!(row.low_latency, "{label}"),
            kind::IN_EAR_SET => assert!(row.ear_detection, "{label}"),
            kind::DUAL_SET => assert!(row.dual && !row.dual_restarts, "{label}"),
            kind::LISTENING_MODE_SET => assert!(row.dirac_opteo, "{label}"),
            kind::EQ_SET => assert!(!row.dirac_opteo, "{label}"),
            kind::BASS_SET => assert!(row.bass, "{label}"),
            kind::CUSTOM_EQ_SET => {
                let want = match Bands::of(r.model).unwrap() {
                    Bands::Ear2 => (70, 340_000),
                    Bands::Buds2a => (70, 690_000),
                    Bands::HeadphoneA => (70, 350_000),
                    Bands::BudsPro2 => (66, 350_000),
                };
                assert_eq!(row.curve, want, "{label}");
            }
            // The rows of `accepted` and the modes: the next test, and `NC_LEVELS`.
            kind::GESTURES_SET => assert!(!row.controls.is_empty(), "{label}"),
            kind::ANC_SET => assert_eq!(r.model, 0xB192, "{label}"),
            // Two other rows name it, and the reading of the app says that only this model has it: those stay closed.
            kind::POWER_OFF_SET => assert!(row.power_off && r.model == 0xB175, "{label}"),
            other => panic!("no column for {other:#06x}"),
        }
    }
}

// Each press of a model opened by the maker's list takes the list's operations, without those of a Nothing phone, "answer" (a press in a
// call), and the camera; its one noise entry is four actions (lucaciuc/NothingX 95fddeca `PROTOCOL.md` L130-L135).
#[test]
fn the_presses_take_what_the_makers_list_has() {
    let every = |device, button| match (device, button) {
        (2, 1) => vec![Control::Left, Control::Right],
        (4, 1) => vec![Control::CaseDial],
        (4, 9) => vec![Control::CaseDialInCall],
        (6, 1) => vec![Control::Wheel],
        (6, 0x0A) => vec![Control::Button],
        other => panic!("{other:?}"),
    };
    for r in RESTS_ON.iter().filter(|r| r.id == kind::GESTURES_SET) {
        let row = makers_list::LIST.iter().find(|l| l.id == r.model).unwrap();
        for (device, button, press, operations) in row.controls {
            let press = match press {
                1 => Press::Single,
                2 => Press::Double,
                3 => Press::Triple,
                7 => Press::Hold,
                9 => Press::DoubleHold,
                10 => Press::Rotate,
                other => panic!("{other}"),
            };
            let want: BTreeSet<u8> = operations
                .iter()
                .copied()
                .filter(|o| ![0x03, 0x18, 0x1F, 0x20, 0x21].contains(o))
                // The Ear (Stick) has noise control on its newest firmware only, and it is off here.
                .filter(|o| r.model != 0xB157 || *o != 0x0A)
                .collect();
            for control in every(*device, *button) {
                let taken: BTreeSet<u8> = accepted(r.model, control, press)
                    .iter()
                    .map(|action| {
                        let g = GestureWrite::One(Gesture {
                            control,
                            press,
                            action: *action,
                        });
                        *g.payload().last().unwrap()
                    })
                    .filter(|a| ![0x14, 0x15, 0x16].contains(a))
                    .collect();
                assert_eq!(taken, want, "{:04X} {control:?} {press:?}", r.model);
            }
        }
    }
}

// What is said to be untried can be changed.
#[test]
fn what_nobody_tried_is_offered() {
    for model in NOTHING_MODELS.iter().chain(&EXTRA_MODELS) {
        for words in not_tried(model.id) {
            let id = match *words {
                "equalizer presets" | "the Dirac preset" if model.caps.eq_listening_mode_type => {
                    kind::LISTENING_MODE_SET
                }
                "equalizer presets" => kind::EQ_SET,
                "low latency" => kind::LATENCY_SET,
                "your own curve" => kind::CUSTOM_EQ_SET,
                "gestures" | "gestures of the right earbud" => kind::GESTURES_SET,
                "multipoint" => kind::DUAL_SET,
                "in-ear detection" => kind::IN_EAR_SET,
                "noise control" => kind::ANC_SET,
                other => panic!("no write for {other}"),
            };
            assert_eq!(write_off(model, id), None, "{} {words}", model.name);
        }
    }
}

// provenance: derived-doc: `F051 01 06` for level 3 on a real Ear (3), read back as `01 06` (oneydef/EarA-linux issue 29).
#[test]
fn an_ear_3_gets_twice_the_bass_level() {
    let bass = Request::SetBass { on: true, level: 3 };
    assert_eq!(
        bass.frame(model_by_id(0xB173), 9).unwrap(),
        encode(0xF051, 9, &[1, 6]).unwrap()
    );
}

// derived-upstream: PairFree 67877f47 `docs/nothing/PROTOCOL.md` L313-L314 and `NothingSession.kt` L606-L611. Opened by the owner
// on 2027-01-02.
#[test]
fn the_timed_power_off_is_asked_and_set_on_the_cmf_headphone_pro_alone() {
    let cmf = model_by_id(0xB175).unwrap();
    let set = |standby, minutes| Request::SetPowerOff { standby, minutes };
    assert_eq!(set(false, 240).payload(), [0, 240, 0]);
    assert_eq!(set(true, 30).payload(), [1, 30, 0]);
    assert_eq!(Request::PowerOff.payload(), [] as [u8; 0]);
    assert!(check_request(Request::PowerOff, Some(cmf)).is_ok());
    for minutes in 0..=300 {
        let ok = [30, 60, 120, 180, 240].contains(&minutes);
        assert_eq!(
            check_request(set(false, minutes), Some(cmf)).is_ok(),
            ok,
            "{minutes}"
        );
    }
    for model in NOTHING_MODELS.iter().filter(|m| m.id != 0xB175) {
        assert!(
            check_request(Request::PowerOff, Some(model)).is_err(),
            "{:04X}",
            model.id
        );
        assert!(
            check_request(set(false, 30), Some(model)).is_err(),
            "{:04X}",
            model.id
        );
    }
    assert!(check_request(set(false, 30), None).is_err());
}
