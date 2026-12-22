use super::super::models::{MODELS, Offer, find};
use super::*;

const ADC: Feature = Feature {
    id: FEATURE_ADC,
    index: 8,
    version: 3,
};
const SIDETONE: Feature = Feature {
    id: FEATURE_SIDETONE,
    index: 7,
    version: 0,
};

fn model(vendor: u16, product: u16) -> &'static Model {
    find(vendor, product).unwrap()
}

/// Every request, with every value.
fn requests() -> Vec<Request> {
    let mut all = vec![
        Request::Status,
        Request::Charging,
        Request::Connection,
        Request::Sidetone,
        Request::PowerOff,
        Request::Save,
    ];
    for v in 0..=u8::MAX {
        all.extend([Request::SetSidetone(v), Request::SetPowerOff(v)]);
    }
    all.extend((0..=u16::MAX).map(Request::FindFeature));
    all
}

/// The frames a model accepts: the bytes, with a change counted once and its values listed.
fn accepted(m: &Model) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for r in requests() {
        for feature in [None, Some(ADC), Some(SIDETONE)] {
            if let Ok(f) = encode(m, r, feature)
                && !out.contains(&f.bytes)
            {
                out.push(f.bytes);
            }
        }
    }
    out
}

/// `head` followed by each of `values`.
fn each(head: &[u8], values: impl IntoIterator<Item = u8>) -> Vec<Vec<u8>> {
    values.into_iter().map(|v| [head, &[v]].concat()).collect()
}

fn sorted(mut v: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    v.sort();
    v
}

// Typed out from docs/headset-id-audit.md, "Frames", so that a change to the lists cannot move with the
// test. derived-upstream: the files and commits in `SENT`.
#[test]
fn each_model_takes_exactly_these_frames() {
    let nova = vec![vec![0, 0xB0]];
    let nova_settings = [
        vec![vec![0, 0xB0], vec![0, 0x20], vec![0, 0xA0], vec![0, 0x09]],
        each(&[0, 0x39], 0..=3),
        each(&[0, 0xA3], [0, 1, 5, 10, 15, 30, 45, 60, 75, 90]),
    ]
    .concat();
    let logitech = [
        vec![
            vec![0x11, 0xFF, 0, 0x0D, 0x1F, 0x20],
            vec![0x11, 0xFF, 0, 0x0D, 0x83, 0x00],
            vec![0x11, 0xFF, 8, 0x0D],
            vec![0x11, 0xFF, 7, 0x0D],
        ],
        each(&[0x11, 0xFF, 7, 0x1D], 0..=100),
    ]
    .concat();
    let logitech_timer = [
        logitech.clone(),
        vec![vec![0x11, 0xFF, 8, 0x1D]],
        each(&[0x11, 0xFF, 8, 0x2D], [0, 1, 2, 5, 10, 15, 30]),
    ]
    .concat();
    let cloud_two = [
        vec![
            vec![6, 0xFF, 0xBB, 2],
            vec![6, 0xFF, 0xBB, 3],
            vec![6, 0xFF, 0xBB, 7],
        ],
        each(&[6, 0xFF, 0xBB, 0x22], [0, 5, 10, 15, 20, 30]),
    ]
    .concat();
    let cloud_three = [
        vec![
            vec![0x0C, 2, 3, 1, 0, 2],
            vec![0x0C, 2, 3, 1, 0, 6],
            vec![0x0C, 2, 3, 1, 0, 0x48],
        ],
        each(&[0x0C, 2, 3, 0, 0, 0x0D], 0..=1),
    ]
    .concat();
    let expected = [
        ((0x1038, 0x227E), nova_settings),
        ((0x1038, 0x22A1), nova.clone()),
        ((0x1038, 0x2202), nova.clone()),
        ((0x1038, 0x220E), nova),
        ((0x046D, 0x0AB5), logitech_timer.clone()),
        ((0x046D, 0x0A5B), logitech_timer),
        ((0x046D, 0x0A87), logitech.clone()),
        ((0x046D, 0x0AC4), logitech.clone()),
        ((0x046D, 0x0ABA), logitech),
        ((0x1B1C, 0x0A51), vec![vec![0xC9, 0x64]]),
        ((0x03F0, 0x018B), cloud_two),
        ((0x03F0, 0x02CC), cloud_three),
    ];
    assert_eq!(expected.len(), MODELS.len());
    for ((vendor, product), frames) in expected {
        let m = model(vendor, product);
        assert_eq!(sorted(accepted(m)), sorted(frames), "{}", m.name);
    }
}

// Rule H2: two independent sources for every id, at least one of them from a real headset.
#[test]
fn every_command_has_two_projects_and_one_real_headset() {
    fn project(p: &Proof) -> &str {
        p.url
            .strip_prefix("https://github.com/")
            .and_then(|r| r.split("/blob/").next())
            .unwrap()
    }
    for s in SENT {
        assert!(s.proofs.iter().any(|p| p.real), "{}", s.name);
        assert_ne!(project(&s.proofs[0]), project(&s.proofs[1]), "{}", s.name);
        for p in &s.proofs {
            // A pinned commit, and a line unless it is a capture file.
            let (_, at) = p.url.split_once("/blob/").unwrap();
            assert_eq!(at.find('/'), Some(40), "{}", p.url);
            assert!(p.url.contains("#L") || p.url.ends_with(".pcapng"));
        }
        assert_eq!(s.changes, s.values.is_some() || s.name == "save");
    }
}

