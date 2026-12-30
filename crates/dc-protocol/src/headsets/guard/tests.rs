use super::super::models::{LinuxRule, MODELS, Offer, find};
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
        Request::Wake(0),
        Request::Wake(1),
        Request::Wake(2),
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
    // Those of a PRO X 2, where real ones have them.
    let behind = [(FEATURE_BATTERY, 4), (FEATURE_TIMER, 6), (FEATURE_VOICE, 7)];
    let behind = behind.map(|(id, index)| {
        Some(Feature {
            id,
            index,
            version: 0,
        })
    });
    let features = [&[None, Some(ADC), Some(SIDETONE)][..], &behind].concat();
    for r in requests() {
        for feature in features.iter().copied() {
            if let Ok(f) = encode(m, r, feature)
                && !out.contains(&f.bytes)
            {
                out.push(f.bytes);
            }
        }
    }
    out
}

/// Neither its sidetone nor its timer; only where the feature of the sidetone is.
fn g533_frames() -> Vec<Vec<u8>> {
    vec![
        vec![0x11, 0xFF, 0, 0x0D, 0x83, 0x00],
        vec![0x11, 0xFF, 0, 0x0D, 0x1F, 0x20],
        vec![0x11, 0xFF, 8, 0x0D],
    ]
}

/// `head` followed by each of `values`.
fn each(head: &[u8], values: impl IntoIterator<Item = u8>) -> Vec<Vec<u8>> {
    values.into_iter().map(|v| [head, &[v]].concat()).collect()
}

fn sorted(mut v: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    v.sort();
    v
}

/// A dongle, and every frame it is sent.
type Taken = ((u16, u16), Vec<Vec<u8>>);

/// The same for the `HyperX` models, by the audit's table too.
fn hyperx_frames() -> [Taken; 5] {
    let cloud_two = [
        each(&[6, 0xFF, 0xBB], [2, 3, 6, 7]),
        each(&[6, 0xFF, 0xBB, 0x21], 0..=1),
        each(&[6, 0xFF, 0xBB, 0x22], [0, 5, 10, 15, 20, 30]),
    ]
    .concat();
    let cloud_three = [
        vec![
            vec![0x0C, 2, 3, 1, 0, 2],
            vec![0x0C, 2, 3, 1, 0, 6],
            vec![0x0C, 2, 3, 1, 0, 0x48],
            vec![0x0C, 2, 3, 1, 0, 0x16],
            vec![0x0C, 2, 3, 1, 0, 0x4B],
            // 600, 1200 and 1800 seconds.
            vec![0x0C, 2, 3, 0, 0, 0x4A, 0x02, 0x58],
            vec![0x0C, 2, 3, 0, 0, 0x4A, 0x04, 0xB0],
            vec![0x0C, 2, 3, 0, 0, 0x4A, 0x07, 0x08],
        ],
        each(&[0x0C, 2, 3, 0, 0, 0x0D], 0..=1),
    ]
    .concat();
    let cloud_three_wireless = [
        each(&[0x66], [0x82, 0x84, 0x85, 0x89, 0x8A]),
        each(&[0x66, 1], 0..=1),
        each(&[0x66, 2], [0, 10, 20, 30]),
    ]
    .concat();
    let cloud_alpha = [
        each(&[0x21, 0xBB], [3, 7, 0x0B, 0x0C]),
        each(&[0x21, 0xBB, 0x12], [0, 10, 20, 30]),
    ]
    .concat();
    [
        ((0x03F0, 0x018B), cloud_two),
        ((0x03F0, 0x02CC), cloud_three),
        ((0x03F0, 0x05B7), cloud_three_wireless.clone()),
        ((0x03F0, 0x0C9D), cloud_three_wireless),
        ((0x03F0, 0x098D), cloud_alpha),
    ]
}

