//! Tests of the OPPO wire guard: the lists, and that the encoder obeys them.

use super::*;

fn refusal(command: u16, payload: &[u8]) -> Option<Refusal> {
    encode(command, 1, payload).err()
}

// Rule H2: everything we send has a second source besides BudsLink that gives the same id.
#[test]
fn every_sent_id_has_a_second_source_that_agrees() {
    let commands = SENT.iter().map(|s| (s.command, s.second, s.budslink));
    let switches = SWITCHES
        .iter()
        .map(|s| (u16::from(s.feature.id()), s.second, s.budslink));
    for (id, second, budslink) in commands.chain(switches) {
        assert!(second.agrees_id(id), "{id:#x}");
        assert!(!second.label().is_empty() && !budslink.is_empty());
        let Source::Command { url, date, .. } = second else {
            panic!("{id:#x} has no pinned source");
        };
        assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
        assert_eq!(date, "2026-12-05");
    }
}

// Typed out, so a change to the lists cannot move with the test.
#[test]
fn only_thirteen_commands_pass_and_never_one_of_the_denylist() {
    let sent: Vec<u16> = SENT.iter().map(|s| s.command).collect();
    assert_eq!(
        sent,
        [
            0x0100, 0x0103, 0x0105, 0x0106, 0x010C, 0x010D, 0x010F, 0x0124, 0x0205, 0x0403, 0x0404,
            0x0406, 0x041B
        ]
    );
    let payloads: [&[u8]; 6] = [&[], &[0], &[1], &[1, 1], &[1, 1, 1], &[3, 1, 2, 3]];
    for command in 0..=u16::MAX {
        let passes = payloads.iter().any(|p| refusal(command, p).is_none());
        assert_eq!(
            passes,
            sent.contains(&command) && ![0x0403, 0x041B].contains(&command)
        );
    }
    // ring, find, forget a paired device, delete an equalizer, spatial audio source, firmware
    for command in [0x0400, 0x040B, 0x0418, 0x041E, 0x0302, 0x0112] {
        assert!(matches!(
            refusal(command, &[1]),
            Some(Refusal::NeverSent(_))
        ));
    }
}

#[test]
fn a_known_command_with_another_payload_is_refused() {
    for (command, payload) in [
        // find my phone, power saving (restarts the earbuds), high-res audio, dual connection
        (0x0403, &[0x26, 1][..]),
        (0x0403, &[0x17, 1]),
        (0x0403, &[0x18, 1]),
        (0x0403, &[0x11, 0]),
        (0x0403, &[0x06, 2]),
        // the press-and-hold list, and a mode no model has
        (0x0404, &[2, 1, 3]),
        (0x0404, &[1, 1, 3]),
        (0x0404, &[1, 1]),
        (0x0406, &[4]),
        (0x041B, &[0xfb, 5, 6]),
        (0x041B, &[0xfb, 5, 1, 1]),
        // events that carry addresses and names of other devices
        (0x0205, &[2, 0xf1, 0xf2]),
        (0x010C, &[2, 1]),
        (0x010D, &[1, 0x26]),
        (0x010D, &[2, 0x06]),
        (0x0106, &[0]),
    ] {
        assert_eq!(refusal(command, payload), Some(Refusal::Payload(command)));
    }
}

#[test]
fn every_request_of_the_session_passes() {
    let mut requests = vec![
        Request::Handshake,
        Request::RegisterNotification,
        Request::ProductId,
        Request::Version,
        Request::Battery,
        Request::NoiseControl,
        Request::EqPreset,
        Request::BassLevel,
    ];
    for m in &OPPO_MODELS {
        requests.push(Request::FeatureSwitches(m.features));
        requests.extend(m.noise.iter().map(|n| Request::SetNoiseControl(n.set)));
        requests.extend(m.eq_presets.iter().map(|(_, id)| Request::SetEqPreset(*id)));
    }
    requests.extend((-5..=5).map(Request::SetBassLevel));
    requests.extend(
        SWITCHES
            .iter()
            .map(|s| Request::SetFeatureSwitch(s.feature, true)),
    );
    for r in requests {
        assert!(r.encode(1).is_ok(), "{r:?}");
    }
}

// docs/oppo-id-audit.md, "What is off".
#[test]
fn what_cannot_be_confirmed_is_read_only() {
    for m in &OPPO_MODELS {
        let all = m.product_id == 0x20_0005;
        let off = |r: &Request| write_off(m, r).is_some();
        assert_eq!(off(&Request::SetEqPreset(0)), all, "{}", m.name);
        assert_eq!(off(&Request::SetNoiseControl(&[1])), all, "{}", m.name);
        for f in Feature::ALL {
            let read_only = all || matches!(f, Feature::HighRes | Feature::DualConnection);
            assert_eq!(
                off(&Request::SetFeatureSwitch(f, true)),
                read_only,
                "{}",
                m.name
            );
        }
        assert!(!off(&Request::FeatureSwitches(m.features)) && !off(&Request::Battery));
    }
}

// Rule H1: an unguarded builder must not be reachable from a session.
#[test]
fn the_unguarded_builder_is_private_to_the_module() {
    let source = include_str!("../frame.rs");
    assert!(source.contains("pub(super) fn assemble(") && !source.contains("pub fn assemble("));
}
