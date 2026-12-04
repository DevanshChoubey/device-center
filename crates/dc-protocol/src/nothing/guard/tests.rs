//! Tests of the Nothing wire guard: the lists, and that both encode paths obey them.

use std::collections::BTreeSet;

use super::*;
use crate::nothing::frame::{FrameError, encode};
use crate::nothing::models::{NOTHING_MODELS, model_by_id};

/// One of each request, with both equalizer kinds.
const EVERY_REQUEST: [Request; 23] = [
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
            assert_eq!(date, "2026-12-05", "{label}");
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
                .or_else(|| preset.and_then(|p| preset_off(model, p)));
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
    assert!(Request::SetAnc(4).frame(Some(buds_2a), 1).is_err());
    let headphone_a = model_by_id(0xB186).unwrap();
    let bass = Request::SetBass { on: true, level: 1 };
    assert!(bass.frame(Some(headphone_a), 1).is_err());
    // The same commands are fine where the sources agree.
    let ear = model_by_id(0xB171).unwrap();
    assert!(Request::SetAnc(4).frame(Some(ear), 1).is_ok());
    assert!(bass.frame(Some(ear), 1).is_ok());
}

// derived-doc: Dirac is 00 in BudsLink and 07 in Gadgetbridge for the CMF Buds 2 (B179). On the
// CMF Buds Pro 2 (B172) a capture has 00 (arslanovngc/nada `VERIFIED.md` L49, 415eb84).
#[test]
fn a_disputed_preset_is_refused_there_only() {
    let dirac = Request::SetEq {
        listening_mode: true,
        raw: 0,
    };
    assert!(matches!(
        dirac.frame(model_by_id(0xB179), 1),
        Err(FrameError::Refused(Refusal::Disabled { .. }))
    ));
    assert!(dirac.frame(model_by_id(0xB172), 1).is_ok());
    let rock = Request::SetEq {
        listening_mode: true,
        raw: 1,
    };
    assert!(rock.frame(model_by_id(0xB179), 1).is_ok());
}

// derived-doc: the two-byte form of these writes is seen on the Ear (2) (B155,
// Zyrecx/noctalia-plugins `PROTOCOL.md` L168, L242, 3018710) and the Nothing Ear (B171,
// SebastienDuruz/nothing-ear-linux `switches.rs` L67-69, `equalizer.rs`, 613c0c4). A Headphone (1)
// (B170) takes one byte (marc-alexis-com/nothing-toolbox `PROTOCOL.md` L115, L121, eaa27f1).
#[test]
fn a_write_with_a_disputed_layout_goes_only_where_it_is_checked() {
    let eq = Request::SetEq {
        listening_mode: false,
        raw: 0,
    };
    for write in [eq, Request::SetLatency(true)] {
        for model in &NOTHING_MODELS {
            assert_eq!(
                write.frame(Some(model), 1).is_ok(),
                [0xB155, 0xB171].contains(&model.id),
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