/// The Maxwells, the INZONE and the Razer headsets: they have a guard of their own.
const OTHER_FRAMES: [(u16, u16); 25] = [
    (0x3329, 0x4B19),
    (0x3329, 0x4B18),
    (0x3329, 0x4B28),
    (0x3329, 0x4B29),
    (0x054C, 0x0FA8),
    (0x054C, 0x0EC2),
    (0x054C, 0x0EBF),
    (0x1532, 0x0565),
    (0x1532, 0x0574),
    (0x1532, 0x0568),
    (0x1532, 0x0577),
    (0x1532, 0x057A),
    (0x1532, 0x057D),
    (0x1532, 0x0552),
    (0x1532, 0x0550),
    (0x1532, 0x053C),
    (0x1532, 0x0584),
    (0x1532, 0x053A),
    (0x1532, 0x0555),
    (0x1532, 0x0583),
    (0x1532, 0x1014),
    (0x9886, 0x002C),
    (0x9886, 0x0015),
    (0x046D, 0x0B1C),
    (0x046D, 0x0B0B),
];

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
        logitech,
        vec![vec![0x11, 0xFF, 8, 0x1D]],
        each(&[0x11, 0xFF, 8, 0x2D], [0, 1, 2, 5, 10, 15, 30]),
    ]
    .concat();
    // No `09` (save): one source has it, and nobody a `35`, which that source sends with it.
    let nova_five = [
        vec![vec![0, 0xB0], vec![0, 0x20], vec![0, 0xA0]],
        each(&[0, 0x39], 0..=10),
        each(&[0, 0xA3], [0, 1, 5, 10, 15, 30, 45, 60, 75, 90]),
    ]
    .concat();
    // -64, -18, -8 and -3 dB; seconds with the high byte first. No save.
    let nine = [
        vec![vec![0, 0x10], vec![0, 0x20], vec![0, 0x16], vec![0, 0x14]],
        each(&[0, 6, 0], [0xC0, 0xEE, 0xF8, 0xFD]),
        [0_u16, 60, 300, 600, 900, 1800, 2700, 3600, 4500, 5400]
            .map(|s| [&[0, 4, 0][..], &s.to_be_bytes()].concat())
            .to_vec(),
    ]
    .concat();
    let nova_pro = [
        vec![vec![6, 0xB0], vec![6, 0x20], vec![6, 0x09]],
        each(&[6, 0x39], 0..=3),
        each(&[6, 0xC1], 0..=6),
    ]
    .concat();
    let expected = [
        ((0x1038, 0x12C2), nine),
        ((0x1038, 0x12E0), nova_pro),
        ((0x1038, 0x227E), nova_settings.clone()),
        ((0x1038, 0x22A1), nova_settings),
        ((0x1038, 0x2232), nova_five.clone()),
        ((0x1038, 0x2269), nova_five),
        ((0x1038, 0x12B3), vec![vec![6, 0x12]]),
        ((0x1038, 0x12AD), vec![vec![6, 0x14], vec![6, 0x18]]),
        ((0x1038, 0x1290), arctis_pro_frames()),
        ((0x046D, 0x0AF7), pro_x_2_frames()),
        ((0x046D, 0x0AB5), logitech_timer.clone()),
        ((0x046D, 0x0B1F), logitech_timer.clone()),
        ((0x046D, 0x0A66), g533_frames()),
        ((0x046D, 0x0A5B), logitech_timer.clone()),
        ((0x046D, 0x0A87), logitech_timer.clone()),
        ((0x046D, 0x0AC4), logitech_timer.clone()),
        ((0x046D, 0x0ABA), logitech_timer),
    ];
    let expected: Vec<_> = expected
        .into_iter()
        .chain(
            [0x0A64, 0x0A3E, 0x0A6B, 0x2A08, 0x2A02, 0x0A97, 0x2A1A]
                .map(|p| ((0x1B1C, p), newer_corsair_frames())),
        )
        .chain(hyperx_frames())
        .chain([0x2212, 0x220A, 0x2202, 0x220E].map(|p| ((0x1038, p), nova.clone())))
        .chain([0x0A51, 0x0A2B, 0x0A14].map(|p| ((0x1B1C, p), vec![vec![0xC9, 0x64]])))
        .chain(latest_arctis_frames())
        .chain([0x0B18, 0x0B21, 0x0B45, 0x0B35].map(|p| ((0x046D, p), later_logitech_frames())))
        // Their frames are not made of these requests: `guard/maxwell/tests.rs`, `guard/inzone/tests.rs`,
        // `guard/razer/tests.rs`.
        .chain(OTHER_FRAMES.map(|ids| (ids, vec![])))
        .collect();
    assert_eq!(expected.len(), MODELS.len());
    for ((vendor, product), frames) in expected {
        let m = model(vendor, product);
        assert_eq!(sorted(accepted(m)), sorted(frames), "{}", m.name);
    }
}