#[test]
fn no_command_is_on_both_lists() {
    for n in NEVER_SENT {
        assert_ne!(n.why, "");
        for s in SENT.iter().filter(|s| s.command == n.command) {
            assert!(s.families.iter().all(|f| !n.families.contains(f)));
        }
    }
}

// Rule H1: the finished bytes are checked too, not only the request they were built from.
#[test]
fn bytes_that_are_denied_or_unknown_are_refused() {
    let never = |family, bytes: &[u8]| check(family, bytes, Some(ADC)).unwrap_err();
    assert_eq!(
        never(Family::NovaPercent, &[0, 0xFD]),
        Refusal::NeverSent("factory reset")
    );
    assert_eq!(
        never(Family::CorsairVoid, &[0xCA, 0x02, 0]),
        Refusal::NeverSent("alert sound")
    );
    assert_eq!(
        never(Family::CloudTwo, &[6, 0xFF, 0xBB, 1]),
        Refusal::NeverSent("connection")
    );
    assert_eq!(
        never(Family::HidPp, &[0x11, 0xFF, 0, 0x0D, 0x18, 0x02]),
        Refusal::NeverSent("device reset")
    );
    // Any function of a denied feature.
    let reset = Feature {
        id: 0x1802,
        index: 4,
        version: 0,
    };
    assert_eq!(
        check(Family::HidPp, &[0x11, 0xFF, 4, 0x3D], Some(reset)),
        Err(Refusal::NeverSent("device reset"))
    );
    assert_eq!(
        never(Family::HidPp, &[0x11, 0xFF, 0, 0x0D, 0x80, 0x70]),
        Refusal::NotListed(call(0x8070, 0))
    );
    assert_eq!(
        never(Family::NovaPercent, &[0, 0x33, 1]),
        Refusal::NotListed(0x33)
    );
    assert_eq!(
        never(Family::NovaPercent, &[0, 0xB0, 1]),
        Refusal::Value(0xB0)
    );
    assert_eq!(never(Family::NovaPercent, &[0, 0x39]), Refusal::Value(0x39));
    assert_eq!(
        never(Family::NovaPercent, &[]),
        Refusal::NotListed(u32::MAX)
    );
    // A family's command on another family's headset.
    assert_eq!(
        never(Family::NovaSteps, &[0, 0x39, 1]),
        Refusal::NotListed(0x39)
    );
}

#[test]
fn a_hidpp_request_needs_the_feature_this_headset_answered_for() {
    let g733 = model(0x046D, 0x0AB5);
    let not_on = Err(Refusal::NotOnModel(NO_QUESTION));
    assert_eq!(encode(g733, Request::Status, None), not_on);
    assert_eq!(encode(g733, Request::Status, Some(SIDETONE)), not_on);
    let gone = Feature { index: 0, ..ADC };
    assert_eq!(encode(g733, Request::Status, Some(gone)), not_on);
}

#[test]
fn a_model_that_does_not_offer_a_setting_says_why() {
    for m in MODELS {
        for (offer, request) in [
            (m.sidetone, Request::SetSidetone(1)),
            (m.power_off, Request::SetPowerOff(1)),
        ] {
            if let Offer::No(why) = offer {
                assert_eq!(encode(m, request, None), Err(Refusal::NotOnModel(why)));
            }
        }
    }
}

#[test]
fn frames_are_padded_to_what_the_interface_declares() {
    let f = encode(model(0x1038, 0x227E), Request::SetSidetone(2), None).unwrap();
    assert_eq!(f.report(), 0);
    let padded = f.padded(64).unwrap();
    assert_eq!((padded.len(), &padded[..4]), (65, &[0, 0x39, 2, 0][..]));
    assert_eq!(f.padded(1), None);
    assert_eq!(f.padded(2), Some(vec![0, 0x39, 2]));
}

// The udev rules of the packages give access to the listed dongles and no others.
#[test]
fn the_udev_rules_name_exactly_the_listed_dongles() {
    let rules = include_str!("../../../../../packaging/linux/60-device-center-headsets.rules");
    let mut expected: Vec<String> = MODELS
        .iter()
        .flat_map(|m| m.products.iter().map(|p| (m.vendor, *p)))
        .map(|(v, p)| {
            format!(
                "SUBSYSTEM==\"hidraw\", KERNEL==\"hidraw*\", ATTRS{{idVendor}}==\"{v:04x}\", \
                 ATTRS{{idProduct}}==\"{p:04x}\", TAG+=\"uaccess\""
            )
        })
        .collect();
    expected.sort();
    let mut lines: Vec<String> = rules
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect();
    lines.sort();
    assert_eq!(lines, expected);
}
