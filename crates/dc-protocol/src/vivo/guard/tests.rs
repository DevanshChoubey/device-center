use super::super::models::{VIVO_MODELS, model_by_name};
use super::*;

fn model(name: &str) -> &'static VivoModel {
    model_by_name(name).unwrap()
}

fn pinned(source: &Source, command: u16) -> &'static str {
    let Source::Command { url, date, .. } = *source else {
        panic!("{command:#x} has no pinned source");
    };
    assert!(source.agrees_id(command), "{command:#x}");
    assert!(url.contains("/blob/") && url.contains("#L"), "{url}");
    assert!(
        ["2026-12-21", "2026-12-25", "2026-12-30"].contains(&date),
        "{date}"
    );
    url.split("/blob/").next().unwrap()
}

// Rule H2.
#[test]
fn every_sent_id_has_two_projects_that_agree() {
    for s in SENT {
        assert_ne!(s.what, "");
        let [a, b] = &s.sources;
        assert_ne!(pinned(a, s.command), pinned(b, s.command));
    }
}

fn three() -> Option<Named> {
    Named::from_greeting(&[0, 3, 3, 1])
}

fn tried(model: &VivoModel) -> bool {
    model.profile.generation.control_version().is_some()
}

/// The changes a model takes, as the guard lets them through once its greeting named a version.
fn changes(model: &VivoModel) -> Vec<(u16, Vec<u8>)> {
    let mut passed = Vec::new();
    for command in [0x0103, 0x0118, 0x0130, 0x0151] {
        for a in 0..=u8::MAX {
            if encode_named(model, three(), command, &[a], false).is_ok() {
                passed.push((command, vec![a]));
            }
            for b in 0..=u8::MAX {
                if encode_named(model, three(), command, &[a, b], false).is_ok() {
                    passed.push((command, vec![a, b]));
                }
            }
        }
        for a in 0..=3 {
            for b in 0..=u8::MAX {
                for c in 0..=u8::MAX {
                    if encode_named(model, three(), command, &[a, b, c], false).is_ok() {
                        passed.push((command, vec![a, b, c]));
                    }
                    assert!(encode_named(model, three(), command, &[a, b, c, 0], false).is_err());
                }
            }
        }
    }
    passed
}

// Rule H2, as the owner changed it on 2026-12-25: a change rests on the maker's own app, or on two
// separate projects where that says nothing. Neither fails.
#[test]
fn every_change_a_model_takes_has_its_evidence() {
    for w in writes() {
        assert_eq!(
            w.basis.lacks(w.command),
            None,
            "{} {:#x}",
            w.model,
            w.command
        );
        match &w.basis {
            Basis::Official { read_in, .. } => {
                pinned(read_in, w.command);
            }
            Basis::Seen(run) => {
                assert_eq!(w.untried, None, "{}", w.model);
                pinned(run, w.command);
            }
            Basis::Separate(sources) => {
                assert_eq!(w.untried, None, "{}", w.model);
                for source in sources {
                    pinned(source, w.command);
                }
            }
        }
        assert_ne!(w.payload, "");
    }
    for m in VIVO_MODELS {
        let mut taken: Vec<u16> = changes(m).into_iter().map(|(c, _)| c).collect();
        taken.dedup();
        let mut proven: Vec<u16> = writes()
            .filter(|w| w.model == m.name)
            .map(|w| w.command)
            .collect();
        proven.sort_unstable();
        assert_eq!(taken, proven, "{}", m.name);
    }
}