/// Sapd/HeadsetControl 17fc34f, `corsair_virtuoso_xt.hpp` L401-L444, `corsair_void_v2w.hpp` L309-L344, L434-L436. Nothing changes anything.
fn newer_corsair_frames() -> Vec<Vec<u8>> {
    [[9, 0x0F], [9, 0x10], [9, 0x12], [8, 0x12], [8, 0x13]]
        .map(|[whom, number]| vec![2, whom, 2, number])
        .to_vec()
}

/// Linux-Arctis-Manager 1ccd4e4, `base_arctis_pro_wireless.yaml` L17-L39 and L139-L143: a check byte `AA`, the timer in tens of minutes.
fn arctis_pro_frames() -> Vec<Vec<u8>> {
    [
        [0x41, 0x40, 0x12].map(|c| vec![0, c, 0xAA]).to_vec(),
        each(&[0, 0x39, 0xAA], 0..=9),
        each(&[0, 0x3C, 0xAA], [0, 1, 2, 3, 6, 9, 12]),
    ]
    .concat()
}

/// A product and every report it takes.
type Frames = ((u16, u16), Vec<Vec<u8>>);

/// The same project, `base_arctis_nova_elite.yaml`, `base_arctis_gamebuds_dongle.yaml`, `base_arctis_nova_4.yaml`, `nova_7_gen2.yaml`. What
/// else they take: `guard/nova/tests.rs` and `unread.rs`.
fn latest_arctis_frames() -> Vec<Frames> {
    let elite = [vec![vec![1, 0xB0], vec![1, 0x09]], each(&[1, 0xC1], 0..=6)].concat();
    let minutes = [0, 1, 5, 10, 15, 30, 45, 60, 75, 90];
    let buds = [
        vec![vec![0, 0xB0], vec![0, 0x09]],
        each(&[0, 0xC1], minutes),
    ]
    .concat();
    let seven_p = [
        vec![vec![0, 0xB0], vec![0, 0x20], vec![0, 0xA0], vec![0, 0x09]],
        each(&[0, 0xA3], minutes),
    ]
    .concat();
    vec![
        ((0x1038, 0x2244), elite.clone()),
        ((0x1038, 0x2290), elite),
        ((0x1038, 0x230A), buds),
        ((0x1038, 0x12F2), vec![vec![0, 0xB0]]),
        ((0x1038, 0x12D5), vec![vec![6, 0x12]]),
        ((0x1038, 0x2298), seven_p),
    ]
}

// The layout: csmarvz/g-lite 584433c docs/research/prox2.md L16 and L22-L23, and HeadsetControl 580e62d
// logitech_centurion_protocol.hpp L230-L247 and L559-L590. The features are at 4, 6 and 7, as on real ones.
fn pro_x_2_frames() -> Vec<Vec<u8>> {
    let passed_on = |asked: &[u8]| {
        let n = u8::try_from(asked.len()).unwrap();
        [&[0x51, n.saturating_add(5), 0, 3, 0x1D, 0, n][..], asked].concat()
    };
    let questions = [
        vec![0x51, 5, 0, 0, 0x0D, 0, 3],
        vec![0x51, 3, 0, 3, 0x0D],
        passed_on(&[0, 0, 0x0D, 1, 4]),
        passed_on(&[0, 0, 0x0D, 1, 8]),
        passed_on(&[0, 0, 0x0D, 6, 4]),
        passed_on(&[0, 4, 0x0D]),
        passed_on(&[0, 7, 0x0D]),
        passed_on(&[0, 6, 0x0D]),
    ];
    let levels = (0..=100).map(|level| passed_on(&[0, 7, 0x1D, 1, level]));
    let minutes = [0, 1, 2, 5, 10, 15, 30].map(|m| passed_on(&[0, 6, 0x1D, m]));
    questions.into_iter().chain(levels).chain(minutes).collect()
}

