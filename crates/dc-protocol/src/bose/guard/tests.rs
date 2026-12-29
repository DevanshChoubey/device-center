//! Tests of the Bose wire guard: the lists, and that both encode paths obey them.

use std::collections::BTreeSet;

use super::*;
use crate::bose::frame::{FrameError, encode};
use crate::bose::messages::{
    AnrMode, Language, MessageError, Request, Sidetone, SpatialMode, encode_request,
};
use crate::bose::models::{BOSE_MODELS, model_by_id};
use crate::wire::Basis;

const OPERATORS: [Operator; 8] = [
    Operator::Set,
    Operator::Get,
    Operator::SetGet,
    Operator::Status,
    Operator::Error,
    Operator::Start,
    Operator::Result,
    Operator::Processing,
];

// Rule H2: every function we send has a second source besides BudsLink that gives the same id: a
// pinned file and line with the date it was read.
#[test]
fn every_sent_function_has_a_second_source_that_agrees() {
    for s in SENT {
        let label = format!("{:#06x} {}", s.function, s.budslink);
        assert!(!s.budslink.is_empty() && !s.operators.is_empty(), "{label}");
        assert!(s.second.agrees_id(s.function), "{label}");
        let Source::Command {
            name, url, date, ..
        } = s.second
        else {
            panic!("{label}: no second source with a pinned line");
        };
        assert!(!name.is_empty(), "{label}");
        assert!(url.starts_with("https://") && url.contains("/blob/"));
        assert!(url.contains("#L") && !url.contains("BudsLink"), "{label}");
        assert!(["2026-12-05", "2026-12-28"].contains(&date), "{label}");
    }
}

#[test]
fn encode_sends_only_the_listed_functions_and_operators() {
    for function in 0..=u16::MAX {
        for operator in OPERATORS {
            let sent = SENT
                .iter()
                .any(|s| s.function == function && s.operators.contains(&operator));
            let result = encode(function, operator, &[]);
            assert_eq!(result.is_ok(), sent, "{function:#06x} {operator:?}");
        }
    }
}

#[test]
fn no_function_is_on_both_lists_and_each_is_listed_once() {
    for (i, s) in SENT.iter().enumerate() {
        assert!(SENT.iter().skip(i + 1).all(|o| o.function != s.function));
        assert!(
            !NEVER_SENT
                .iter()
                .any(|n| (n.first..=n.last).contains(&s.function))
        );
    }
    for n in NEVER_SENT {
        assert!(n.first <= n.last && !n.name.is_empty() && !n.what.is_empty());
    }
}

// derived-doc: earshot functions-bose-app-13.3.4.json at 2da98aa (SerialNumber 0007, ProductName
// 0102, FirmwareUpdate Run 0306, RemoveDevice 0403, ClearDeviceList 0407, Chirp 0702, Power 0704,
// FactoryDefault 0705, ShipMode 0706, AudioModes Reset 1f09), read 2026-12-05. Typed out, so a
// change to the list cannot move with the test.
#[test]
fn dangerous_functions_are_refused_by_name() {
    for function in [
        0x0007, 0x0102, 0x0306, 0x0403, 0x0407, 0x0702, 0x0704, 0x0705, 0x0706, 0x1F09,
    ] {
        for operator in OPERATORS {
            assert!(
                matches!(
                    encode(function, operator, &[]),
                    Err(FrameError::Refused(Refusal::NeverSent { .. }))
                ),
                "{function:#06x} {operator:?}"
            );
        }
    }
    // The plain SET is answered by nothing that could confirm the write.
    assert!(matches!(
        check(0x0106, Operator::Set),
        Err(Refusal::NotListed { .. })
    ));
}

fn refused(request: Request, model: BoseModelId) -> bool {
    matches!(
        encode_request(&request, model_by_id(model)),
        Err(MessageError::Refused(Refusal::Disabled { .. }))
    )
}