// Typed out, so a change to the table cannot move with the test.
// provenance: derived-doc: the payloads of each model in docs/vivo-id-audit.md ("Changes"), from the
// projects at the commits on `WRITES`, read 2026-12-21
#[test]
fn each_model_takes_only_the_payloads_seen_on_it() {
    let one = |command: u16, values: &[u8]| -> Vec<(u16, Vec<u8>)> {
        values.iter().map(|v| (command, vec![*v])).collect()
    };
    let fixed = |tail: &[u8]| -> Vec<(u16, Vec<u8>)> {
        (0..=2)
            .map(|mode| (0x0130, [&[mode], tail].concat()))
            .collect()
    };
    let mut levels = Vec::new();
    for mode in 0..=2 {
        for level in [0, 1, 2, 3, 5, 6, 7] {
            for transparency in [1, 2] {
                levels.push((0x0130, vec![mode, level, transparency]));
            }
        }
    }
    assert_eq!(
        changes(model("vivo TWS Air3 Pro")),
        [
            one(0x0103, &[0, 1]),
            one(0x0118, &[0, 1, 2, 3, 5]),
            fixed(&[4, 0]),
            one(0x0151, &[0, 1])
        ]
        .concat()
    );
    assert_eq!(
        changes(model("vivo TWS 3e")),
        [
            one(0x0103, &[0, 1]),
            one(0x0118, &[0, 1, 2, 3, 5]),
            fixed(&[3])
        ]
        .concat()
    );
    assert_eq!(
        changes(model("vivo TWS 4")),
        [
            one(0x0103, &[0, 1]),
            one(0x0118, &[0, 1, 2, 3, 5]),
            levels.clone(),
            one(0x0151, &[0, 1])
        ]
        .concat()
    );
    assert_eq!(
        changes(model("vivo TWS 5")),
        [
            one(0x0103, &[0, 1]),
            one(0x0118, &[0, 1, 2, 3, 5]),
            levels.clone(),
            one(0x0151, &[0, 1])
        ]
        .concat()
    );
    assert_eq!(
        changes(model("vivo TWS 5 Hi-Fi")),
        [
            one(0x0103, &[0, 1]),
            one(0x0118, &[0, 1, 2, 3, 5, 0x0B]),
            levels,
            one(0x0151, &[0, 1])
        ]
        .concat()
    );
}

// A model that no project here was built for is sent its greeting, and nothing else until the
// answer named a version: a wrong or unknown version means nothing goes out.
#[test]
fn a_listed_model_gets_only_the_greeting_until_it_names_a_version() {
    for m in VIVO_MODELS.iter().filter(|m| !tried(m)) {
        for s in SENT {
            for payload in [&[][..], &[0], &[1], &[0, 1, 1]] {
                let got = encode(m, s.command, payload, false);
                if s.command == 0x0300 && payload.is_empty() {
                    assert_eq!(got.unwrap(), [0xFF, 4, 0, 0, 0, 0x0A, 3, 0]);
                } else {
                    assert!(got.is_err(), "{} {:#06x}", m.name, s.command);
                }
            }
            assert!(encode_named(m, three(), s.command, &[], true).is_err());
        }
    }
}

// provenance: derived-doc: champlus/vivo-tws-mac docs/PROTOCOL.md L52-L54 at 1069d84 and
// 2643189158/vivo-tws3pro-ksu 45-GAIA command table L234 at 144941a (both from a real TWS 3 Pro),
// read 2026-12-30
#[test]
fn only_a_successful_answer_with_version_three_or_four_names_one() {
    for s in &VERSION_SOURCES {
        pinned(s, 0x0300);
    }
    for bad in [
        &[][..],
        &[0],
        &[1, 3, 3, 1],
        &[0, 1, 3, 1],
        &[0, 2, 3, 1],
        &[0, 5, 3, 1],
    ] {
        assert_eq!(Named::from_greeting(bad), None, "{bad:?}");
    }
    let m = model("iQOO TWS 2");
    for version in [3, 4] {
        let named = Named::from_greeting(&[0, version, 3, 1]);
        assert_eq!(
            encode_named(m, named, 0x0207, &[], false).unwrap(),
            [0xFF, version, 0, 0, 0, 0x1B, 2, 7]
        );
        assert_eq!(
            encode_named(m, named, 0x0151, &[1], false).unwrap(),
            [0xFF, version, 0, 1, 0, 0x1B, 1, 0x51, 1]
        );
    }
    // a tried model keeps what was seen on it, whatever its greeting named
    let four = Named::from_greeting(&[0, 4, 3, 1]);
    assert_eq!(
        encode_named(model("vivo TWS 4"), four, 0x0230, &[], false).unwrap()[1],
        3
    );
}

