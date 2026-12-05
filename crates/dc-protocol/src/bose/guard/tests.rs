//! Tests of the Bose wire guard: the lists, and that both encode paths obey them.

use super::*;
use crate::bose::frame::{FrameError, encode};
use crate::bose::messages::{MessageError, Request, encode_request};
use crate::bose::models::{BOSE_MODELS, model_by_id};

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
        assert_eq!(date, "2026-12-05", "{label}");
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

// observed and derived-doc: docs/bose-id-audit.md, "Turned off". The models are typed out.
#[test]
fn what_is_off_is_off_on_exactly_those_models() {
    use BoseModelId as M;
    for m in &BOSE_MODELS {
        let qc35 = matches!(m.id, M::Qc35 | M::Qc35Ii);
        let earbuds = matches!(
            m.id,
            M::QcEarbudsIi | M::QcUltraEarbuds2 | M::QcUltraEarbuds
        );
        assert_eq!(refused(Request::GetMultipoint, m.id), qc35, "{}", m.name);
        assert_eq!(refused(Request::Notifications, m.id), qc35, "{}", m.name);
        assert_eq!(refused(Request::GetCharging, m.id), qc35 || earbuds);
        assert!(!refused(Request::GetCnc, m.id), "{}: still read", m.name);
    }
    let level = Request::SetCnc {
        level: 5,
        enabled: true,
    };
    assert!(refused(level, M::QcUltraEarbuds));
    assert!(refused(Request::SetMultipoint(true), M::Qc35Ii));
    assert!(!refused(Request::SetMultipoint(true), M::QcUltraEarbuds));
    for o in OFF {
        assert!(!o.models.is_empty() && !o.others.is_empty() && !o.reason.is_empty());
    }
}