// observed and derived-doc: docs/bose-id-audit.md, "Off". The models are typed out.
#[test]
fn what_is_off_is_off_on_exactly_those_models() {
    use BoseModelId as M;
    for m in &BOSE_MODELS {
        let unread = matches!(
            m.id,
            M::SoundSport | M::SoundSportPulse | M::QuietControl30 | M::SoundSportFree
        );
        let qc35 = matches!(m.id, M::Qc35 | M::Qc35Ii);
        let earbuds = matches!(
            m.id,
            M::QcEarbudsIi
                | M::QcUltraEarbuds2
                | M::QcUltraEarbuds
                | M::QcEarbuds
                | M::SportEarbuds
                | M::UltraOpen
                | M::SportOpen
                | M::UltraOpen2
                | M::SportOpen2
        );
        let no_in_ear = matches!(
            m.id,
            M::QcEarbudsIi
                | M::QcUltraEarbuds2
                | M::QcEarbuds
                | M::SportEarbuds
                | M::UltraOpen
                | M::SportOpen
                | M::UltraOpen2
                | M::SportOpen2
        );
        let off = |request| refused(request, m.id);
        let no_multipoint = qc35 || matches!(m.id, M::QcEarbudsIi | M::SportEarbuds);
        assert_eq!(
            off(Request::GetMultipoint),
            no_multipoint || unread,
            "{}",
            m.name
        );
        assert_eq!(off(Request::Notifications), qc35 || unread, "{}", m.name);
        assert_eq!(off(Request::GetCharging), qc35 || earbuds || unread);
        assert_eq!(off(Request::GetInEar), no_in_ear || unread, "{}", m.name);
        for read in [Request::GetCnc, Request::GetBattery, Request::GetFirmware] {
            assert_eq!(off(read), unread, "{}: still read", m.name);
        }
        assert_eq!(nothing_sent(m).is_some(), unread, "{}", m.name);
    }
}

// The same sources: changes that are off on one model and sent to another.
#[test]
fn a_change_is_off_where_it_was_not_seen_working() {
    use BoseModelId as M;
    let level = Request::SetCnc {
        level: 5,
        enabled: true,
    };
    assert!(refused(level, M::QcUltraEarbuds));
    assert!(refused(Request::SetMultipoint(true), M::Qc35Ii));
    // observed: a bare 0 or 1 did nothing on a 4062 (depau/bosectl-android 1ece0cd docs/PROTOCOL.md
    // section 4) and works on a 4075 (libreqc captures, df25b2d); no source has the 4072.
    assert!(refused(Request::SetMultipoint(true), M::QcUltraEarbuds));
    assert!(!refused(Request::SetMultipoint(true), M::QcHeadphones));
    // observed: switching is seen on an NC 700 only (bosectl NOTES.md :79-86, 67386bf).
    let switch_off = Request::SetCnc {
        level: 5,
        enabled: false,
    };
    assert!(refused(switch_off, M::QcEarbuds));
    assert!(!refused(level, M::QcEarbuds));
    assert!(!refused(switch_off, M::Nc700));
    for m in &BOSE_MODELS {
        assert_eq!(cnc_switch_off(m).is_none(), m.id == M::Nc700, "{}", m.name);
    }
    for o in OFF {
        assert!(!o.models.is_empty() && !o.others.is_empty() && !o.reason.is_empty());
    }
    for n in NOT_READ {
        assert!(!n.models.is_empty() && !n.others.is_empty() && !n.reason.is_empty());
    }
}

// The lookup takes the first entry, so a second one for the same model would be dead text.
#[test]
fn a_model_is_off_once_per_function() {
    for m in &BOSE_MODELS {
        for o in OFF {
            let entries = OFF
                .iter()
                .filter(|p| p.function == o.function && p.models.contains(&m.id));
            assert!(entries.count() <= 1, "{:#06x} {}", o.function, m.name);
        }
    }
}

// observed and derived-doc: docs/bose-id-audit.md, "Models": every change each model accepts, typed
// out by hand from the sources named there. A change on no row is refused: the feature is not on
// the model, or the guard turns it off.
#[test]
fn each_model_accepts_exactly_the_listed_changes() {
    use BoseModelId as M;
    let changes = [
        (
            "cnc",
            Request::SetCnc {
                level: 5,
                enabled: true,
            },
        ),
        ("eq", Request::SetEqBand { band: 0, gain: 1 }),
        ("mode", Request::SelectAudioMode(1)),
        ("spatial", Request::SetSpatial(SpatialMode::Still)),
        ("multipoint", Request::SetMultipoint(true)),
        ("sidetone", Request::SetSidetone(Sidetone::Low)),
        ("answer", Request::SetAutoAnswer(true)),
        ("pause", Request::SetAutoPause(true)),
        ("transparency", Request::SetAutoTransparency(true)),
        (
            "voice",
            Request::SetVoicePrompts {
                enabled: true,
                language: Language::EnglishUs,
                battery_announce: None,
            },
        ),
        ("auto off", Request::SetAutoPowerOff(60)),
        ("anr", Request::SetAnr(AnrMode::Low)),
    ];
    for m in &BOSE_MODELS {
        let want: &[&str] = match m.id {
            M::Qc35 => &["voice", "auto off", "anr"],
            M::Qc35Ii => &["sidetone", "voice", "auto off", "anr"],
            M::QcUltraEarbuds => &[
                "eq",
                "mode",
                "spatial",
                "sidetone",
                "answer",
                "pause",
                "transparency",
                "voice",
            ],
            M::QcUltraHeadphones => &[
                "eq",
                "mode",
                "spatial",
                "multipoint",
                "sidetone",
                "answer",
                "pause",
                "voice",
                "auto off",
            ],
            M::QcUltraHeadphones2 => &["eq", "mode", "multipoint", "sidetone", "answer", "pause"],
            M::Nc700 => &["cnc", "eq", "sidetone", "auto off"],
            M::Qc45 | M::QcHeadphones => &["eq", "mode", "multipoint", "sidetone"],
            M::QcEarbuds => &["cnc", "eq", "mode", "sidetone", "voice"],
            M::UltraOpen => &["eq", "mode", "voice"],
            M::QcUltraEarbuds2 => &["eq", "mode", "sidetone", "answer", "pause", "voice"],
            M::QcHeadphones2 => &["eq", "mode", "sidetone"],
            M::QcEarbudsIi => &["eq", "sidetone", "answer", "pause", "transparency", "voice"],
            M::SportEarbuds => &["eq", "voice"],
            M::SportOpen
            | M::UltraOpen2
            | M::SportOpen2
            | M::SoundSport
            | M::SoundSportPulse
            | M::QuietControl30
            | M::SoundSportFree => &[],
        };
        let got: Vec<&str> = changes
            .iter()
            .filter(|(_, request)| encode_request(request, m).is_ok())
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(got, want, "{}", m.name);
    }
}