// HeadsetControl 17fc34f `tests/test_protocols.cpp`, L1996 and L2202, and the lookups before them. The rest of theirs:
// `guard/addressed/tests.rs`.
fn later_logitech_frames() -> Vec<Vec<u8>> {
    vec![
        vec![0x50, 0x23, 5, 0, 0, 0x0D, 0, 3],
        vec![0x50, 0x23, 3, 0, 3, 0x0D],
        vec![0x50, 0x23, 10, 0, 3, 0x1D, 0, 5, 0, 0, 0x0D, 1, 4],
        vec![0x50, 0x23, 8, 0, 3, 0x1D, 0, 3, 0, 4, 0x0D],
    ]
}

// The owner, 2026-12-25: one official source is enough. Without one: two independent ones, at least one from a real headset.
#[test]
fn every_command_has_an_official_source_or_two_with_a_real_headset() {
    fn project(p: &Proof) -> &str {
        p.url
            .strip_prefix("https://github.com/")
            .and_then(|r| r.split("/blob/").next())
            .unwrap()
    }
    for s in SENT {
        let official = s
            .proofs
            .iter()
            .any(|p| crate::sources::official(p.url).is_some());
        let real = s.proofs.iter().any(|p| p.real);
        let two = project(&s.proofs[0]) != project(&s.proofs[1]);
        assert!(official || (real && two), "{}", s.name);
        // The shared type says the same. The commands of HID++ are longer than its ids, and have two ordinary sources.
        let id = u16::try_from(s.command).unwrap_or_default();
        let basis = crate::sources::basis(id, s.name, s.proofs.map(|p| p.url));
        assert_eq!(basis.lacks(id), None, "{}", s.name);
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
    for whom in [8, 9] {
        assert!(matches!(
            never(Family::CorsairNew, &[2, whom, 1, 3, 0, 2]),
            Refusal::NeverSent(_)
        ));
        // The sidetone, which needs that mode.
        assert!(matches!(
            never(Family::CorsairNew, &[2, whom, 1, 0x47, 0, 1]),
            Refusal::NotListed(_)
        ));
    }
    assert_eq!(
        never(Family::CloudTwo, &[6, 0xFF, 0xBB, 1]),
        Refusal::NeverSent("connection")
    );
    assert_eq!(
        never(Family::HidPp, &[0x11, 0xFF, 0, 0x0D, 0x18, 0x02]),
        Refusal::NeverSent("device reset")
    );
    assert_eq!(
        never(Family::CloudThree, &[0x66, 0x1E]),
        Refusal::NeverSent("reset the pairing key")
    );
    assert_eq!(
        never(Family::NovaFive, &[0, 0x35, 1]),
        Refusal::NeverSent("radio mode")
    );
    for family in [Family::ArctisOne, Family::ArctisSeven] {
        assert_eq!(never(family, &[6, 1]), Refusal::NeverSent("reset"));
        // The timers, the sidetone and the save of these headsets cannot be read back.
        for command in [0x09, 0x35, 0x51, 0x53] {
            assert_eq!(
                never(family, &[6, command, 1]),
                Refusal::NotListed(u32::from(command))
            );
        }
    }
    // The Cloud III S timer: "never" (0 or 7AC0), a time that is not offered, and one byte.
    for value in [&[0, 0][..], &[0x7A, 0xC0], &[0x02, 0x59], &[10]] {
        let bytes = [&[0x0C, 2, 3, 0, 0, 0x4A], value].concat();
        assert_eq!(never(Family::CloudThreeS, &bytes), Refusal::Value(0x4A));
    }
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
fn an_arctis_9_and_a_nova_pro_are_sent_nothing_else() {
    let never = |family, bytes: &[u8]| check(family, bytes, None).unwrap_err();
    for command in [1, 2, 0x0C, 0x25, 0xFF] {
        let refusal = never(Family::ArctisNine, &[0, command]);
        assert!(matches!(refusal, Refusal::NeverSent(_)), "{command:X}");
    }
    // Its save; a level between the four, one without the 0, 91 minutes, half a minute.
    assert_eq!(never(Family::ArctisNine, &[0, 9]), Refusal::NotListed(9));
    for wrong in [
        &[0, 6, 0, 0xF0][..],
        &[0, 6, 0xEE],
        &[0, 4, 0, 0x15, 0x54],
        &[0, 4, 0, 0, 30],
        &[0, 4, 10],
    ] {
        let command = u32::from(wrong[1]);
        assert_eq!(never(Family::ArctisNine, wrong), Refusal::Value(command));
    }
    assert_eq!(
        never(Family::NovaPro, &[6, 0x27, 1]),
        Refusal::NeverSent("high gain")
    );
    assert_eq!(never(Family::NovaPro, &[6, 0xC1, 7]), Refusal::Value(0xC1));
    assert_eq!(
        never(Family::NovaPro, &[6, 0x33, 1]),
        Refusal::NotListed(0x33)
    );
}

// Its firmware update, its equalizer, a length that is wrong, a level for another microphone.
#[test]
fn a_pro_x_2_is_sent_nothing_else() {
    let at = |id| {
        Some(Feature {
            id,
            index: 5,
            version: 0,
        })
    };
    let pro = |bytes: &[u8], feature| check(Family::Centurion, bytes, feature).unwrap_err();
    let ask = [0x51, 8, 0, 3, 0x1D, 0, 3, 0, 5, 0x1D];
    assert_eq!(pro(&ask, at(0x010A)), Refusal::NeverSent("firmware update"));
    let find = [0x51, 10, 0, 3, 0x1D, 0, 5, 0, 0, 0x0D, 1, 0x0A];
    assert_eq!(pro(&find, None), Refusal::NeverSent("firmware update"));
    assert_eq!(pro(&ask, at(0x0636)), Refusal::NotListed(call(0x0636, 1)));
    let mut wrong = ask;
    wrong[1] = 9;
    assert_eq!(pro(&wrong, at(0x0108)), Refusal::NotListed(u32::MAX));
    let other = [0x51, 10, 0, 3, 0x1D, 0, 5, 0, 5, 0x1D, 2, 50];
    assert_eq!(pro(&other, at(0x0604)), Refusal::Value(call(0x0604, 1)));
}

// observed: hex-dump/perihub issue 478 (a real 018B) and wushuai0802/myfinder-device-battery issue 4035 (a
// real 0696), read 2026-12-24: FF90:0303 is on interface 3. It was listed here with 0 before.
#[test]
fn a_cloud_two_is_looked_for_where_real_ones_answer() {
    for product in [0x018B, 0x0696] {
        let m = model(0x03F0, product);
        assert_eq!(
            (m.interface, m.usage, m.report),
            (Some(3), (0xFF90, 0x0303), 6)
        );
    }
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

// No source shows that nothing typed passes the interface of the first one's Xbox dongle. For its other dongle, audezectl
// f6dc2c5 does (`docs/PROTOCOL.md` L59-L62); for interface 5 of a Maxwell 2, audezeforlinux e158a4e (`docs/DEVICE.md` L26-L51).
#[test]
fn linux_opens_only_what_a_source_lists() {
    for m in MODELS {
        let expected = match m.products {
            // Nor does one list all of the interface of an INZONE H5, a Kraken V4 Pro, an A50 of generation 5 or an A50 X.
            // Nor of the Razer receivers with remote mode, but for the 0552. Nor of a Virtuoso MAX or an HS80 MAX.
            [
                0x4B18 | 0x0EBF | 0x0568 | 0x0B1C | 0x0B0B | 0x0550 | 0x053C | 0x0584 | 0x053A
                | 0x0555 | 0x1014 | 0x0B18 | 0x0B21 | 0x0B45 | 0x0B35 | 0x2A02 | 0x0A97 | 0x2A1A,
            ]
            // Nor of a Nova 4.
            | [0x0583, 0x0A49]
            | [0x12F2, 0x12F6] => LinuxRule::Without,
            // The `BlackShark` V3 and V3 Pro: `HeyOkay/HaloBattery` ee15d11, `docs/protocols.md` L3029-L3045.
            // `slauzinho/inzone-settings` 3806a2a, `PROTOCOL.md` L38-L47; `penguinwokrs/openinzone` 4dccfde, `docs/PROTOCOL.md`
            // L26-L34.
            [0x4B28 | 0x4B29 | 0x0FA8 | 0x0EC2 | 0x0577 | 0x057A] => LinuxRule::Interface(5),
            // `bbesli/Synapse-for-Linux` 89fac49, `docs/PROTOCOL.md` L15-L30.
            // `HeyOkay/HaloBattery` ee15d11, `docs/protocols.md`, "Razer Barracuda X Chroma".
            // The other: `leag/razer-barracuda` ba3c537, `docs/FIRMWARE_ANALYSIS.md` L100-L116.
            // `loteran/Arctis-Sound-Manager` cf5ece8, `devices/nova_pro_omni.yaml` L21-L25, `devices/nova_elite.yaml` L255-L275 and
            // `devices/gamebuds.yaml` L23-L32.
            // `ST1CKEL/HS80_Control` 7164ead8, `docs/PROTOCOL.md` L18-L25; `Sapd/HeadsetControl` 17fc34f, `corsair_virtuoso_xt.hpp` L20-L58.
            [0x0565 | 0x0574 | 0x0552 | 0x2290 | 0x0A64 | 0x0A6B]
            | [0x0A3E, 0x0A40]
            | [0x2244, 0x2270]
            | [0x230A, 0x2317] => LinuxRule::Interface(3),
            // `evyrx/blackshark-linux` a5bb564, `PROTOCOL.md` L6-L11.
            [0x057D, 0x0A5B] => LinuxRule::Interface(0),
            // `demoriaan/astro-a50-control` 97312e5, `docs/PROTOCOL.md` L9-L11; `BenStein1/OpenAstroCC` 0d5857f,
            // `evidence/hid-report-descriptor.hex`.
            [0x002C | 0x0015] => LinuxRule::Interface(6),
            // `battery-hub/battery-hub` b4062f7d, `src/main/hid/drivers/table.js` L1077-L1081.
            [0x2A08] => LinuxRule::Interface(4),
            // `Sapd/HeadsetControl` 8607b29, `corsair_void_rich.hpp` (interface 3).
            [0x0A2B, 0x1B23, 0x1B27] | [0x0A14, 0x0A16, 0x0A1A] => LinuxRule::Interface(3),
            _ => LinuxRule::Whole,
        };
        assert_eq!(m.linux_rule, expected, "{}", m.name);
    }
}

// The udev rules of the packages give access to the listed dongles and no others.
#[test]
fn the_udev_rules_name_exactly_the_listed_dongles() {
    let rules = include_str!("../../../../../packaging/linux/60-device-center-headsets.rules");
    let head = "SUBSYSTEM==\"hidraw\", KERNEL==\"hidraw*\", ";
    let mut expected: Vec<String> = Vec::new();
    for m in MODELS {
        let interface = match m.linux_rule {
            LinuxRule::Whole => String::new(),
            LinuxRule::Interface(n) => {
                // udev looks for all ATTRS of a rule on one parent, so the number is noted by a rule of its own.
                let note = format!(
                    "{head}ATTRS{{bInterfaceNumber}}==\"{n:02x}\", \
                     ENV{{DEVICE_CENTER_USB_INTERFACE}}=\"{n:02x}\""
                );
                if !expected.contains(&note) {
                    expected.push(note);
                }
                format!("ENV{{DEVICE_CENTER_USB_INTERFACE}}==\"{n:02x}\", ")
            }
            LinuxRule::Without => continue,
        };
        expected.extend(m.products.iter().map(|p| {
            format!(
                "{head}{interface}ATTRS{{idVendor}}==\"{:04x}\", ATTRS{{idProduct}}==\"{p:04x}\", \
                 TAG+=\"uaccess\"",
                m.vendor
            )
        }));
    }
    expected.sort();
    let mut lines: Vec<String> = rules
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect();
    lines.sort();
    assert_eq!(lines, expected);
}

/// Every command of these tables with what it rests on: which headsets, the command, and whether it changes something.
fn rests_on() -> Vec<(&'static str, u16, bool, crate::wire::Basis)> {
    let mut all = Vec::new();
    for s in (nova::SETTINGS.iter()).chain(nova::FIVE).chain(nova::THREE) {
        all.push(("nova", u16::from(s.command), true, s.basis));
    }
    for s in nova::SENT {
        // `10` of a Nova 5 asks for its firmware (Arctis-Sound-Manager 86ab0ef: "Four read-only queries").
        let firmware = s.command == 0x10 && s.families == [Family::NovaFive];
        let asks = [0x80, 0x32, 0x22].contains(&s.command) || firmware;
        all.push(("nova", u16::from(s.command), !asks, s.basis));
    }
    for s in addressed::SENT {
        let sets = s.name.contains("set the ");
        all.push(("later Logitech", s.feature, sets, s.basis));
    }
    for (_, list) in astro::LISTS {
        for s in *list {
            let asks = [0x54, 0x7C, 0x72, 0x68].contains(&s.id);
            all.push(("astro", u16::from(s.id), !asks, s.basis));
        }
    }
    for (product, list) in razer::LISTS {
        for s in *list {
            let name = match product {
                0x0565 => "BlackShark V2 HyperSpeed",
                0x0574 => "Barracuda X Chroma",
                0x057A => "BlackShark V3",
                _ => "razer",
            };
            all.push((name, u16::from(s.id), !s.values.is_empty(), s.basis));
        }
    }
    for list in razer_pa::LISTS {
        for s in list.sent {
            all.push(("razer_pa", u16::from(s.id), !s.values.is_empty(), s.basis));
        }
    }
    for s in razer_x::SENT {
        let (class, number) = s.command;
        let id = u16::from_be_bytes([class, number]);
        all.push(("razer_x", id, number < 0x80, s.basis));
    }
    all
}

/// What one project saw on a real headset is enough for a question. A change needs the maker's own app, recorded or read, or two
/// separate sources (H2).
#[test]
fn a_change_never_rests_on_one_run_alone() {
    // Released with 0.1.29 and older, each seen on a real one of the model: they stay until the owner says otherwise. No more come here.
    let released = [
        (
            "BlackShark V2 HyperSpeed",
            vec![0x13, 0x18, 0x19, 0x27, 0x2C, 0x66],
        ),
        ("Barracuda X Chroma", vec![0x13, 0x18, 0x19, 0x27, 0x2C]),
        // What the function key does.
        ("BlackShark V3", vec![0x6A]),
    ];
    let mut found = released.clone().map(|(name, _)| (name, Vec::new()));
    for (name, id, changes, basis) in rests_on() {
        if !(changes && matches!(basis, crate::wire::Basis::Seen(_))) {
            continue;
        }
        let Some((_, ids)) = found.iter_mut().find(|(known, _)| *known == name) else {
            panic!("{name} {id:X} is changed on the word of one project");
        };
        ids.push(id);
    }
    assert_eq!(found, released);
}

/// Of a Cloud Alpha Wireless, beside the frames of the table above.
#[test]
fn a_cloud_alpha_switches_its_voice_prompts() {
    let alpha = model(0x03F0, 0x098D);
    for (on, expected) in [
        (None, &[0x21, 0xBB, 0x09][..]),
        (Some(false), &[0x21, 0xBB, 0x13, 0]),
        (Some(true), &[0x21, 0xBB, 0x13, 1]),
    ] {
        assert_eq!(voice_prompts(alpha, on).unwrap().bytes(), expected);
    }
    assert!(voice_prompts(model(0x03F0, 0x018B), None).is_err());
    assert!(check(Family::CloudAlpha, &[0x21, 0xBB, 0x13, 2], None).is_err());
    // The sources do not agree on these.
    for command in [0x05, 0x10, 0x11] {
        assert!(check(Family::CloudAlpha, &[0x21, 0xBB, command], None).is_err());
    }
}