// The changes of a listed model are exactly the settings the maker's list gives it.
#[test]
fn a_listed_model_takes_what_the_list_gives_it_and_nothing_else() {
    for m in VIVO_MODELS.iter().filter(|m| !tried(m)) {
        let commands: Vec<u16> = {
            let mut all: Vec<u16> = changes(m).into_iter().map(|(c, _)| c).collect();
            all.dedup();
            all
        };
        let p = m.profile;
        let expected: Vec<u16> = [
            (0x0103, p.wear),
            (0x0118, !p.presets.is_empty()),
            (0x0130, p.noise),
            (0x0151, p.game_mode),
        ]
        .into_iter()
        .filter_map(|(command, has)| has.then_some(command))
        .collect();
        assert_eq!(commands, expected, "{}", m.name);
    }
    let presets = |name: &str| -> Vec<u8> {
        changes(model(name))
            .into_iter()
            .filter(|(c, _)| *c == 0x0118)
            .map(|(_, p)| p[0])
            .collect()
    };
    assert_eq!(presets("vivo TWS 2"), [0, 1, 2, 3]);
    assert_eq!(presets("vivo TWS A1"), [0, 1, 2, 3]);
    assert_eq!(presets("vivo TWS Air3"), [0, 1, 2, 3, 5]);
    // only a community list says that these tables have 5 or 11
    assert_eq!(presets("iQOO TWS 1i"), [0, 1, 2, 3]);
    assert_eq!(presets("vivo TWS 5 Pro"), [0, 1, 2, 3]);
    assert_eq!(presets("vivo TWS 1"), [] as [u8; 0]);
    // only the mode of noise control: three bytes, never two
    let m = model("vivo TWS 3 Pro");
    assert!(encode_named(m, three(), 0x0130, &[0, 3], false).is_err());
    assert!(encode_named(m, three(), 0x0130, &[0, 3, 1, 0], false).is_err());
    assert!(encode_named(m, three(), 0x0130, &[3, 3, 1], false).is_err());
    // headphones are not asked for a battery or for where earbuds are
    for name in ["vivo Headphones", "iQOO Headphones"] {
        for command in [0x0207, 0x020D] {
            assert!(encode_named(model(name), three(), command, &[], false).is_err());
        }
    }
}

#[test]
fn only_sixteen_commands_pass_at_all() {
    let mut passed = Vec::new();
    for command in 0..=u16::MAX {
        // every one-byte payload on the models tried on hardware; on the 38 others, which the same
        // lists decide, the empty one and the two switch values
        let any = VIVO_MODELS.iter().any(|m| {
            let mut bytes = if tried(m) { 0..=u8::MAX } else { 0..=1 };
            encode_named(m, three(), command, &[], false).is_ok()
                || encode_named(m, three(), command, &[], true).is_ok()
                || bytes.any(|a| encode_named(m, three(), command, &[a], false).is_ok())
        });
        if any {
            passed.push(command);
        }
    }
    // `0130` never passes with fewer than two bytes; the test above covers it.
    let expected = [
        0x0103, 0x0118, 0x0151, 0x0202, 0x0203, 0x0204, 0x0205, 0x0206, 0x0207, 0x020D, 0x0218,
        0x021B, 0x0230, 0x0251, 0x0300,
    ];
    assert_eq!(passed, expected);
    assert_eq!(SENT.len(), 16);
}

#[test]
fn the_denied_commands_are_refused_by_name() {
    let m = model("vivo TWS 4");
    let denied: Vec<u16> = NEVER_SENT.iter().map(|n| n.command).collect();
    assert_eq!(
        denied,
        [
            0x0102, 0x010C, 0x0120, 0x0131, 0x0139, 0x013E, 0x014A, 0x014C, 0x014D, 0x0150, 0x0152,
            0x0153, 0x0157, 0x0215, 0x021C, 0x0220, 0x0249, 0x0509,
        ]
    );
    for n in NEVER_SENT {
        assert!(!SENT.iter().any(|s| s.command == n.command));
        assert_eq!(
            encode(m, n.command, &[1], false),
            Err(Refusal::NeverSent(n.name))
        );
    }
    assert_eq!(encode(m, 0x0003, &[], false), Err(Refusal::NotListed(3)));
}