// provenance: derived-doc, read 2026-12-25: the bytes each source gives for the changes opened that day. The sources are named
// at the rows of `lists.rs` and `models.rs`; for Immersive Audio airvzxf/audiovek e8ec809 `docs/protocol.md` L1750-1760 and
// narendran-kannan/quietcontrol 0030dd9 `docs/hardware-notes.md` L178-187 (each its own 4066, firmware 1.6.7).
const OPENED: [(BoseModelId, Request, &[u8]); 15] = [
    (
        BoseModelId::Qc45,
        Request::SetEqBand { band: 0, gain: -10 },
        &[0x01, 0x07, 0x02, 0x02, 0xF6, 0x00],
    ),
    (
        BoseModelId::Qc45,
        Request::SetEqBand { band: 0, gain: 10 },
        &[0x01, 0x07, 0x02, 0x02, 0x0A, 0x00],
    ),
    (
        BoseModelId::QcUltraEarbuds2,
        Request::SetEqBand { band: 2, gain: -1 },
        &[0x01, 0x07, 0x02, 0x02, 0xFF, 0x02],
    ),
    (
        BoseModelId::QcUltraEarbuds2,
        Request::SetEqBand { band: 2, gain: 4 },
        &[0x01, 0x07, 0x02, 0x02, 0x04, 0x02],
    ),
    (
        BoseModelId::Qc45,
        Request::SetMultipoint(true),
        &[0x01, 0x0A, 0x02, 0x01, 0x01],
    ),
    (
        BoseModelId::Qc45,
        Request::SetMultipoint(false),
        &[0x01, 0x0A, 0x02, 0x01, 0x00],
    ),
    (
        BoseModelId::QcUltraHeadphones,
        Request::SetSpatial(SpatialMode::Still),
        &[0x05, 0x0F, 0x02, 0x01, 0x01],
    ),
    (
        BoseModelId::QcUltraHeadphones,
        Request::SetSpatial(SpatialMode::Motion),
        &[0x05, 0x0F, 0x02, 0x01, 0x02],
    ),
    (
        BoseModelId::QcUltraHeadphones,
        Request::SetSpatial(SpatialMode::Off),
        &[0x05, 0x0F, 0x02, 0x01, 0x00],
    ),
    (
        BoseModelId::Nc700,
        Request::SetAutoPowerOff(20),
        &[0x01, 0x04, 0x02, 0x01, 0x14],
    ),
    (
        BoseModelId::Nc700,
        Request::SetAutoPowerOff(0),
        &[0x01, 0x04, 0x02, 0x01, 0x00],
    ),
    (
        BoseModelId::QcUltraHeadphones,
        Request::SetAutoPowerOff(180),
        &[0x01, 0x04, 0x02, 0x01, 0xB4],
    ),
    (
        BoseModelId::QcHeadphones2,
        Request::SelectAudioMode(0),
        &[0x1F, 0x03, 0x05, 0x02, 0x00, 0x00],
    ),
    (
        BoseModelId::QcHeadphones2,
        Request::SelectAudioMode(1),
        &[0x1F, 0x03, 0x05, 0x02, 0x01, 0x00],
    ),
    (
        BoseModelId::QcHeadphones2,
        Request::SelectAudioMode(2),
        &[0x1F, 0x03, 0x05, 0x02, 0x02, 0x00],
    ),
];

