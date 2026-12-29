//! Tests of the lists themselves: every row has its sources, and no two rows contradict.

use super::*;

// Every second source confirms the sub-id too, not only the opcode.
#[test]
fn every_second_source_confirms_the_sub_id() {
    for c in SENT_COMMANDS {
        assert!(
            !matches!(c.second, Source::Gadgetbridge { sub: None, .. }),
            "{c:?}: the second source names the opcode only"
        );
    }
}

// Rule "every id we send needs a second source besides BudsLink": each entry's second source is
// Gadgetbridge (or a capture) and gives the same opcode and, where it shows one, the same sub-id.
#[test]
fn every_sent_command_has_a_second_source_that_agrees() {
    for c in SENT_COMMANDS {
        let label = format!(
            "{:?} {:?} {:#04x} {:#04x}",
            c.dialect, c.kind, c.opcode, c.sub
        );
        assert!(!c.budslink.is_empty(), "{label} has no BudsLink name");
        assert!(
            matches!(
                c.second,
                Source::Gadgetbridge { .. } | Source::DerivedDoc { .. } | Source::Observed { .. }
            ),
            "{label}: a Sony command's second source is Gadgetbridge, a derived-doc or a capture"
        );
        assert!(
            c.second.agrees(c.opcode, Some(c.sub)),
            "{label} ({}): {} gives a different value",
            c.budslink,
            c.second.label()
        );
        if let Source::Gadgetbridge { sub, name, .. } = c.second {
            assert!(!name.is_empty(), "{label}: second source has no name");
            assert_eq!(sub, Some(c.sub), "{label}");
        }
        // A derived-doc names the file and lines, a pinned URL and the date it was read.
        if let Source::DerivedDoc {
            name,
            url,
            at,
            date,
            sub,
            ..
        } = c.second
        {
            assert!(
                !name.is_empty() && !at.is_empty(),
                "{label}: derived-doc has no name or lines"
            );
            assert!(
                url.starts_with("https://") && url.contains("/blob/") && url.contains("#L"),
                "{label}: derived-doc url {url} is not a pinned file with a line anchor"
            );
            // 2026-12-21: the ten-band equalizer and adaptive-ambient rows (Sony-Sound-Studio).
            // 2026-12-21: the noise-control read of type 0x16.
            // 2026-12-22: the power-off timer read of type 0x04.
            // 2026-12-28: the settings a device lists itself.
            // 2026-12-25: voice notifications 0x01 and the noise-control write of type 0x16.
            assert!(
                matches!(
                    date,
                    "2026-12-01" | "2026-12-21" | "2026-12-22" | "2026-12-25" | "2026-12-28"
                ),
                "{label}: {date}"
            );
            assert_eq!(sub, c.sub, "{label}");
        }
        if let Source::Observed { capture } = c.second {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            assert!(
                root.join(capture).is_file(),
                "{label}: capture {capture} is not committed"
            );
        }
    }
}

#[test]
fn the_lists_have_no_duplicates_and_do_not_overlap() {
    let mut sent = BTreeSet::new();
    for c in SENT_COMMANDS {
        assert!(sent.insert(key(c)), "duplicate sent command {c:?}");
    }
    let mut disabled = BTreeSet::new();
    for d in DISABLED_COMMANDS {
        let k = (d.dialect as u8, kind_byte(d.kind), d.opcode, d.sub);
        assert!(disabled.insert(k), "duplicate disabled command {d:?}");
        assert!(!sent.contains(&k), "{d:?} is both sent and disabled");
        assert!(!d.reason.is_empty() && !d.budslink.is_empty() && !d.others.is_empty());
    }
    for n in NEVER_SENT {
        assert!(!n.name.is_empty() && !n.source.is_empty());
        for dialect in DIALECTS {
            if !n.scope.covers(dialect) {
                continue;
            }
            for c in SENT_COMMANDS {
                assert!(
                    !(c.dialect == dialect
                        && c.kind == n.kind
                        && c.opcode == n.opcode
                        && n.sub.is_none_or(|s| s == c.sub)),
                    "{} ({:#04x}) is on the denylist and is also sent",
                    n.name,
                    n.opcode
                );
            }
            for d in DISABLED_COMMANDS {
                assert!(
                    !(d.dialect == dialect
                        && d.kind == n.kind
                        && d.opcode == n.opcode
                        && n.sub.is_none_or(|s| s == d.sub)),
                    "{} ({:#04x}) is on the denylist and is also on the disabled list",
                    n.name,
                    n.opcode
                );
            }
        }
    }
}