// The frame version belongs to the request and the generation.
// provenance: derived-doc: HyperEars docs/vivo-tws-air3-pro-protocol.md L19-L22 at 4b5ab1a (Air3
// Pro); ex1side/vivo-tws crates/proto/src/commands.rs L125-L180 at 1394938 (TWS 4); Star-ZER0
// handmade/vivo-Protocol.txt L7, L16 and L20 at 7c5c566 (version 4); read 2026-12-21
#[test]
fn the_frame_version_follows_the_generation() {
    let bytes = |name: &str, command, payload: &[u8], registration| {
        encode(model(name), command, payload, registration).unwrap()
    };
    let air3 = "vivo TWS Air3 Pro";
    assert_eq!(
        bytes(air3, 0x0300, &[], false),
        [0xFF, 4, 0, 0, 0, 0x0A, 3, 0]
    );
    assert_eq!(
        bytes(air3, 0x0207, &[], false),
        [0xFF, 4, 0, 0, 0, 0x1B, 2, 7]
    );
    assert_eq!(
        bytes(air3, 0x0230, &[], false),
        [0xFF, 3, 0, 0, 0, 0x1B, 2, 0x30]
    );
    assert_eq!(
        bytes(air3, 0x0130, &[0, 4, 0], false),
        [0xFF, 3, 0, 3, 0, 0x1B, 1, 0x30, 0, 4, 0]
    );
    // Game mode on it: WearEars 10857e8 VivoGaiaClient.java L403-L409 (version 3, one byte), read
    // 2026-12-25
    assert_eq!(
        bytes(air3, 0x0151, &[1], false),
        [0xFF, 3, 0, 1, 0, 0x1B, 1, 0x51, 1]
    );
    assert_eq!(
        bytes(air3, 0x0251, &[], false),
        [0xFF, 3, 0, 0, 0, 0x1B, 2, 0x51]
    );
    let tws4 = "vivo TWS 4";
    assert_eq!(
        bytes(tws4, 0x0203, &[], true),
        [0xFF, 4, 0, 0, 0, 0x1B, 2, 3]
    );
    assert_eq!(
        bytes(tws4, 0x0203, &[], false),
        [0xFF, 3, 0, 0, 0, 0x1B, 2, 3]
    );
    let tws5 = "vivo TWS 5";
    assert_eq!(
        bytes(tws5, 0x0230, &[0], false),
        [0xFF, 4, 0, 1, 0, 0x1B, 2, 0x30, 0]
    );
    assert_eq!(
        bytes(tws5, 0x0130, &[0, 3, 1], false),
        [0xFF, 4, 0, 3, 0, 0x1B, 1, 0x30, 0, 3, 1]
    );
    // The level "bus" with voices let in: NativeComplements bfd9958 VivoEarbuds.java L24-L34, L66,
    // L83 and L149-L167, read 2026-12-25
    assert_eq!(
        bytes(tws5, 0x0130, &[0, 7, 2], false),
        [0xFF, 4, 0, 3, 0, 0x1B, 1, 0x30, 0, 7, 2]
    );
    // The three the maker's app gives the TWS 5: one byte each, in the version its noise control was
    // run with. The questions have none.
    for (command, payload) in [
        (0x0118, &[5][..]),
        (0x0151, &[1]),
        (0x0103, &[0]),
        (0x0218, &[]),
        (0x0251, &[]),
        (0x0203, &[]),
        (0x020D, &[]),
    ] {
        let [hi, lo] = u16::to_be_bytes(command);
        let len = u8::try_from(payload.len()).unwrap();
        let frame = [&[0xFF, 4, 0, len, 0, 0x1B, hi, lo][..], payload].concat();
        assert_eq!(bytes(tws5, command, payload, false), frame);
    }
    // a generation's question is not another's
    assert!(encode(model(tws4), 0x0230, &[0], false).is_err());
    assert!(encode(model(tws5), 0x0230, &[], false).is_err());
    // reports are asked for only where a project did
    assert!(encode(model(air3), 0x0202, &[], true).is_err());
    assert!(encode(model(tws5), 0x0202, &[], true).is_err());
}

// Rule H1: an unguarded builder must not be reachable from a session.
#[test]
fn the_unguarded_builder_is_private_to_the_module() {
    let source = include_str!("../frame.rs");
    assert!(source.contains("pub(super) fn assemble(") && !source.contains("pub fn assemble("));
}