// provenance: derived-doc, the layouts of the vendor's app 13.3.4 (HellzYeahh/earshot 2da98aa
// `docs/bmap-from-bose-app-13.3.4.md` L135, L139, L143, L151, L153, L155), read 2026-12-28. Which model has which is typed out.
#[test]
fn what_the_app_writes_is_sent_as_the_app_does() {
    use BoseModelId as M;
    let prompts = Request::SetVoicePrompts {
        enabled: true,
        language: Language::German,
        battery_announce: Some(true),
    };
    let rows: [(Request, &[u8], &[M]); 6] = [
        (
            Request::SetEqBand { band: 1, gain: -3 },
            &[0x01, 0x07, 0x02, 0x02, 0xFD, 0x01],
            &[
                M::QcEarbudsIi,
                M::QcEarbuds,
                M::SportEarbuds,
                M::QcHeadphones2,
            ],
        ),
        (
            Request::SetSidetone(Sidetone::Medium),
            &[0x01, 0x0B, 0x02, 0x02, 0x01, 0x02],
            &[
                M::QcEarbudsIi,
                M::QcUltraEarbuds2,
                M::QcUltraEarbuds,
                M::QcEarbuds,
                M::QcHeadphones2,
            ],
        ),
        (
            Request::SetAutoPause(false),
            &[0x01, 0x18, 0x02, 0x01, 0x00],
            &[M::QcEarbudsIi, M::QcUltraEarbuds2],
        ),
        (
            Request::SetAutoAnswer(true),
            &[0x01, 0x1B, 0x02, 0x01, 0x01],
            &[M::QcEarbudsIi, M::QcUltraEarbuds2],
        ),
        (
            Request::SetAutoTransparency(true),
            &[0x01, 0x1D, 0x02, 0x01, 0x01],
            &[M::QcEarbudsIi],
        ),
        (
            prompts,
            &[0x01, 0x03, 0x02, 0x02, 0x24, 0x01],
            &[
                M::QcEarbudsIi,
                M::QcUltraEarbuds2,
                M::QcUltraEarbuds,
                M::QcEarbuds,
                M::SportEarbuds,
                M::UltraOpen,
            ],
        ),
    ];
    let mut typed = BTreeSet::new();
    for (request, bytes, models) in rows {
        let function = u16::from_be_bytes([bytes[0], bytes[1]]);
        for id in models {
            let model = model_by_id(*id);
            assert_eq!(encode_request(&request, model).unwrap(), bytes, "{id:?}");
            typed.insert((model.product_id, function));
        }
    }
    let opened: BTreeSet<(u16, u16)> = RESTS_ON
        .iter()
        .filter(|r| matches!(r.on, Basis::Official { .. }))
        .map(|r| (model_by_id(r.model).product_id, r.function))
        .collect();
    assert_eq!(opened, typed);
    // The exceptions of the ruling stay closed.
    for id in [M::Qc45, M::QcHeadphones, M::QcUltraHeadphones2] {
        assert!(refused(prompts, id), "{id:?}");
    }
    assert!(refused(Request::SetAutoPowerOff(20), M::QcHeadphones));
    for id in [M::QcUltraEarbuds, M::QcUltraEarbuds2] {
        assert!(refused(Request::SetMultipoint(true), id), "{id:?}");
    }
    assert_eq!(not_tried(M::SportEarbuds), ["equalizer", "voice prompts"]);
    assert_eq!(not_tried(M::QcUltraHeadphones), [""; 0]);
}

// Rule H2 of 2026-12-25: a change opened without a source fails, and so does a source that opens nothing.
#[test]
fn what_was_opened_in_december_has_its_sources() {
    let opened: BTreeSet<(u16, u16)> = OPENED
        .iter()
        .map(|(id, _, bytes)| {
            let function = u16::from_be_bytes([bytes[0], bytes[1]]);
            (model_by_id(*id).product_id, function)
        })
        .collect();
    let rows: BTreeSet<(u16, u16)> = RESTS_ON
        .iter()
        .filter(|r| matches!(r.on, Basis::Separate(_)))
        .map(|r| (model_by_id(r.model).product_id, r.function))
        .collect();
    assert_eq!(rows, opened);
    for r in RESTS_ON {
        assert_eq!(
            r.on.lacks(r.function),
            None,
            "{:?} {:#06x}",
            r.model,
            r.function
        );
    }
}

#[test]
fn the_changes_opened_in_december_are_what_their_sources_send() {
    use BoseModelId as M;
    for (model, request, bytes) in OPENED {
        assert_eq!(
            encode_request(&request, model_by_id(model)).unwrap(),
            bytes,
            "{model:?} {request:?}"
        );
    }
    // A gain out of range locks the equalizer of a QC Ultra until it is switched off and on (audiovek L567).
    for (band, gain) in [(1, 11), (0, -11), (3, 0)] {
        for model in [M::Qc45, M::QcUltraEarbuds2] {
            assert!(
                encode_request(&Request::SetEqBand { band, gain }, model_by_id(model)).is_err()
            );
        }
    }
}
