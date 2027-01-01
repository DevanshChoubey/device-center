//! Tests of the OPPO wire guard: the lists, and that the encoder obeys them.

use super::official::tests::typed as listed_by_maker;
use super::two_sources::tests::typed as agreed;
use super::*;
use crate::oppo::models::OPPO_MODELS;

fn refusal(command: u16, payload: &[u8]) -> Option<Refusal> {
    encode(command, 1, payload).err()
}

/// Whether the tables typed out from the sources have the change `request` makes on `m`: the maker's own
/// list, or two public sources.
fn typed(m: &OppoModel, request: &Request) -> bool {
    agreed(m, request) || listed_by_maker(m, request)
}

// Rule H2: everything we send has a second source besides BudsLink that gives the same id.
#[test]
fn every_sent_id_has_a_second_source_that_agrees() {
    let commands = SENT.iter().map(|s| (s.command, s.second, s.budslink));
    let switches = SWITCHES
        .iter()
        .map(|s| (u16::from(s.feature.id()), s.second, s.budslink));
    let functions = FUNCTIONS
        .iter()
        .map(|f| (u16::from(f.function), f.second, f.first));
    for (id, second, budslink) in commands.chain(switches).chain(functions) {
        assert!(second.agrees_id(id), "{id:#x}");
        assert!(!second.label().is_empty() && !budslink.is_empty());
        let Source::Command { url, date, .. } = second else {
            panic!("{id:#x} has no pinned source");
        };
        assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
        assert_eq!(date, "2026-12-17");
    }
}

// The extra sources name the ids of the lists, at a pinned line, and never the file the row already
// has as its second source.
#[test]
fn the_extra_sources_agree_and_are_not_the_second_source_again() {
    let commands = MORE_COMMANDS.iter().map(|m| {
        let row = SENT.iter().find(|s| s.command == m.id).map(|s| s.second);
        (m, row)
    });
    let switches = MORE_SWITCHES.iter().map(|m| {
        let row = SWITCHES
            .iter()
            .find(|s| u16::from(s.feature.id()) == m.id)
            .map(|s| s.second);
        (m, row)
    });
    for (more, second) in commands.chain(switches) {
        assert!(more.source.agrees_id(more.id), "{:#x}", more.id);
        let (Source::Command { url, date, .. }, Some(Source::Command { url: second, .. })) =
            (more.source, second)
        else {
            panic!("{:#x} has no row or no pinned source", more.id);
        };
        assert!(url.contains("/blob/") && url.contains("#L") && !url.contains("BudsLink"));
        assert_eq!(date, "2026-12-21");
        let file = |u: &'static str| {
            let (path, _) = u.split_once("#L").unwrap();
            let (repo, path) = path.split_once("/blob/").unwrap();
            (repo, path.split_once('/').unwrap().1)
        };
        assert_ne!(file(url), file(second), "{:#x}", more.id);
    }
}

// Typed out: which writes a second origin gives with their payload, besides BudsLink and the row's
// second source. provenance: derived-doc, the sources of each row (docs/oppo-id-audit.md "Extra
// sources"). Find my earbuds is not among them: its byte comes from one reading of the maker's app.
#[test]
fn five_writes_have_their_payload_from_both_makers_apps() {
    let with_payload = |id: u16, origin: Origin| {
        MORE_COMMANDS
            .iter()
            .any(|m| m.id == id && m.origin == origin && m.gives == Gives::Payload)
    };
    let writes: Vec<u16> = SENT
        .iter()
        .map(|s| s.command)
        .filter(|c| with_payload(*c, Origin::HeyMelody) && with_payload(*c, Origin::RealmeLink))
        .collect();
    assert_eq!(writes, [0x0401, 0x0403, 0x0404, 0x0406, 0x041B]);
    let id_only: Vec<u16> = SENT
        .iter()
        .map(|s| s.command)
        .filter(|c| {
            !MORE_COMMANDS
                .iter()
                .any(|m| m.id == *c && m.gives == Gives::Payload)
        })
        .collect();
    assert_eq!(id_only, [0x0112, 0x0205, 0x0400]);
    // every command and every switch has at least one
    assert!(
        SENT.iter()
            .all(|s| MORE_COMMANDS.iter().any(|m| m.id == s.command))
    );
    assert!(SWITCHES.iter().all(|s| {
        let id = u16::from(s.feature.id());
        MORE_SWITCHES.iter().any(|m| m.id == id)
    }));
}

// provenance: derived-doc, Omega-Destroyer/PairFree data/oneplus/emulator_vectors.json at 0ebba78
// (HeyMelody 117.6.6, unmodified, to a made-up Buds Pro 2; not a hardware capture): the frames at
// L114-125, L135-146, L156-181 and L191-202.
#[test]
fn the_frames_of_the_makers_app_are_the_ones_the_guard_builds() {
    let frames: [(u16, u8, &[u8], &[u8]); 10] = [
        (
            0x0401,
            17,
            &[1, 1, 1, 2, 6],
            &[0xaa, 0x0c, 0, 0, 1, 4, 0x11, 5, 0, 1, 1, 1, 2, 6],
        ),
        (
            0x0401,
            19,
            &[1, 2, 1, 2, 5],
            &[0xaa, 0x0c, 0, 0, 1, 4, 0x13, 5, 0, 1, 2, 1, 2, 5],
        ),
        (
            0x0404,
            21,
            &[1, 1, 4],
            &[0xaa, 0x0a, 0, 0, 4, 4, 0x15, 3, 0, 1, 1, 4],
        ),
        (
            0x0404,
            23,
            &[1, 1, 2],
            &[0xaa, 0x0a, 0, 0, 4, 4, 0x17, 3, 0, 1, 1, 2],
        ),
        (0x0406, 25, &[3], &[0xaa, 8, 0, 0, 6, 4, 0x19, 1, 0, 3]),
        (0x0406, 27, &[2], &[0xaa, 8, 0, 0, 6, 4, 0x1b, 1, 0, 2]),
        (0x0406, 29, &[1], &[0xaa, 8, 0, 0, 6, 4, 0x1d, 1, 0, 1]),
        (0x0406, 31, &[0], &[0xaa, 8, 0, 0, 6, 4, 0x1f, 1, 0, 0]),
        (
            0x0403,
            33,
            &[6, 1],
            &[0xaa, 9, 0, 0, 3, 4, 0x21, 2, 0, 6, 1],
        ),
        (
            0x0403,
            35,
            &[6, 0],
            &[0xaa, 9, 0, 0, 3, 4, 0x23, 2, 0, 6, 0],
        ),
    ];
    for (command, seq, payload, frame) in frames {
        assert_eq!(encode(command, seq, payload).unwrap(), frame);
    }
}

/// A change of the bass, in the range all but one source gives (-5 to 5).
fn set_bass(level: i8, tone: Option<Tone>) -> Request {
    let range = BassRange::new(-5, 5).unwrap();
    Request::SetBass { range, level, tone }
}

// provenance: derived-doc, realme-buds-control buds/protocol.py L301-303 at e095201 and PairFree 629c134
// `docs/oneplus/PROTOCOL.md` L255: a fourth byte, 1 to 3, says which of three levels. The range is the earbuds' own: an owner's
// Nord Buds 3 Pro reports -10 to 10 (GazzasaurusRex/oneplus-buds-omarchy b85229d). Until 2026-12-29 no fourth byte left.
#[test]
fn a_bass_change_needs_a_range_that_makes_sense_and_one_of_three_tones() {
    for payload in [
        &[0xFB, 5, 3][..],
        &[0xF6, 10, 0xF6],
        &[0xFB, 5, 3, 1],
        &[0xFB, 5, 0xFB, 2],
        &[0xFB, 5, 5, 3],
    ] {
        assert_eq!(refusal(0x041B, payload), None, "{payload:?}");
    }
    for payload in [
        // no such tone, a level outside, a range upside down, empty, without 0 or wider than anybody has seen
        &[0xFB, 5, 3, 0][..],
        &[0xFB, 5, 3, 4],
        &[0xFB, 5, 6, 1],
        &[0xFB, 5, 0xFA],
        &[5, 0xFB, 0],
        &[0, 0, 0],
        &[1, 5, 3],
        &[0xFB, 0xFF, 0xFE],
        &[0xF5, 10, 0],
        &[0xF6, 11, 0],
        &[0x80, 0x7F, 0],
        &[0xFB, 5],
        &[0xFB, 5, 1, 1, 1],
    ] {
        assert_eq!(
            refusal(0x041B, payload),
            Some(Refusal::Payload(0x041B)),
            "{payload:?}"
        );
    }
}

// A change goes out in the form the model has, and to no model whose maker's list does not name a bass.
#[test]
fn the_bass_is_changed_in_the_form_of_the_model() {
    for m in crate::oppo::models::all_models() {
        let one = write_off(m, &set_bass(1, None)).is_none();
        let three = write_off(m, &set_bass(1, Some(Tone::Low))).is_none();
        let want = match m.bass() {
            // The Buds Wireless 3 of `200005` are only read.
            Some(Bass::Level) => (m.product_id != 0x20_0005, false),
            Some(Bass::Tones) => (false, true),
            None => (false, false),
        };
        assert_eq!((one, three), want, "{} {:06X}", m.name, m.product_id);
    }
}

// Bit 38 of the earbuds' own list. An answer that ends before it says nothing: a real Buds Air 5's ends at bit 31.
#[test]
fn the_bass_is_not_changed_where_the_earbuds_do_not_list_it() {
    for id in [0x06_5414, 0x06_3C12] {
        let m = crate::oppo::models::model_by_product_id(id).unwrap();
        let tone = (m.bass() == Some(Bass::Tones)).then_some(Tone::High);
        let set = set_bass(1, tone);
        assert_eq!(write_off_on_link(m, &set, None), None);
        assert_eq!(write_off_on_link(m, &set, Some(&caps(&[38]))), None);
        assert_eq!(
            write_off_on_link(m, &set, Some(&caps(&[7, 41]))),
            Some(NOT_LISTED)
        );
        let short = Capabilities::from_reply(&[0x00, 0xBF, 0x0F, 0x5A, 0x00]).unwrap();
        assert_eq!(write_off_on_link(m, &set, Some(&short)), None);
    }
}

// Typed out, so a change to the lists cannot move with the test. The gesture read and write
// (`0x0108`, `0x0401`) joined in their own change (rule H4). The custom equalizer list (`0x0122`, read
// only: `0x0418` stays never sent) joined with the hearing profile switch, whose new `Feature` forces
// an arm in every crate, so that change also carries their reads; `docs/oppo-id-audit.md` names the
// sources. The dual connection list (`0x0112`) and find my earbuds (`0x0400`) left the denylist and
// joined in their own change (rule H4): the scrubber masks the list's names and addresses,
// and find is sent only after a confirmation (rule A4). The phone-state frame the maker's app sends
// after the dual connection switch (`0x0413`) has one source for its payload, so it is never sent.
// The time answer (`0x8500`) is an answer, not a request: it is on `ANSWERED` only.
#[test]
fn only_nineteen_commands_pass_and_never_one_of_the_denylist() {
    let sent: Vec<u16> = SENT.iter().map(|s| s.command).collect();
    assert_eq!(
        sent,
        [
            0x0100, 0x0103, 0x0105, 0x0106, 0x0108, 0x010C, 0x010D, 0x010F, 0x0112, 0x0122, 0x0124,
            0x012C, 0x0205, 0x0400, 0x0401, 0x0403, 0x0404, 0x0406, 0x041B
        ]
    );
    let payloads: [&[u8]; 6] = [&[], &[0], &[1], &[1, 1], &[1, 1, 1], &[3, 1, 2, 3]];
    for command in 0..=u16::MAX {
        let passes = payloads.iter().any(|p| refusal(command, p).is_none());
        assert_eq!(
            passes,
            sent.contains(&command) && ![0x0401, 0x0403, 0x041B].contains(&command)
        );
    }
    // forget a paired device, delete an equalizer, spatial audio source, firmware, the phone state
    // after the dual connection switch, unpair through the device manager
    for command in [0x040B, 0x0418, 0x041E, 0x0302, 0x0413, 0x0429] {
        assert!(matches!(
            refusal(command, &[1]),
            Some(Refusal::NeverSent(_))
        ));
    }
}

// Find my earbuds goes out as `01` (start) or `00` (stop) alone: no side byte, as the private notes
// (derived-private: PN-OPPO-420), Omega-Destroyer/PairFree `docs/oneplus/PROTOCOL.md:122` ("one
// boolean byte", 46e760b) and BudsLink `setFindBuds` (opoBudsSocket.js:987-994) send it. The dual
// connection list goes out with no payload (PN-OPPO-415; BudsLink `_getMultiConnectInfo` :996-998).
#[test]
fn find_and_the_dual_connection_list_pass_only_with_their_bytes() {
    assert!(refusal(0x0400, &[0x01]).is_none());
    assert!(refusal(0x0400, &[0x00]).is_none());
    assert!(refusal(0x0112, &[]).is_none());
    for (command, payload) in [
        (0x0400, &[][..]),
        (0x0400, &[0x02]),
        (0x0400, &[0x01, 0x01]),
        (0x0400, &[0x01, 0x02]),
        (0x0112, &[0x00]),
        (0x0112, &[0x02, 0x01]),
    ] {
        assert_eq!(refusal(command, payload), Some(Refusal::Payload(command)));
    }
}

#[test]
fn a_known_command_with_another_payload_is_refused() {
    for (command, payload) in [
        // find my phone, power saving (restarts the earbuds), high-res audio (an accepted write
        // restarts the link, derived-private: PN-OPPO-423); dual connection `11` passes
        // (its writes are still refused where `OFF` says so), but not with a value other than 0 or 1
        (0x0403, &[0x26, 1][..]),
        (0x0403, &[0x17, 1]),
        (0x0403, &[0x18, 1]),
        (0x0403, &[0x18, 0]),
        (0x0403, &[0x11, 2]),
        (0x0403, &[0x06, 2]),
        // the press-and-hold list, and a mode no model has
        (0x0404, &[2, 1, 3]),
        (0x0404, &[1, 1, 3]),
        (0x0404, &[1, 1]),
        (0x0406, &[4]),
        (0x041B, &[0xfb, 5, 6]),
        (0x041B, &[0xfb, 5, 1, 4]),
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
    requests.extend((-5..=5).map(|level| set_bass(level, None)));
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
            // The hearing profile: only the Buds Air 7 Pro's owner line names it among these
            // (derived-private: PN-OPPO-253; the Buds 4's names no feature, PN-OPPO-257). Two public sources
            // open it on the Buds 4 (`two_sources`).
            let hearing = f == Feature::HearingProfile
                && m.product_id != 0x06_4C12
                && !typed(m, &Request::SetFeatureSwitch(f, true));
            let read_only =
                all || hearing || matches!(f, Feature::HighRes | Feature::DualConnection);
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

const NORD4: u32 = 0x06_7014;
const NORD4_PRO: u32 = 0x06_6814;

fn nord4(id: u32) -> &'static OppoModel {
    crate::oppo::models::NORD4_MODELS
        .iter()
        .find(|m| m.product_id == id)
        .unwrap()
}

// The Nord Buds 4 and 4 Pro add no command, switch or payload rule: every request their rows make
// already passes (rule H4). The frames are typed out from derived-private: PN-OPPO-30 (the noise
// SET, preset select, switch write and switch read) and the frame layout (PN-OPPO-28), with seq 1.
#[test]
fn nord_requests_pass_with_their_bytes() {
    for id in [NORD4, NORD4_PRO] {
        let m = nord4(id);
        assert!(Request::FeatureSwitches(m.features).encode(1).is_ok());
        for n in m.noise {
            assert!(Request::SetNoiseControl(n.set).encode(1).is_ok(), "{n:?}");
        }
        for (_, preset) in m.eq_presets {
            assert!(Request::SetEqPreset(*preset).encode(1).is_ok());
        }
        // A switch that is read only on every model (`OFF`) is not on `SWITCHES` either: high-res
        // audio. Dual connection joined `SWITCHES` in its own change (rule H4, second source
        // realme-buds-control `buds/protocol.py:80`); `OFF` and the tiers still say where it is
        // written.
        for f in m.features {
            let on = Request::SetFeatureSwitch(*f, true);
            let everywhere_off = matches!(f, Feature::HighRes);
            assert_eq!(on.encode(1).is_ok(), !everywhere_off, "{f:?}");
        }
    }
    let frame = |r: Request| r.encode(1).unwrap();
    // Off: slot 0 -> 0404 [01 01 01]; Smart: slot 7 -> [01 01 80].
    assert_eq!(
        frame(Request::SetNoiseControl(&[0x01])),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x04, 0x04, 0x01, 0x03, 0x00, 0x01, 0x01, 0x01
        ]
    );
    assert_eq!(
        frame(Request::SetNoiseControl(&[0x80])),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x04, 0x04, 0x01, 0x03, 0x00, 0x01, 0x01, 0x80
        ]
    );
    // Pro Bass is slot 1: 0406 [01].
    assert_eq!(
        frame(Request::SetEqPreset(0x01)),
        [0xaa, 0x08, 0x00, 0x00, 0x06, 0x04, 0x01, 0x01, 0x00, 0x01]
    );
    // Spatial audio on: 0403 [1B 01].
    assert_eq!(
        frame(Request::SetFeatureSwitch(Feature::SpatialAudio, true)),
        [
            0xaa, 0x09, 0x00, 0x00, 0x03, 0x04, 0x01, 0x02, 0x00, 0x1b, 0x01
        ]
    );
}

// What the Nord rows may change. High-res audio and dual connection stay read only on every model.
// The Nord Buds 4's BassWave `1D` is changed since 2026-12-26: HeyMelody's data lists it, which is enough
// (`official`); nobody is known to have tried it.
// The Pro's firmware sets and reads `1D` (PN-OPPO-29, [FIRMWARE]).
#[test]
fn nord_writes_that_are_off() {
    let off = |id, r: &Request| write_off(nord4(id), r).is_some();
    for id in [NORD4, NORD4_PRO] {
        assert!(!off(id, &Request::SetNoiseControl(&[0x01])));
        assert!(!off(id, &Request::SetEqPreset(0)));
        // 3D audio stays writable here: their approved app page has no read-only wording for it
        // (see `spatial_audio_is_read_only_where_the_bitmap_picks_it`).
        for f in [Feature::InEarDetection, Feature::SpatialAudio] {
            assert!(!off(id, &Request::SetFeatureSwitch(f, true)), "{f:?}");
        }
        for f in [Feature::HighRes, Feature::DualConnection] {
            assert!(off(id, &Request::SetFeatureSwitch(f, true)), "{f:?}");
        }
    }
    let bass = Request::SetFeatureSwitch(Feature::DynamicBass, true);
    assert!(!off(NORD4, &bass) && untried(nord4(NORD4), &bass));
    assert!(!off(
        NORD4_PRO,
        &Request::SetFeatureSwitch(Feature::DynamicBass, true)
    ));
    // BudsLink's Buds 4 keeps its dynamic bass switch.
    let buds4 = crate::oppo::models::model_by_product_id(0x06_5414).unwrap();
    assert!(
        write_off(
            buds4,
            &Request::SetFeatureSwitch(Feature::DynamicBass, true)
        )
        .is_none()
    );
}

// Local design: a row can turn off one model's equalizer writes and nothing else, so a model whose
// noise control may be written can still have a read-only equalizer. The rows here are made up for
// the test; `Target::Every` keeps meaning every setting.
#[test]
fn an_equalizer_row_turns_off_only_the_equalizer() {
    let m = crate::oppo::models::model_by_product_id(0x06_5414).unwrap();
    let rows = [Off {
        models: &[0x06_5414],
        what: Target::Equalizer,
        reason: "eq",
    }];
    assert_eq!(off_in(&rows, m, &Request::SetEqPreset(0)), Some("eq"));
    assert_eq!(off_in(&rows, m, &Request::SetNoiseControl(&[0x01])), None);
    assert_eq!(off_in(&rows, m, &set_bass(0, None)), None);
    assert_eq!(
        off_in(
            &rows,
            m,
            &Request::SetFeatureSwitch(Feature::SpatialAudio, true)
        ),
        None
    );
    let every = [Off {
        models: &[0x06_5414],
        what: Target::Every,
        reason: "all",
    }];
    assert_eq!(off_in(&every, m, &Request::SetEqPreset(0)), Some("all"));
    assert_eq!(off_in(&every, m, &set_bass(0, None)), Some("all"));
    let switch = [Off {
        models: &[],
        what: Target::Switch(Feature::SpatialAudio),
        reason: "sw",
    }];
    assert_eq!(off_in(&switch, m, &Request::SetEqPreset(0)), None);
    assert_eq!(
        off_in(
            &switch,
            m,
            &Request::SetFeatureSwitch(Feature::SpatialAudio, false)
        ),
        Some("sw")
    );
    assert_eq!(
        off_in(
            &switch,
            m,
            &Request::SetFeatureSwitch(Feature::InEarDetection, false)
        ),
        None
    );
}

// Local design: a row can turn off one model's noise control writes and nothing else, so a model
// whose owner confirmed the equalizer but not noise control keeps its equalizer writes. The rows
// here are made up for the test.
#[test]
fn a_noise_control_row_turns_off_only_noise_control() {
    let m = crate::oppo::models::model_by_product_id(0x06_5414).unwrap();
    let rows = [Off {
        models: &[0x06_5414],
        what: Target::NoiseControl,
        reason: "noise",
    }];
    assert_eq!(
        off_in(&rows, m, &Request::SetNoiseControl(&[0x01])),
        Some("noise")
    );
    assert_eq!(off_in(&rows, m, &Request::SetEqPreset(0)), None);
    assert_eq!(off_in(&rows, m, &set_bass(0, None)), None);
    assert_eq!(
        off_in(
            &rows,
            m,
            &Request::SetFeatureSwitch(Feature::SpatialAudio, true)
        ),
        None
    );
    // Reads are never turned off.
    assert_eq!(off_in(&rows, m, &Request::NoiseControl), None);
    // Another model is not touched.
    let other = crate::oppo::models::model_by_product_id(0x06_4812).unwrap();
    assert_eq!(
        off_in(&rows, other, &Request::SetNoiseControl(&[0x01])),
        None
    );
}

const BUDS_PRO_2: u32 = 0x06_2014;
const BUDS_3: u32 = 0x06_3C14;
const BUDS_PRO_3: u32 = 0x06_4014;
const NORD_BUDS_3_PRO: u32 = 0x06_4414;
const NORD_BUDS_3: u32 = 0x06_5014;

fn added(id: u32) -> &'static OppoModel {
    crate::oppo::models::ADDED_MODELS
        .iter()
        .find(|m| m.product_id == id)
        .unwrap()
}

// The five added rows add no command, switch or payload rule. Their noise bytes, switch reads and
// switches pass as they are; preset ids above 3 stay refused (`a_known_command_with_another_payload_is_refused`
// keeps `0406 [04]` refused), so those models' equalizer is read only by an `OFF` row.
// derived-private: PN-OPPO-12, PN-OPPO-16, PN-OPPO-22 (the frames these requests build).
#[test]
fn added_requests_pass_with_their_bytes() {
    for id in [BUDS_PRO_2, BUDS_3, BUDS_PRO_3, NORD_BUDS_3_PRO, NORD_BUDS_3] {
        let m = added(id);
        assert!(Request::FeatureSwitches(m.features).encode(1).is_ok());
        for n in m.noise {
            assert!(Request::SetNoiseControl(n.set).encode(1).is_ok(), "{n:?}");
        }
        for (_, preset) in m.eq_presets {
            let passes = Request::SetEqPreset(*preset).encode(1).is_ok();
            assert_eq!(passes, *preset <= 3, "{} {preset}", m.name);
            // provenance: observed: the two Nords' own lists (`PRESETS_BY_MODEL`). The only other
            // preset above 3 is the Buds Pro 3's 7, from two public sources.
            if !passes {
                assert!(
                    [NORD_BUDS_3_PRO, NORD_BUDS_3].contains(&id)
                        || typed(m, &Request::SetEqPreset(*preset)),
                    "{}",
                    m.name
                );
            }
        }
    }
    // Nord Buds 3 Off: slot 1 -> 0404 [01 01 02]; game mode on: 0403 [06 01].
    let frame = |r: Request| r.encode(1).unwrap();
    assert_eq!(
        frame(Request::SetNoiseControl(&[0x02])),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x04, 0x04, 0x01, 0x03, 0x00, 0x01, 0x01, 0x02
        ]
    );
    assert_eq!(
        frame(Request::SetFeatureSwitch(Feature::GameMode, true)),
        [
            0xaa, 0x09, 0x00, 0x00, 0x03, 0x04, 0x01, 0x02, 0x00, 0x06, 0x01
        ]
    );
}

// The tier rule (docs/oppo-id-audit.md "Tiers"): a confirmed model's writes are only what its owner line names (PN-OPPO-6 to
// PN-OPPO-10) and whose command already has a second source, or what an owner wrote and read back
// (the sources are at `OFF`), or, since 2026-12-26, what the maker's own list has (`official`): the bass
// boost `1D` of the two where no owner tried it, and the Buds Pro 2's wear detection.
#[test]
fn added_writes_that_are_off() {
    let off = |id, r: &Request| write_off(added(id), r).is_some();
    let sw = |f| Request::SetFeatureSwitch(f, true);
    for id in [BUDS_PRO_2, BUDS_3, BUDS_PRO_3, NORD_BUDS_3_PRO, NORD_BUDS_3] {
        let m = added(id);
        let nc = m.noise.first().unwrap().set;
        assert!(!off(id, &Request::SetNoiseControl(nc)), "{}", m.name);
        for f in [Feature::HighRes, Feature::DualConnection] {
            assert!(off(id, &sw(f)), "{} {f:?}", m.name);
        }
        // provenance: observed: the Buds Pro 3 (nic0manz/oneplus_buds3_pro_dotnet ecb5ab8,
        // README.md L24) and the Nord Buds 3 Pro (S1M0N38/opnb3p c034d1b, docs/wire.md L116-131);
        // the Nord Buds 3 by two public sources (`two_sources`).
        assert!(!off(id, &sw(Feature::DynamicBass)), "{}", m.name);
        assert_eq!(
            untried(m, &sw(Feature::DynamicBass)),
            ![BUDS_PRO_3, NORD_BUDS_3_PRO, NORD_BUDS_3].contains(&id),
            "{} dynamic bass",
            m.name
        );
    }
    // Equalizer: on where the owner line names it and the ids are 0 to 3.
    assert!(!off(BUDS_3, &Request::SetEqPreset(1)));
    assert!(!off(BUDS_PRO_3, &Request::SetEqPreset(3)));
    // provenance: observed: the Nord Buds 3 Pro's presets (`PRESETS_BY_MODEL`).
    assert!(!off(NORD_BUDS_3_PRO, &Request::SetEqPreset(3)));
    // provenance: observed: the Buds Pro 2 (GazzasaurusRex/oneplus-buds-omarchy b85229d,
    // docs/devices/oneplus-buds-pro-2.md L28-35) and the Nord Buds 3 (melodyctl issue 1).
    for id in [BUDS_PRO_2, NORD_BUDS_3] {
        assert!(!off(id, &Request::SetEqPreset(3)), "{id:#x}");
    }
    // Wear detection as named; 3D audio is read only (spatial_audio_is_read_only_where_the_bitmap_picks_it).
    for id in [BUDS_3, BUDS_PRO_3, NORD_BUDS_3_PRO] {
        assert!(!off(id, &sw(Feature::InEarDetection)), "{id:#x}");
    }
    // 3D audio is read only: `1B` or `0x0422` by a bitmap this app does not read (PN-OPPO-103).
    for id in [BUDS_3, NORD_BUDS_3_PRO, NORD_BUDS_3] {
        assert!(off(id, &sw(Feature::SpatialAudio)), "{id:#x}");
    }
    // Game mode `06` is read only on the two Nords: that it is `06` and not `28` there is inferred
    // from the missing game-sound flag (PN-OPPO-18), not shown by a second source.
    for id in [NORD_BUDS_3_PRO, NORD_BUDS_3] {
        assert!(off(id, &sw(Feature::GameMode)), "{id:#x}");
    }
    // Buds Pro 2: low latency is read only, as its owner says that it does not work.
    assert!(!off(BUDS_PRO_2, &sw(Feature::InEarDetection)));
    assert!(off(BUDS_PRO_2, &sw(Feature::GameMode)));
    // The Nord Buds 4 Pro keeps its dynamic bass switch: the new rows name only the five.
    let nord4_pro = crate::oppo::models::model_by_product_id(0x06_6814).unwrap();
    assert!(write_off(nord4_pro, &sw(Feature::DynamicBass)).is_none());
}

/// For each model: may noise control be written, may the equalizer, and which switches.
type Writes = (u32, bool, bool, &'static [Feature]);

/// Checks every write a row can make against `want`, and that its reads and writes encode.
#[track_caller]
fn assert_writes(want: &[Writes]) {
    for (id, noise, eq, switches) in want {
        let m = crate::oppo::models::model_by_product_id(*id).unwrap();
        assert!(Request::FeatureSwitches(m.features).encode(1).is_ok());
        for n in m.noise {
            assert!(Request::SetNoiseControl(n.set).encode(1).is_ok(), "{n:?}");
            let off = write_off(m, &Request::SetNoiseControl(n.set)).is_some();
            assert_eq!(off, !noise, "{} noise", m.name);
        }
        for (_, preset) in m.eq_presets {
            let r = set_eq_preset(m, *preset);
            assert_eq!(write_off(m, &r).is_some(), !eq, "{} eq {preset}", m.name);
            // What is written also passes the encoder.
            assert!(!eq || r.encode(1).is_ok(), "{} eq {preset}", m.name);
        }
        for f in m.features {
            let r = Request::SetFeatureSwitch(*f, true);
            let writable = switches.contains(f);
            assert_eq!(write_off(m, &r).is_none(), writable, "{} {f:?}", m.name);
            assert!(!writable || r.encode(1).is_ok(), "{} {f:?}", m.name);
        }
        // Nothing is written that the row does not have.
        assert!(switches.iter().all(|f| m.has(*f)), "{}", m.name);
    }
}

// The tier rule for the remaining confirmed OnePlus rows: a write is on only where the owner
// line names it (derived-private: PN-OPPO-72 to PN-OPPO-81) and the command or switch is already on
// `SENT` / `SWITCHES`. Read only: game mode `06` on every row (which switch it is depends on a
// bitmap this app does not read, PN-OPPO-18); 3D audio on the
// Buds Pro 4 (`spatialModes`, so it may go through `0x0422`, PN-OPPO-51, PN-OPPO-98); the Buds Pro
// 2R's game mode (its owner says that it does not work); high-res audio on every model. Bass boost `1D` and the Buds
// Pro 2R's wear detection are written since 2026-12-26, by the maker's own list (`official`). What waits for the link
// (game mode, dual connection) reads as off here, where no link is at hand.
#[test]
fn oneplus_writes_that_are_off() {
    use Feature::{DynamicBass as Bass, InEarDetection as Wear};
    assert_writes(&[
        // The Buds Ace's equalizer and the Buds Pro 2R's noise control since 2026-12-25, by the maker's
        // own list (`official`).
        (0x06_2814, true, true, &[Bass]),
        (0x06_E410, false, true, &[Wear]),
        (0x06_7814, true, true, &[Wear, Bass]),
        (0x06_3414, true, true, &[Wear, Bass]),
        (0x06_1014, true, false, &[Wear]),
        (0x05_0C14, true, true, &[Bass]),
        (0x05_1014, false, true, &[Bass]),
        // Noise control was on until 2026-12-25: its two sources disagree (`OFF`).
        (0x06_2414, false, true, &[Bass]),
        (0x06_2C14, false, true, &[]),
        (0x06_5854, false, true, &[]),
    ]);
    // The new rows add no command, switch or payload rule: Buds Z2 Deep is slot 3 -> 0404 [01 01
    // 08] (PN-OPPO-12, PN-OPPO-53), and the Bullets Z2 ANC's Vocal is 0406 [03] (PN-OPPO-16).
    let frame = |r: Request| r.encode(1).unwrap();
    assert_eq!(
        frame(Request::SetNoiseControl(&[0x08])),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x04, 0x04, 0x01, 0x03, 0x00, 0x01, 0x01, 0x08
        ]
    );
    assert_eq!(
        frame(Request::SetEqPreset(0x03)),
        [0xaa, 0x08, 0x00, 0x00, 0x06, 0x04, 0x01, 0x01, 0x00, 0x03]
    );
}

// The tier rule for the confirmed OPPO rows (derived-private: PN-OPPO-82 to PN-OPPO-94). Read
// only: game mode `06` on every row (PN-OPPO-18; the Enco Free2's owner also says the app shows it
// off); 3D audio on the Enco X4 (`spatialModes`, PN-OPPO-70,
// PN-OPPO-98) and the Enco Free3 (its line does not name it); high-res audio and dual connection on every
// model. Bass boost `1D` and the Enco Air5 Pro's wear detection: the maker's own list (`official`). The equalizer is written since
// 2026-12-25 on every row that has one: two public sources (`two_sources`) give its presets.
#[test]
fn enco_writes_that_are_off() {
    use Feature::{DynamicBass as Bass, InEarDetection as Wear};
    assert_writes(&[
        (0x06_3810, true, true, &[Wear]),
        (0x06_7010, false, true, &[]),
        (0x06_5C10, true, true, &[Wear]),
        (0x06_D810, true, true, &[Wear]),
        (0x06_C410, true, true, &[Wear, Bass]),
        (0x06_2410, false, false, &[]),
        (0x06_4810, false, true, &[]),
        (0x06_8010, false, true, &[]),
        (0x06_A850, false, true, &[]),
        (0x06_2010, true, true, &[Wear]),
        (0x06_6010, true, true, &[Wear]),
        (0x06_EC10, true, true, &[Wear, Bass]),
        (0x06_1410, true, true, &[Wear]),
    ]);
    // The Enco Buds2 Pro's Bass is 0406 [02] (PN-OPPO-66, PN-OPPO-16).
    assert_eq!(
        Request::SetEqPreset(0x02).encode(1).unwrap(),
        [0xaa, 0x08, 0x00, 0x00, 0x06, 0x04, 0x01, 0x01, 0x00, 0x02]
    );
}

/// The later realme rows with `spatialToggle` whose owner line names 3D audio: Buds Air6 Pro, Air8
/// Pro, Clip, T200, T300, T310 and T500 Pro (derived-private: PN-OPPO-111 to PN-OPPO-113,
/// PN-OPPO-117, PN-OPPO-120, PN-OPPO-121, PN-OPPO-123; owner lines PN-OPPO-129 to PN-OPPO-131,
/// PN-OPPO-135, PN-OPPO-138, PN-OPPO-139, PN-OPPO-141), and the Buds Wireless 3 `050812`
/// (PN-OPPO-147, PN-OPPO-148). The Buds Air 5 Pro and T500 also have
/// `spatialToggle`, but their lines do not name 3D audio (PN-OPPO-127, PN-OPPO-140).
const REALME_SPATIAL_NAMED: [u32; 8] = [
    0x06_3012, 0x06_6C12, 0x06_5C12, 0x06_5452, 0x06_2412, 0x06_3C12, 0x06_6452, 0x05_0812,
];

// With no link at hand (`write_off`), no bitmap is known, and on a OnePlus or OPPO model the source
// picks 3D audio by the bitmap: `0x0422` where the bitmap has `0x012A` (or the model has head tracking),
// else switch `1B` (derived-private: PN-OPPO-103). So `1B` is read only on every such row, as game
// mode is. It stays writable where a source settles `1B` regardless of the bitmap: realme models
// with `spatialToggle` take `1B` whatever the bitmap says (PN-OPPO-103, PN-OPPO-105), and the Buds 4's
// captured bitmap has neither `0x012A` nor `0x0422` (PN-OPPO-104). One of the first rows and one of the
// later rows are named; the loop covers every row.
#[test]
fn spatial_audio_is_read_only_where_the_bitmap_picks_it() {
    let sw = Request::SetFeatureSwitch(Feature::SpatialAudio, true);
    let off = |id| write_off(crate::oppo::models::model_by_product_id(id).unwrap(), &sw).is_some();
    // Buds 3 (a first row) and Buds Clip (a later one): read only.
    assert!(off(0x06_3C14));
    assert!(off(0x06_E410));
    // realme `spatialToggle` rows and the Buds 4: writable.
    for id in [0x06_4812, 0x06_4C12, 0x06_6812, 0x05_1412, 0x06_5414] {
        assert!(!off(id), "{id:#x}");
    }
    for m in crate::oppo::models::all_models() {
        if !m.has(Feature::SpatialAudio) {
            continue;
        }
        // And the Buds Air 5 Pro, a `spatialToggle` row two public sources open (`two_sources`).
        let settled = [0x06_4812, 0x06_4C12, 0x06_6812, 0x05_1412, 0x06_5414]
            .contains(&m.product_id)
            || typed(m, &sw)
            || REALME_SPATIAL_NAMED.contains(&m.product_id);
        // The Nord Buds 4 and 4 Pro keep writing it as shipped: their approved app page has no
        // read-only wording for 3D audio in the mock.
        if [0x06_6814, 0x06_7014].contains(&m.product_id) {
            assert!(write_off(m, &sw).is_none(), "{}", m.name);
            continue;
        }
        let every_off = m.product_id == 0x20_0005;
        assert_eq!(
            write_off(m, &sw).is_some(),
            !settled || every_off,
            "{}",
            m.name
        );
    }
    // Reading it is not turned off.
    let buds3 = crate::oppo::models::model_by_product_id(0x06_3C14).unwrap();
    assert!(write_off(buds3, &Request::FeatureSwitches(buds3.features)).is_none());
}

// The tier rule for the later realme rows: a write is on only where the owner line names it
// (derived-private: PN-OPPO-124 to PN-OPPO-141) and the command or switch is already on `SENT` /
// `SWITCHES`. Read only: game mode `06` on every row (which switch it is depends on a bitmap this
// app does not read, PN-OPPO-18); voice boost `09` and dynamic sound `1D` (no line names them);
// wind noise reduction on the Buds Air 5, Air 5 Pro and Air8 Pro, 3D audio on the Air 5 Pro and
// T500, and wear detection on the Air 5 Pro (not named);
// the equalizer of the Air 5 Pro (not named), of the T200 Lite (its line names no
// feature: "every feature except find my earbuds", PN-OPPO-137) and of the T01 (not named, and
// its presets have no name here); high-res audio and dual connection on every model. Written since
// 2026-12-25 by two public sources each (`two_sources`), whatever the line names: the Air 5's voice boost
// and wind noise reduction, the Air 5 Pro's equalizer and switches, the T200 Lite's equalizer, the T310's
// voice boost and dynamic sound.
#[test]
fn realme_writes_that_are_off() {
    use Feature::{
        AutoAnswer as Answer, DynamicBass as Bass, InEarDetection as Wear, SpatialAudio as Spatial,
        VocalEnhancement as Voice, WindNoise as Wind,
    };
    // Auto answer: the maker's own list, 2026-12-29, and on the Air 5 also an owner's recording.
    assert_writes(&[
        (0x06_1812, false, false, &[]),
        (0x06_1012, false, true, &[]),
        (0x06_2012, true, true, &[Wear, Voice, Wind, Answer, Bass]),
        (
            0x06_1C12,
            true,
            true,
            &[Voice, Spatial, Wear, Wind, Answer, Bass],
        ),
        // Voice boost, the Air8 Pro's wind noise reduction and the T500's 3D audio: the maker's own list, 2026-12-26.
        (0x06_3412, true, true, &[Wear, Voice, Wind, Answer, Bass]),
        (
            0x06_3012,
            true,
            true,
            &[Spatial, Wear, Voice, Wind, Answer, Bass],
        ),
        // The Air8 Pro's equalizer and the T500's noise control since 2026-12-25, by the maker's own list
        // (`official`).
        (0x06_6C12, true, true, &[Wear, Spatial, Voice, Wind, Answer]),
        (0x06_5C12, false, true, &[Spatial]),
        (0x06_4412, false, false, &[]),
        (0x06_0020, false, false, &[]),
        (0x06_1412, false, false, &[]),
        (0x06_2812, false, false, &[]),
        (0x06_5452, true, true, &[Spatial]),
        (0x06_5852, true, true, &[]),
        (0x06_5052, false, true, &[]),
        (0x06_2412, true, true, &[Spatial]),
        (0x06_3C12, true, true, &[Voice, Spatial, Bass, Wind]),
        (0x06_7052, true, true, &[Spatial]),
        (0x06_6452, true, true, &[Wear, Spatial, Voice, Wind, Answer]),
        (0x05_0812, true, true, &[Spatial, Bass]),
    ]);
    // The new rows add no command, switch or payload rule: the T310's Medium is slot 4 -> 0404
    // [01 01 10] (PN-OPPO-121, PN-OPPO-12), and wind noise reduction on is 0403 [1A 01]
    // (PN-OPPO-143, PN-OPPO-22).
    assert_eq!(
        Request::SetNoiseControl(&[0x10]).encode(1).unwrap(),
        [
            0xaa, 0x0a, 0x00, 0x00, 0x04, 0x04, 0x01, 0x03, 0x00, 0x01, 0x01, 0x10
        ]
    );
    assert_eq!(
        Request::SetFeatureSwitch(Feature::WindNoise, true)
            .encode(1)
            .unwrap(),
        [
            0xaa, 0x09, 0x00, 0x00, 0x03, 0x04, 0x01, 0x02, 0x00, 0x1a, 0x01
        ]
    );
}

/// Every change a row's data allows: each noise mode, each preset, the bass level and each switch
/// both ways.
fn every_change(m: &OppoModel) -> Vec<Request> {
    let mut all: Vec<Request> = m
        .noise
        .iter()
        .map(|n| Request::SetNoiseControl(n.set))
        .collect();
    all.extend(m.eq_presets.iter().map(|(_, id)| Request::SetEqPreset(*id)));
    all.push(set_bass(0, None));
    for f in m.features {
        all.push(Request::SetFeatureSwitch(*f, true));
        all.push(Request::SetFeatureSwitch(*f, false));
    }
    all
}

/// The noise control bytes a real pair of an unconfirmed model took and showed again, typed out from the records. observed, second hand:
/// the `OnePlus` Buds Pro (GazzasaurusRex/oneplus-buds-omarchy docs/devices/oneplus-buds-pro.md:17, b85229d: 01, 02, 08), the OPPO Enco X3
/// (JonathanChan-geek/EncoX3-Mac docs/evidence/anc-first-cycle.md:13 for 01, and 2026-09-23-anc-verified.md:10-14, 1aec5e6) and the Enco Free4 Dynaudio
/// (biu-ykxl/oppo-enco-controller docs/VERIFIED.md:21-30, 4cfd976: the bits 0, 2, 4, 5, 6, 7 and 11).
fn opened(id: u32) -> Vec<&'static [u8]> {
    match id {
        0x06_0C14 => vec![&[0x01], &[0x02], &[0x08]],
        0x06_7410 => vec![&[0x01], &[0x00, 0x01], &[0x80], &[0x40], &[0x20], &[0x10]],
        0x06_C010 => vec![
            &[0x01],
            &[0x04],
            &[0x80],
            &[0x40],
            &[0x20],
            &[0x10],
            &[0x00, 0x08],
        ],
        _ => vec![],
    }
}

// Each row is an unconfirmed model with modes it has, and two pinned records of different projects. What is sent and what the earbuds
// report: the same records.
#[test]
fn every_mode_that_was_read_back_has_its_records() {
    for r in READ_BACK {
        let m = crate::oppo::models::model_by_product_id(r.model).unwrap();
        assert!(m.is_unconfirmed(), "{}", m.name);
        assert!(r.owner.contains("/blob/") && r.owner.contains("#L"));
        assert!(
            r.maker
                .contains("PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/")
        );
        assert!(!r.owner.contains("PairFree"));
        let sets: Vec<_> = r
            .modes
            .iter()
            .map(|mode| m.noise_of(*mode).unwrap().set)
            .collect();
        assert_eq!(sets, opened(r.model), "{}", m.name);
        for set in sets {
            let sent = Request::SetNoiseControl(set).encode(1).unwrap();
            assert!(sent.ends_with(set));
        }
    }
    let read = |id, bytes: &[u8]| {
        crate::oppo::models::model_by_product_id(id)
            .unwrap()
            .mode_of_event(bytes)
    };
    for id in [0x06_7410, 0x06_8C10, 0x06_C010] {
        assert_eq!(read(id, &[0x08]), Some(NoiseMode::Off));
        assert_eq!(read(id, &[0x00, 0x01]), Some(NoiseMode::Transparency));
    }
    assert_eq!(read(0x06_C010, &[0x00, 0x08]), Some(NoiseMode::Adaptive));
    // the other transparency of the Enco X3 has no name here, so it is never shown as this one
    assert_eq!(read(0x06_7410, &[0x00, 0x02]), None);
}

// The tier rule (derived-private: PN-OPPO-151): no owner confirmed these models, so every change is
// off with "not confirmed on this model yet", whatever an `OFF` row says, and every read still goes. Since 2026-12-25 but for the noise
// control modes and the equalizer presets that were set on a real pair and read back (`READ_BACK`, `PRESETS_READ_BACK`)
// and what the maker's own list (`official`) or two public sources open (`two_sources`); of that, game mode and dual connection wait for the link.
#[test]
fn an_unconfirmed_model_takes_no_change() {
    let unconfirmed: Vec<&OppoModel> = crate::oppo::models::unconfirmed_models().collect();
    assert_ne!(unconfirmed.len(), 0);
    for m in unconfirmed {
        let open = opened(m.product_id);
        for r in every_change(m) {
            let sent = matches!(&r, Request::SetNoiseControl(set) if open.contains(set))
                || matches!(&r, Request::SetEqPreset(0..=3) if m.product_id == 0x06_0C14)
                || matches!(&r, Request::SetEqPreset(0..=3 | 7) if m.product_id == 0x06_7410);
            let by_link = matches!(
                r,
                Request::SetFeatureSwitch(Feature::GameMode | Feature::DualConnection, _)
            );
            // One level, by the maker's list (`models::BASS`, whose tests type the models out).
            let sent =
                sent || matches!(r, Request::SetBass { .. }) && m.bass() == Some(Bass::Level);
            let expected = match (sent, typed(m, &r)) {
                (_, true) if by_link => Some(CAPS_NOT_READ),
                (true, _) | (_, true) => None,
                (false, false) => Some(NOT_CONFIRMED),
            };
            assert_eq!(write_off(m, &r), expected, "{} {r:?}", m.name);
        }
        for r in [
            Request::Battery,
            Request::NoiseControl,
            Request::EqPreset,
            Request::FeatureSwitches(m.features),
        ] {
            assert_eq!(write_off(m, &r), None, "{} {r:?}", m.name);
        }
    }
    assert!(NOT_CONFIRMED.contains("not confirmed on this model yet"));
    // A confirmed row keeps its own reasons: the Buds 4's noise control is written.
    let buds4 = crate::oppo::models::model_by_product_id(0x06_5414).unwrap();
    assert_eq!(write_off(buds4, &Request::SetNoiseControl(&[0x04])), None);
}

// observed, second hand: the presets a real pair took and then reported: GazzasaurusRex/oneplus-buds-omarchy
// docs/devices/oneplus-buds-pro.md:21-26, b85229d (0 to 3), JonathanChan-geek/EncoX3-Mac
// docs/evidence/2026-09-23-audio-verified.md:11-16, 1aec5e6 (0, 1, 2, 3, 7, and 4, which is the owner's own curve).
#[test]
fn the_presets_that_were_read_back_and_no_other() {
    let row = |id| crate::oppo::models::model_by_product_id(id).unwrap();
    for (id, takes) in [
        (0x06_0C14, &[0, 1, 2, 3][..]),
        (0x06_7410, &[0, 1, 2, 3, 7]),
    ] {
        let m = row(id);
        let sent: Vec<u8> = (0..=u8::MAX)
            .filter(|n| {
                let request = set_eq_preset(m, *n);
                write_off(m, &request).is_none() && request.encode(1).is_ok()
            })
            .collect();
        assert_eq!(sent, takes, "{}", m.name);
        for n in takes {
            assert!(!matches!(
                m.preset_of(*n),
                crate::oppo::models::OppoEqPreset::Unknown(_)
            ));
        }
    }
    let ids: Vec<u32> = PRESETS_READ_BACK.iter().map(|r| r.model).collect();
    assert_eq!(ids, [0x06_0C14, 0x06_7410]);
    for r in PRESETS_READ_BACK {
        assert!(row(r.model).is_unconfirmed());
        assert!(!r.owner.contains("PairFree") && r.maker.contains("PairFree"));
    }
}

// The `0x0404` payload rule takes every row's SET bytes; an unconfirmed row must not widen it. Each of
// its SET bytes is already a confirmed row's, or a real pair of the model took it (`opened`: `00 01`, the Enco X3).
#[test]
fn unconfirmed_rows_add_no_noise_payload() {
    let confirmed: Vec<&[u8]> = crate::oppo::models::all_models()
        .filter(|m| !m.is_unconfirmed())
        .flat_map(|m| m.noise.iter().map(|n| n.set))
        .collect();
    for m in crate::oppo::models::unconfirmed_models() {
        for n in m.noise {
            let known = confirmed.contains(&n.set) || opened(m.product_id).contains(&n.set);
            assert!(known, "{} {:?}", m.name, n.mode);
        }
    }
}

// The answer to the earbuds' time request (`0x8500`) is sent only with its captured shape: a zero
// status and four bytes of time (hakimifr/realme-buds tests/test_real_capture.py:20, b8122f9;
// derived-private: PN-OPPO-246). Its first source is the private notes: BudsLink never answers it.
#[test]
fn the_time_answer_passes_only_with_its_shape() {
    let row = ANSWERED.iter().find(|a| a.command == Some(0x8500)).unwrap();
    assert!(row.source.contains("PN-OPPO-246"), "{}", row.source);
    let time = [0x00, 0xBE, 0x6D, 0xEF, 0x6A];
    assert!(encode_answer(0x8500, 1, &time).is_ok());
    // One path: the request encoders refuse it, whatever its payload.
    assert_eq!(refusal(0x8500, &time), Some(Refusal::NotListed(0x8500)));
    assert_eq!(
        encode_init(0x8500, 1, &time),
        Err(Refusal::NotListed(0x8500))
    );
    for payload in [
        &[][..],
        &[0x00],
        &[0x00, 1, 2, 3],
        &[0x01, 1, 2, 3, 4],
        &[0x00, 1, 2, 3, 4, 5],
    ] {
        assert_eq!(
            encode_answer(0x8500, 1, payload),
            Err(Refusal::Payload(0x8500))
        );
    }
}

/// A bitmap answer with exactly `bits` set, nine bytes long as the captured ones.
fn caps(bits: &[u16]) -> crate::oppo::bitmap::Capabilities {
    let mut payload = vec![0u8; 10];
    for bit in bits {
        payload[usize::from(bit / 8) + 1] |= 1 << (bit % 8);
    }
    crate::oppo::bitmap::Capabilities::from_reply(&payload).unwrap()
}

fn by_id(id: u32) -> &'static OppoModel {
    crate::oppo::models::model_by_product_id(id).unwrap()
}

/// The confirmed rows whose owner line names low latency (derived-private: PN-OPPO-8, PN-OPPO-9,
/// PN-OPPO-72, PN-OPPO-73, PN-OPPO-79 to PN-OPPO-81, PN-OPPO-83, PN-OPPO-84, PN-OPPO-88, PN-OPPO-92,
/// PN-OPPO-126, PN-OPPO-128 to PN-OPPO-136, PN-OPPO-138 to PN-OPPO-141, PN-OPPO-148) and whose game
/// mode `06` was read only because the bitmap picks `06` or `28` (PN-OPPO-18, PN-OPPO-245).
/// `OnePlus` Nord Buds 3 Pro, Nord Buds 3, Buds Ace, Buds Clip, Nord Buds 2, Nord Buds 2r, Nord Buds
/// 3r; OPPO Enco Air3i, Air3 Pro, Buds2, Free3; realme Buds Air 5, Air6, Air6 Pro, Air8 Pro, T01,
/// T100, T110, T200, T200x, T300, T310, T500, T500 Pro, Wireless 3 `050812`.
const GAME_BY_LINK: [u32; 25] = [
    0x06_4414, 0x06_5014, 0x06_2814, 0x06_E410, 0x06_2414, 0x06_2C14, 0x06_5854, 0x06_7010,
    0x06_5C10, 0x06_4810, 0x06_6010, 0x06_2012, 0x06_3412, 0x06_3012, 0x06_6C12, 0x06_4412,
    0x06_0020, 0x06_2812, 0x06_5452, 0x06_5852, 0x06_2412, 0x06_3C12, 0x06_7052, 0x06_6452,
    0x05_0812,
];

/// The models whose real bitmap ends before bit 41 or 49, and whose game mode is `06` (the evidence:
/// `game_mode_goes_out_on_the_five_models_whose_bitmap_ends_early`).
const GAME_SHORT: [u32; 5] = [0x06_4414, 0x06_2012, 0x20_0006, 0x06_4810, 0x06_5052];

/// The rows whose game mode two public sources open, by the same bitmap (`two_sources`): realme Buds Air 5
/// Pro, T200 Lite, Air 3, Air 3 Neo and Air Pro; OPPO Enco Free4, Free4 Dynaudio and X2.
const GAME_TWO_SOURCES: [u32; 8] = [
    0x06_1C12, 0x06_5052, 0x06_0812, 0x06_1812, 0x20_0006, 0x06_8C10, 0x06_C010, 0x06_3C10,
];

/// Game mode stays read only whatever the bitmap says: the owner line says it does not work (Buds Pro 2
/// PN-OPPO-10, Buds Pro 2R PN-OPPO-75, Enco Free2 PN-OPPO-91), which beats the maker's list. The Enco Air2 Pro,
/// Buds2 Pro and realme Buds Air 3S and Clip, whose lines only do not name it, are in that list (`official`).
const GAME_NEVER: [u32; 3] = [0x06_2014, 0x06_3414, 0x06_2010];

/// Confirmed models whose game mode only the maker's own list opens, by the same bitmap.
const GAME_BY_LIST: [u32; 4] = [0x06_3810, 0x06_8010, 0x06_1012, 0x06_5C12];

/// The confirmed rows whose owner line names 3D audio and whose `1B` was read only because the
/// bitmap picks `1B` or `0422` (PN-OPPO-103): Buds 3, Nord Buds 3 Pro, Nord Buds 3, Buds Clip,
/// Bullets Wireless Z3, Nord Buds 3r, Enco Air3i, Air3 Pro, Air5, Air5 Pro (PN-OPPO-6, PN-OPPO-8,
/// PN-OPPO-9, PN-OPPO-73, PN-OPPO-78, PN-OPPO-81, PN-OPPO-83 to PN-OPPO-86).
const SPATIAL_BY_LINK: [u32; 10] = [
    0x06_3C14, 0x06_4414, 0x06_5014, 0x06_E410, 0x05_1014, 0x06_5854, 0x06_7010, 0x06_5C10,
    0x06_D810, 0x06_C410,
];

// Since 2026-12-17, game mode is written only with the bitmap read on this link, and
// only where both readings of the disputed bit agree that `0423` is absent: bit 49 (the private
// notes, PN-OPPO-245; Sony-Sound-Studio oneplus.rs :1195) and bit 41 (`EF01` in PN-OPPO-247; Sony-Sound-Studio
// docs/research/oneplus-heymelody.md :116) both clear. Then the source's id is `06` (PN-OPPO-18).
// Bit 7 (`0403`, the switch change itself) must be set: PN-OPPO-247; Sony-Sound-Studio oneplus.rs
// :422-425 and its notes :110 ("Capability bit 7 advertises SET `0403`").
#[test]
fn game_mode_follows_the_bitmap_read_on_the_link() {
    let all = GAME_BY_LINK.into_iter().chain(GAME_TWO_SOURCES);
    for id in all.chain(GAME_BY_LIST) {
        let m = by_id(id);
        // An unconfirmed row only where two public sources open it.
        assert!(
            m.has(Feature::GameMode)
                && (!m.is_unconfirmed() || GAME_TWO_SOURCES.contains(&m.product_id)),
            "{}",
            m.name
        );
        for on in [true, false] {
            let sw = Request::SetFeatureSwitch(Feature::GameMode, on);
            // Without a link it stays read only, for the reason of a link whose bitmap was not read.
            assert_eq!(write_off(m, &sw), Some(CAPS_NOT_READ), "{}", m.name);
            assert_eq!(write_off_on_link(m, &sw, None), Some(CAPS_NOT_READ));
            assert_eq!(
                write_off_on_link(m, &sw, Some(&caps(&[7]))),
                None,
                "{}",
                m.name
            );
            assert_eq!(write_off_on_link(m, &sw, Some(&caps(&[7, 38, 43]))), None);
            // Bit 7 (`0403`) clear: the earbuds do not list switch changes at all.
            assert_eq!(
                write_off_on_link(m, &sw, Some(&caps(&[]))),
                Some(NO_SWITCH_SET)
            );
            for set in [&[7, 41][..], &[7, 49], &[7, 41, 49]] {
                assert_eq!(
                    write_off_on_link(m, &sw, Some(&caps(set))),
                    Some(CAPS_DISPUTED),
                    "{} {set:?}",
                    m.name
                );
            }
        }
    }
    for id in GAME_NEVER {
        let m = by_id(id);
        let sw = Request::SetFeatureSwitch(Feature::GameMode, true);
        assert!(m.has(Feature::GameMode), "{}", m.name);
        assert!(
            write_off_on_link(m, &sw, Some(&caps(&[7]))).is_some(),
            "{}",
            m.name
        );
    }
    // The rest of the row is not opened by the bitmap: the Buds 3's high-res audio stays off.
    let buds3 = by_id(0x06_3C14);
    let high = Request::SetFeatureSwitch(Feature::HighRes, true);
    assert!(write_off_on_link(buds3, &high, Some(&caps(&[7, 43]))).is_some());
    // provenance: observed: the equalizer of both Nords is on, on any link (`PRESETS_BY_MODEL`).
    for id in [0x06_5014, 0x06_4414] {
        let r = Request::SetEqPreset(3);
        assert!(write_off_on_link(by_id(id), &r, Some(&caps(&[7, 43]))).is_none());
    }
    assert!(
        CAPS_NOT_READ.contains("have not said yet how they switch it")
            && CAPS_DISPUTED.contains("not confirmed on this model yet")
            && NO_SWITCH_SET.contains("do not list")
    );
}

// A handshake answer too short to hold bits 41 and 49 (derived-private: PN-OPPO-245, PN-OPPO-247)
// says nothing about them: game mode is refused as "not read", never written as if both were clear
// (fail closed, as find, the hearing profile and dual connection treat a bit the answer has no byte
// for). `00 80`: status 0, bit 7 set, one byte; six bytes reach bit 41 but not bit 49; seven reach
// both.
#[test]
fn game_mode_needs_a_bitmap_that_reaches_both_disputed_bits() {
    let bitmap = |bytes: usize| {
        let mut payload = vec![0u8; bytes + 1];
        payload[1] = 0x80;
        crate::oppo::bitmap::Capabilities::from_reply(&payload).unwrap()
    };
    for id in GAME_BY_LINK.into_iter().chain(GAME_TWO_SOURCES) {
        let m = by_id(id);
        for on in [true, false] {
            let sw = Request::SetFeatureSwitch(Feature::GameMode, on);
            // provenance: derived-private: PN-OPPO-247: bit 7 is `0403`. A status alone reaches no bit.
            let status_only = crate::oppo::bitmap::Capabilities::from_reply(&[0x00]).unwrap();
            assert_eq!(
                write_off_on_link(m, &sw, Some(&status_only)),
                Some(CAPS_NOT_READ)
            );
            // provenance: derived-upstream: the rows of `GAME_SHORT` are the exception, on
            // the evidence of `game_mode_goes_out_on_the_five_models_whose_bitmap_ends_early`.
            let short = GAME_SHORT.contains(&id);
            for bytes in [1, 5, 6] {
                assert_eq!(
                    write_off_on_link(m, &sw, Some(&bitmap(bytes))),
                    (!short).then_some(CAPS_NOT_READ),
                    "{} {bytes} bytes",
                    m.name
                );
            }
            assert_eq!(
                write_off_on_link(m, &sw, Some(&bitmap(7))),
                None,
                "{}",
                m.name
            );
        }
    }
}

// The answers of five real models end before bit 41 or 49, and `0403 06` works on each: so on these
// five, and no other, a bit past the end is clear. No bitmap, a clear bit 7 and a set disputed bit
// still refuse.
#[test]
fn game_mode_goes_out_on_the_five_models_whose_bitmap_ends_early() {
    let answer = |payload: &[u8]| crate::oppo::bitmap::Capabilities::from_reply(payload).unwrap();
    // provenance: derived-upstream: the Nord Buds 3 Pro's `8100` payload, S1M0N38/opnb3p c034d1b and
    // GazzasaurusRex/oneplus-buds-omarchy b85229d docs/devices/oneplus-nord-buds-3-pro.md L228 (six
    // bitmap bytes: up to bit 47); `0403 06` works there: Omega-Destroyer/PairFree 0ebba78
    // data/oneplus/reports/OnePlusNordBuds3Pro_064414_0.30.0.txt and chirag3082/nordbuds 4eba62d.
    let nord3pro = [0x00, 0xFF, 0x27, 0x52, 0xEE, 0xC7, 0x14];
    // provenance: derived-upstream: the realme Buds Air 5's payload (four bytes: up to bit 31) and
    // that `0403 06` works there with a `0204` push of the new value: linux-pilot/openBuds 57e27b3
    // docs/protocol.md section 10a.
    let air5 = [0x00, 0xBF, 0x0F, 0x5A, 0x00];
    // provenance: derived-upstream: the realme Buds Air Pro's payload (two bytes: up to bit 15), and that
    // `0403 06` is written, pushed and read back there: seen on a real pair by an owner, in another public project.
    let air_pro = [0x00, 0xFF, 0xFF];
    // provenance: derived-upstream: the OPPO Enco Buds2's (four bytes: up to bit 31), and game mode there: the same.
    let buds2 = [0x00, 0x9B, 0x2C, 0x50, 0x80];
    // provenance: derived-upstream: the realme Buds T200 Lite's (six bytes: up to bit 47, bit 41 clear),
    // onlymash/WaveTune f3294d2 docs/api/OPPO_BLUETOOTH_API.md L201-L208; `0403 06` and its answers there:
    // wergio/GameModeTray 8aa44d5 profiles/realme-buds-t200-lite.json.
    let t200_lite = [0x00, 0xBF, 0x5C, 0xC0, 0x20, 0x45, 0x00];
    let status_only = answer(&[0x00]);
    for on in [true, false] {
        let sw = Request::SetFeatureSwitch(Feature::GameMode, on);
        for (id, payload) in [
            (0x06_4414, &nord3pro[..]),
            (0x06_2012, &air5[..]),
            (0x20_0006, &air_pro[..]),
            (0x06_4810, &buds2[..]),
            (0x06_5052, &t200_lite[..]),
        ] {
            let m = by_id(id);
            assert_eq!(write_off_on_link(m, &sw, Some(&answer(payload))), None);
            assert_eq!(write_off_on_link(m, &sw, None), Some(CAPS_NOT_READ));
            assert_eq!(
                write_off_on_link(m, &sw, Some(&status_only)),
                Some(CAPS_NOT_READ)
            );
            assert_eq!(
                write_off_on_link(m, &sw, Some(&caps(&[3]))),
                Some(NO_SWITCH_SET)
            );
            for bit in [41, 49] {
                assert_eq!(
                    write_off_on_link(m, &sw, Some(&caps(&[7, bit]))),
                    Some(CAPS_DISPUTED)
                );
            }
        }
        // The same short answer from another model says nothing about the bits it lacks.
        assert_eq!(
            write_off_on_link(by_id(0x06_5014), &sw, Some(&answer(&nord3pro))),
            Some(CAPS_NOT_READ)
        );
        assert_eq!(
            write_off_on_link(by_id(0x06_3412), &sw, Some(&answer(&air5))),
            Some(CAPS_NOT_READ)
        );
    }
}

// 3D audio `1B` is written only with the bitmap read on this link: bit 7 set (`0403`), bit 47 clear (`0422`/`012A`
// absent: PN-OPPO-245; Sony-Sound-Studio oneplus.rs :422) and bit 43 set (`EF03`: the earbuds make
// the effect; without it the source leaves 3D audio to the phone, PN-OPPO-103).
#[test]
fn spatial_audio_follows_the_bitmap_read_on_the_link() {
    for id in SPATIAL_BY_LINK {
        let m = by_id(id);
        assert!(
            m.has(Feature::SpatialAudio) && !m.is_unconfirmed(),
            "{}",
            m.name
        );
        let sw = Request::SetFeatureSwitch(Feature::SpatialAudio, true);
        assert_eq!(write_off(m, &sw), Some(CAPS_NOT_READ), "{}", m.name);
        assert_eq!(write_off_on_link(m, &sw, None), Some(CAPS_NOT_READ));
        assert_eq!(
            write_off_on_link(m, &sw, Some(&caps(&[7, 43]))),
            None,
            "{}",
            m.name
        );
        assert_eq!(
            write_off_on_link(m, &sw, Some(&caps(&[7, 43, 47]))),
            Some(SPATIAL_BY_TYPE)
        );
        assert_eq!(write_off_on_link(m, &sw, Some(&caps(&[7]))), Some(PHONE_3D));
        assert_eq!(
            write_off_on_link(m, &sw, Some(&caps(&[7, 47]))),
            Some(SPATIAL_BY_TYPE)
        );
        assert_eq!(
            write_off_on_link(m, &sw, Some(&caps(&[43]))),
            Some(NO_SWITCH_SET)
        );
    }
}

// A row the bitmap does not gate answers as without a link, whatever the bitmap; an unconfirmed
// row takes no change at all.
#[test]
fn the_bitmap_opens_nothing_else() {
    let open = [caps(&[]), caps(&[7, 43]), caps(&[7, 41, 43, 47, 49])];
    for m in crate::oppo::models::all_models() {
        for r in every_change(m) {
            // Dual connection needs bit 7, as the hearing profile does: see
            // `dual_connection_needs_switch_changes_in_the_bitmap`.
            let gated = matches!(
                r,
                Request::SetFeatureSwitch(Feature::GameMode, _)
                    if GAME_BY_LINK.contains(&m.product_id) || typed(m, &r)
            ) || matches!(
                r,
                Request::SetFeatureSwitch(Feature::DualConnection, _)
                    if DUAL_WRITES.contains(&m.product_id) || typed(m, &r)
            ) || matches!(
                r,
                Request::SetFeatureSwitch(Feature::SpatialAudio, _)
                    if SPATIAL_BY_LINK.contains(&m.product_id)
            );
            // The bass needs bit 38: see `the_bass_is_not_changed_where_the_earbuds_do_not_list_it`.
            let gated = gated || matches!(r, Request::SetBass { .. }) && m.bass().is_some();
            // What only the maker's list opens needs the command in the bitmap: see
            // `earbuds_that_leave_the_command_out_are_not_written`.
            if gated || listed_by_maker(m, &r) {
                continue;
            }
            for c in &open {
                assert_eq!(
                    write_off_on_link(m, &r, Some(c)),
                    write_off(m, &r),
                    "{} {r:?}",
                    m.name
                );
            }
            assert_eq!(
                write_off_on_link(m, &r, None),
                write_off(m, &r),
                "{} {r:?}",
                m.name
            );
        }
    }
}

// The gesture table read (`0x0108`) goes out with no payload only: as the private notes' capture
// sends it (derived-private: PN-OPPO-248) and as hakimifr/realme-buds reads a real Air7 Pro
// (`realmebuds/client.py:479`, `docs/PROTOCOL.md:137`, b8122f9). The maker's app asks with
// `02 03 01` (Omega-Destroyer/PairFree `data/oneplus/emulator_vectors.json:130`, 46e760b) and
// BudsLink with `02 01 02` (opoBudsSocket.js:1105): neither is sent.
#[test]
fn the_gesture_read_passes_only_empty() {
    assert!(refusal(0x0108, &[]).is_none());
    for payload in [
        &[0x02, 0x03, 0x01][..],
        &[0x02, 0x01, 0x02],
        &[0x00],
        &[0x01],
    ] {
        assert_eq!(refusal(0x0108, payload), Some(Refusal::Payload(0x0108)));
    }
}

// The function bytes a gesture write may carry, typed out: none `00`, play/pause `01`, previous
// `05`, next `06`, noise control cycle `08`, volume up `0B`, volume down `0C`, game mode `11`
// (derived-private: PN-OPPO-249, measured on Buds 4; the maker's own table in
// Omega-Destroyer/PairFree `docs/oneplus/CATALOG_MAPPING.md:27-29`, 46e760b). Not sent: voice
// assistant `03`, removed because a disputed byte is never written (BudsLink writes `04` for
// it), switch device `0D` (BudsLink gives `0A`), the slide's `07` and `0A`,
// the older previous and next `04` and `05` (PN-OPPO-249), and the call functions `1C`, `1D`.
#[test]
fn only_eight_gesture_functions_are_sent_voice_assistant_removed() {
    let functions: Vec<u8> = FUNCTIONS.iter().map(|f| f.function).collect();
    assert_eq!(functions, [0x00, 0x01, 0x05, 0x06, 0x08, 0x0B, 0x0C, 0x11]);
    assert!(!functions.contains(&0x03), "voice assistant is disputed");
    for function in 0..=u8::MAX {
        let write = [0x01, 0x01, 0x01, 0x02, function];
        assert_eq!(
            refusal(0x0401, &write).is_none(),
            functions.contains(&function),
            "{function:#04x}"
        );
    }
}

// A gesture write sets one gesture of one bud: a count, then that many 4-byte entries `<dev>
// <button> <act> <fn>` (derived-private: PN-OPPO-248), every entry the same bud (`01` left, `02`
// right), the same gesture (single, double, triple tap, hold: `01` to `04`) and the same function,
// each on its own button, never the on-call group `06`. The maker's app writes one entry: a left
// double tap to next is `01 01 01 02 06` (Omega-Destroyer/PairFree
// `data/oneplus/emulator_vectors.json:116`, 46e760b); BudsLink writes one, or every slot asked for
// (opoBudsSocket.js:1125-1153); hakimifr/realme-buds every slot of the bud's gesture
// (`realmebuds/client.py:700-707`, b8122f9).
#[test]
fn a_gesture_write_passes_only_for_one_gesture_of_one_bud() {
    for payload in [
        &[0x01, 0x01, 0x01, 0x02, 0x06][..],
        &[0x01, 0x02, 0x01, 0x02, 0x05],
        &[0x01, 0x02, 0x01, 0x04, 0x08],
        &[0x01, 0x01, 0x03, 0x01, 0x00],
        &[0x02, 0x02, 0x01, 0x03, 0x11, 0x02, 0x02, 0x03, 0x11],
    ] {
        assert!(refusal(0x0401, payload).is_none(), "{payload:02x?}");
    }
    for payload in [
        // empty, no entry, a count that does not match the entries
        &[][..],
        &[0x00],
        &[0x01, 0x01, 0x01, 0x02],
        &[0x02, 0x01, 0x01, 0x02, 0x06],
        &[0x01, 0x01, 0x01, 0x02, 0x06, 0x00],
        // both buds, the on-call group, button 0, slide, long hold
        &[0x01, 0x04, 0x01, 0x04, 0x11],
        &[0x01, 0x04, 0x06, 0x02, 0x1D],
        &[0x01, 0x01, 0x06, 0x02, 0x00],
        &[0x01, 0x01, 0x00, 0x02, 0x00],
        &[0x01, 0x01, 0x01, 0x05, 0x07],
        &[0x01, 0x01, 0x01, 0x06, 0x00],
        &[0x01, 0x01, 0x01, 0x00, 0x00],
        // two buds, two gestures, two functions, one button twice
        &[0x02, 0x01, 0x01, 0x02, 0x06, 0x02, 0x01, 0x02, 0x06],
        &[0x02, 0x01, 0x01, 0x02, 0x06, 0x01, 0x02, 0x03, 0x06],
        &[0x02, 0x01, 0x01, 0x02, 0x06, 0x01, 0x02, 0x02, 0x05],
        &[0x02, 0x01, 0x01, 0x02, 0x06, 0x01, 0x01, 0x02, 0x06],
    ] {
        assert_eq!(
            refusal(0x0401, payload),
            Some(Refusal::Payload(0x0401)),
            "{payload:02x?}"
        );
    }
}

fn set_gesture(function: u8) -> Request {
    Request::SetGesture {
        side: crate::oppo::gestures::Side::Left,
        gesture: crate::oppo::gestures::Gesture::DoubleTap,
        buttons: 0b10,
        function,
    }
}

// Rule G125 and the owner lines: gestures are changed only on a confirmed model whose owner names
// them. Typed out from docs/MODELS.md (derived-private: PN-OPPO-6, PN-OPPO-7, PN-OPPO-8,
// PN-OPPO-9, PN-OPPO-73 to PN-OPPO-76, PN-OPPO-79 to PN-OPPO-86, PN-OPPO-88 to PN-OPPO-92,
// PN-OPPO-94, PN-OPPO-125, PN-OPPO-126, PN-OPPO-128 to PN-OPPO-132, PN-OPPO-134 to PN-OPPO-136,
// PN-OPPO-138 to PN-OPPO-141, PN-OPPO-252 to PN-OPPO-256). The OPPO Enco Buds is on the list since
// its owner's newer line names gestures (PN-OPPO-425: "battery, low latency, gestures, find my
// earbuds"), and the Buds 4 since an owner changed a gesture and used it (provenance: derived-doc:
// pacceka-buddha/BudsControl 7a93986, docs/TESTING.md L39).
#[test]
fn gestures_are_changed_only_where_an_owner_names_them() {
    let named: [u32; 43] = [
        0x06_1012, 0x06_1014, 0x06_1410, 0x06_2010, 0x06_2012, 0x06_2410, 0x06_2412, 0x06_2414,
        0x06_2812, 0x06_2C14, 0x06_3012, 0x06_3412, 0x06_3414, 0x06_3810, 0x06_3C12, 0x06_3C14,
        0x06_4014, 0x06_4412, 0x06_4414, 0x06_4810, 0x06_4812, 0x06_4C12, 0x06_5014, 0x06_5414,
        0x06_5452, 0x06_5852, 0x06_5854, 0x06_5C10, 0x06_5C12, 0x06_6010, 0x06_6452, 0x06_6812,
        0x06_6814, 0x06_6C12, 0x06_7010, 0x06_7014, 0x06_7052, 0x06_7814, 0x06_8010, 0x06_A850,
        0x06_C410, 0x06_D810, 0x06_E410,
    ];
    let mut writes = GESTURE_WRITES.to_vec();
    writes.sort_unstable();
    assert_eq!(writes, named);
    let read = Request::Gestures;
    for m in crate::oppo::models::all_models() {
        assert_eq!(write_off(m, &read), None, "{:06x}", m.product_id);
        let reason = write_off(m, &set_gesture(0x06));
        if typed(m, &set_gesture(0x06)) {
            // Two public sources (`two_sources`).
            assert_eq!(reason, None, "{:06x}", m.product_id);
        } else if m.is_unconfirmed() {
            assert_eq!(reason, Some(NOT_CONFIRMED));
        } else if named.contains(&m.product_id) {
            assert_eq!(reason, None, "{:06x}", m.product_id);
            assert!(m.gestures().is_some(), "{:06x}", m.product_id);
        } else {
            assert_eq!(reason, Some(GESTURES_NOT_NAMED), "{:06x}", m.product_id);
        }
    }
    // The Enco X4 (PN-OPPO-93), and a function the T200 Lite's two public sources do not both list.
    for (id, function) in [(0x06_EC10, 0x06), (0x06_5052, 0x08)] {
        let m = crate::oppo::models::model_by_product_id(id).unwrap();
        assert_eq!(
            write_off(m, &set_gesture(function)),
            Some(GESTURES_NOT_NAMED)
        );
    }
}

// derived-private: PN-OPPO-248 (bit 3 lists `0x0108`, `0x0401`, `0x0416`); also PairFree
// `docs/oneplus/CAPABILITIES.md:10` at 46e760b.
#[test]
fn a_gesture_change_needs_bit_3_on_the_link() {
    let air7pro = crate::oppo::models::model_by_product_id(0x06_4C12).unwrap();
    let write = set_gesture(0x06);
    assert_eq!(
        write_off_on_link(air7pro, &write, None),
        Some(GESTURES_CAPS_NOT_READ)
    );
    assert_eq!(
        write_off_on_link(air7pro, &write, Some(&caps(&[7]))),
        Some(NO_GESTURE_SET)
    );
    assert_eq!(write_off_on_link(air7pro, &write, Some(&caps(&[3]))), None);
    // The read is not gated: a model with a gesture row reads it on any link.
    assert_eq!(write_off_on_link(air7pro, &Request::Gestures, None), None);
    // The owner gate comes first.
    let enco_x4 = crate::oppo::models::model_by_product_id(0x06_EC10).unwrap();
    assert_eq!(
        write_off_on_link(enco_x4, &write, Some(&caps(&[3]))),
        Some(GESTURES_NOT_NAMED)
    );
}

// The hearing profile switch and the custom equalizer list, typed out from the frame layout
// (`AA <7 + len> 00 00 <cmd LE> <seq> <len LE> <payload>`, PN-OPPO-28) with seq 1: switch `0B` on
// (`0x0403 0B 01`, derived-private: PN-OPPO-372; rbc L79 gives `0B` as 11), its read (`0x010D 01 0B`,
// PN-OPPO-30), and the list read (`0x0122`, no payload, PN-OPPO-368; rbc L41).
#[test]
fn the_hearing_switch_and_the_custom_list_pass_with_their_bytes() {
    let on = Request::SetFeatureSwitch(Feature::HearingProfile, true);
    assert_eq!(
        on.encode(1).unwrap(),
        [
            0xAA, 0x09, 0x00, 0x00, 0x03, 0x04, 0x01, 0x02, 0x00, 0x0B, 0x01
        ]
    );
    let read = Request::FeatureSwitches(&crate::oppo::models::HEARING_PROFILE_QUERY);
    assert_eq!(
        read.encode(1).unwrap(),
        [
            0xAA, 0x09, 0x00, 0x00, 0x0D, 0x01, 0x01, 0x02, 0x00, 0x01, 0x0B
        ]
    );
    assert_eq!(
        Request::CustomEqList.encode(1).unwrap(),
        [0xAA, 0x07, 0x00, 0x00, 0x22, 0x01, 0x01, 0x00, 0x00]
    );
    // The list read takes no payload; the custom write stays never sent, whatever its payload
    // (create, save and select, delete: PN-OPPO-368).
    assert_eq!(refusal(0x0122, &[1]), Some(Refusal::Payload(0x0122)));
    for action in [0x01, 0x02, 0x03] {
        assert!(matches!(
            refusal(0x0418, &[action, 0xFA, 0x06, 0x04, 0x00, 0x00]),
            Some(Refusal::NeverSent(_))
        ));
    }
    // The hearing test, its tones and the stored hearing data stay never sent (PN-OPPO-372).
    for command in [0x040D, 0x040E, 0x0411, 0x0415] {
        assert!(matches!(
            refusal(command, &[0x02, 0x01]),
            Some(Refusal::NeverSent(_))
        ));
    }
}

/// The confirmed rows with the switch whose owner line names the hearing profile (derived-private:
/// `OnePlus` Buds 3 PN-OPPO-6, Buds Pro 3 PN-OPPO-7, Nord Buds 3 Pro PN-OPPO-8, Nord Buds 3 PN-OPPO-9,
/// Buds Pro 4 PN-OPPO-74, Nord Buds 4 PN-OPPO-255, Nord Buds 4 Pro PN-OPPO-256; OPPO Enco Air3 Pro
/// PN-OPPO-84, Air5 PN-OPPO-85, Free2 PN-OPPO-91, Free3 PN-OPPO-92, X4 PN-OPPO-93, X PN-OPPO-94;
/// realme Buds Air6 Pro PN-OPPO-129, Air7 Pro PN-OPPO-253, Air8 Pro PN-OPPO-130).
const HEARING_NAMED: [u32; 16] = [
    0x06_3C14, 0x06_4014, 0x06_4414, 0x06_5014, 0x06_7814, 0x06_7014, 0x06_6814, 0x06_5C10,
    0x06_D810, 0x06_2010, 0x06_6010, 0x06_EC10, 0x06_1410, 0x06_3012, 0x06_4C12, 0x06_6C12,
];

// The tier rule for the hearing profile: written only on a confirmed row whose owner line names
// it; another confirmed row with the switch reads it (the Buds 4's line names no feature,
// PN-OPPO-257; the Buds Pro 2, Buds Pro 2R and Buds Air 5 Pro's do not name it, PN-OPPO-10,
// PN-OPPO-75, PN-OPPO-127), and an unconfirmed row reads it too.
#[test]
fn the_hearing_profile_is_written_only_where_an_owner_line_names_it() {
    let mut written = Vec::new();
    for m in crate::oppo::models::all_models() {
        for on in [true, false] {
            let r = Request::SetFeatureSwitch(Feature::HearingProfile, on);
            let off = write_off(m, &r);
            if !m.has(Feature::HearingProfile) {
                continue;
            }
            if typed(m, &r) {
                // Two public sources (`two_sources`).
                assert_eq!(off, None, "{}", m.name);
            } else if m.is_unconfirmed() {
                assert_eq!(off, Some(NOT_CONFIRMED), "{}", m.name);
            } else if HEARING_NAMED.contains(&m.product_id) {
                assert_eq!(off, None, "{}", m.name);
                if on {
                    written.push(m.product_id);
                }
            } else {
                assert_eq!(off, Some(HEARING_NOT_NAMED), "{}", m.name);
            }
        }
    }
    written.sort_unstable();
    let mut named = HEARING_NAMED.to_vec();
    named.sort_unstable();
    // Every named row has the switch: none is lost to a row without it.
    assert_eq!(written, named);
    // Two whose lines do not name it are in the maker's own list (`official`), and nobody is known to have tried it.
    for id in [0x06_2014, 0x06_3414] {
        let m = by_id(id);
        let r = Request::SetFeatureSwitch(Feature::HearingProfile, true);
        assert_eq!(write_off(m, &r), None, "{}", m.name);
        assert!(untried(m, &r), "{}", m.name);
    }
}

// The source sends no command whose bit is clear (derived-private: PN-OPPO-369); the switch change
// `0x0403` is bit 7 (PN-OPPO-247; Sony-Sound-Studio oneplus.rs :424; rbc L109). No bitmap on the link:
// refused, as for gestures.
#[test]
fn the_hearing_profile_needs_switch_changes_in_the_bitmap() {
    let buds3 = by_id(0x06_3C14);
    let on = Request::SetFeatureSwitch(Feature::HearingProfile, true);
    assert_eq!(write_off_on_link(buds3, &on, None), Some(CAPS_NOT_READ));
    let status_only = crate::oppo::bitmap::Capabilities::from_reply(&[0x00]).unwrap();
    // A status alone carries no bitmap: as if none were read.
    assert_eq!(
        write_off_on_link(buds3, &on, Some(&status_only)),
        Some(CAPS_NOT_READ)
    );
    assert_eq!(
        write_off_on_link(buds3, &on, Some(&caps(&[3, 8, 10]))),
        Some(NO_SWITCH_SET)
    );
    assert_eq!(write_off_on_link(buds3, &on, Some(&caps(&[7]))), None);
    // One that only the maker's list opens needs the same.
    let pro2 = by_id(0x06_2014);
    assert_eq!(write_off_on_link(pro2, &on, None), Some(CAPS_NOT_READ));
    assert_eq!(write_off_on_link(pro2, &on, Some(&caps(&[7]))), None);
    // The other switches of the row keep their own gates (in-ear detection: none).
    let in_ear = Request::SetFeatureSwitch(Feature::InEarDetection, true);
    assert_eq!(write_off_on_link(buds3, &in_ear, None), None);
}

/// The confirmed rows with switch `11` whose owner line names dual connection (derived-private:
/// `OnePlus` Buds 3 PN-OPPO-6, Buds Pro 3 PN-OPPO-7, Nord Buds 3 Pro PN-OPPO-8, Nord Buds 3
/// PN-OPPO-9, Buds Clip PN-OPPO-73, Buds Pro 4 PN-OPPO-74, Nord Buds 3r PN-OPPO-81, Nord Buds 4
/// PN-OPPO-255, Nord Buds 4 Pro PN-OPPO-256; OPPO Enco Air3 Pro PN-OPPO-84, Air5 PN-OPPO-85, Air5 Pro
/// PN-OPPO-86, Buds3 Pro PN-OPPO-90, Free2 PN-OPPO-91, X4 PN-OPPO-93; realme Buds Air6 Pro
/// PN-OPPO-129, Air8 Pro PN-OPPO-130, T200 PN-OPPO-135, T200x PN-OPPO-136, T310 PN-OPPO-139, T500 Pro
/// PN-OPPO-141, Wireless 3 `050812` PN-OPPO-148, Air 7 PN-OPPO-252, Air 7 Pro PN-OPPO-253, Air 8
/// PN-OPPO-254). The Air6's line names it too (PN-OPPO-128), but its row has no switch `11`.
const DUAL_NAMED: [u32; 25] = [
    0x06_3C14, 0x06_4014, 0x06_4414, 0x06_5014, 0x06_E410, 0x06_7814, 0x06_5854, 0x06_7014,
    0x06_6814, 0x06_5C10, 0x06_D810, 0x06_C410, 0x06_A850, 0x06_2010, 0x06_EC10, 0x06_3012,
    0x06_6C12, 0x06_5452, 0x06_5852, 0x06_3C12, 0x06_6452, 0x05_0812, 0x06_4812, 0x06_4C12,
    0x06_6812,
];

// The tier rule for dual connection: written only on a confirmed row whose owner line
// names it, on a link whose bitmap lists switch changes; another confirmed row with the switch reads
// it (the Buds 4's line names no feature, PN-OPPO-257; the Buds Pro 2, Buds Pro 2R, Enco Free3,
// Buds Air 5 Pro, Clip, T200 Lite and T500 lines do not name it, PN-OPPO-10, PN-OPPO-75,
// PN-OPPO-92, PN-OPPO-127, PN-OPPO-131, PN-OPPO-137, PN-OPPO-140), and an unconfirmed row reads it
// too. Owner ruling 3 (2026-11-30): an ordinary setting, with no prompt. With no link at hand (the
// app's page) it stays read only on every model: the named rows are a `BY_LINK` row, so the app's
// read-only line does not move.
#[test]
fn dual_connection_is_written_only_where_an_owner_line_names_it() {
    let mut written = Vec::new();
    let link = caps(&[7]);
    for m in crate::oppo::models::all_models() {
        if !m.has(Feature::DualConnection) {
            continue;
        }
        for on in [true, false] {
            let r = Request::SetFeatureSwitch(Feature::DualConnection, on);
            assert!(write_off(m, &r).is_some(), "{}", m.name);
            let off = write_off_on_link(m, &r, Some(&link));
            if typed(m, &r) {
                // Two public sources (`two_sources`).
                assert_eq!(off, None, "{}", m.name);
            } else if m.is_unconfirmed() {
                assert_eq!(off, Some(NOT_CONFIRMED), "{}", m.name);
            } else if DUAL_NAMED.contains(&m.product_id) {
                assert_eq!(off, None, "{}", m.name);
                if on {
                    written.push(m.product_id);
                }
            } else {
                assert_eq!(off, Some(DUAL_NOT_NAMED), "{}", m.name);
            }
        }
    }
    written.sort_unstable();
    let mut named = DUAL_NAMED.to_vec();
    named.sort_unstable();
    // Every named row has the switch: none is lost to a row without it.
    assert_eq!(written, named);
    for id in [0x06_2014, 0x06_6010, 0x06_1C12, 0x06_7052] {
        let m = by_id(id);
        let r = Request::SetFeatureSwitch(Feature::DualConnection, true);
        assert_eq!(write_off_on_link(m, &r, Some(&link)), None, "{}", m.name);
        assert!(untried(m, &r), "{}: the maker's own list alone", m.name);
    }
}

// Like the hearing profile, the switch change `0x0403` needs bit 7 in the bitmap read on the link
// (derived-private: PN-OPPO-369; rbc L109): no bitmap, or one that does not list it, refuses.
#[test]
fn dual_connection_needs_switch_changes_in_the_bitmap() {
    let buds3 = by_id(0x06_3C14);
    for on in [true, false] {
        let r = Request::SetFeatureSwitch(Feature::DualConnection, on);
        assert_eq!(write_off_on_link(buds3, &r, None), Some(CAPS_NOT_READ));
        let status_only = crate::oppo::bitmap::Capabilities::from_reply(&[0x00]).unwrap();
        assert_eq!(
            write_off_on_link(buds3, &r, Some(&status_only)),
            Some(CAPS_NOT_READ)
        );
        assert_eq!(
            write_off_on_link(buds3, &r, Some(&caps(&[3, 29]))),
            Some(NO_SWITCH_SET)
        );
        assert_eq!(write_off_on_link(buds3, &r, Some(&caps(&[7]))), None);
        // `0403 11 <00|01>` (rbc L45, L80).
        assert_eq!(
            r.encode(1).unwrap(),
            [
                0xaa,
                0x09,
                0x00,
                0x00,
                0x03,
                0x04,
                0x01,
                0x02,
                0x00,
                0x11,
                u8::from(on)
            ]
        );
    }
    // Turning it on restarted a real Enco X2 (cnnceart/FlymeEars README.md:147, c10d596): never, whatever the link says.
    let x2 = by_id(0x06_3C10);
    let on = Request::SetFeatureSwitch(Feature::DualConnection, true);
    assert_eq!(
        write_off_on_link(x2, &on, Some(&caps(&[7]))),
        Some(NOT_CONFIRMED)
    );
}

/// The confirmed rows whose owner line names find my earbuds (derived-private: `OnePlus` Buds 3,
/// Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Pro 2 PN-OPPO-6 to PN-OPPO-10, Buds Clip, Buds Pro
/// 4, Buds Pro 2R, Buds Z2, `BulletsWireless` Z2 ANC PN-OPPO-73 to PN-OPPO-77, Nord Buds 2, Nord Buds
/// 2r, Nord Buds 3r PN-OPPO-79 to PN-OPPO-81, Nord Buds 4 PN-OPPO-255, Nord Buds 4 Pro PN-OPPO-256;
/// OPPO Enco Air2 Pro PN-OPPO-82, Air3 Pro, Air5, Air5 Pro PN-OPPO-84 to PN-OPPO-86, Buds2 Pro, Buds3
/// Pro, Free2, Free3, X4, X PN-OPPO-89 to PN-OPPO-94; realme Buds Air 3S PN-OPPO-125, Air 5
/// PN-OPPO-126, Air6, Air6 Pro PN-OPPO-128, PN-OPPO-129, Clip PN-OPPO-131, T300,
/// T310 PN-OPPO-138, PN-OPPO-139, T500 Pro PN-OPPO-141, Air 7 PN-OPPO-252, Air 7 Pro (the Air 7's
/// list, PN-OPPO-253), Air 8 PN-OPPO-254). Not the Enco Buds (its older line says it plays no
/// sound, PN-OPPO-87; the newer names find my earbuds, PN-OPPO-425, and it is left out on purpose),
/// the T200 Lite ("every feature except find my earbuds", PN-OPPO-137) or the T200x
/// (not named; the private notes say both play no tone, PN-OPPO-420). The Buds 4 (its line names no
/// feature, PN-OPPO-257) since two owners rang theirs (derived-doc: pacceka-buddha/BudsControl
/// 7a93986, docs/TESTING.md L38; erratos/OpoMelodyTray 2b3bf7b, docs/protocol.md L128-130). Not the T200 either, although its line names it (PN-OPPO-135): real T200
/// earbuds acknowledge `0400` and make no sound (derived-upstream:
/// `1215chen/realme_buds_watch_controller` 188523b, docs/CALIBRATION.md).
const FIND_NAMED: [u32; 37] = [
    0x06_5414, 0x06_3C14, 0x06_4014, 0x06_4414, 0x06_5014, 0x06_2014, 0x06_E410, 0x06_7814,
    0x06_3414, 0x06_1014, 0x05_0C14, 0x06_2414, 0x06_2C14, 0x06_5854, 0x06_7014, 0x06_6814,
    0x06_3810, 0x06_5C10, 0x06_D810, 0x06_C410, 0x06_8010, 0x06_A850, 0x06_2010, 0x06_6010,
    0x06_EC10, 0x06_1410, 0x06_1012, 0x06_2012, 0x06_3412, 0x06_3012, 0x06_5C12, 0x06_2412,
    0x06_3C12, 0x06_6452, 0x06_4812, 0x06_4C12, 0x06_6812,
];

// Find my earbuds: start and stop are sent only to a confirmed row whose owner line names
// it, on a link whose bitmap lists it; stop is allowed exactly where start is.
#[test]
fn find_is_sent_only_where_an_owner_line_names_it() {
    let link = caps(&[5]);
    let mut sent = Vec::new();
    for m in crate::oppo::models::all_models() {
        let start = write_off_on_link(m, &Request::Find(true), Some(&link));
        let stop = write_off_on_link(m, &Request::Find(false), Some(&link));
        assert_eq!(start, stop, "{}", m.name);
        if m.is_unconfirmed() {
            assert_eq!(start, Some(NOT_CONFIRMED), "{}", m.name);
        } else if FIND_NAMED.contains(&m.product_id) {
            assert_eq!(start, None, "{}", m.name);
            sent.push(m.product_id);
        } else {
            assert_eq!(start, Some(FIND_NOT_NAMED), "{}", m.name);
        }
    }
    sent.sort_unstable();
    let mut named = FIND_NAMED.to_vec();
    named.sort_unstable();
    assert_eq!(sent, named);
    for id in [0x06_2410, 0x06_5052, 0x06_5852, 0x06_5452] {
        let m = by_id(id);
        assert_eq!(
            write_off_on_link(m, &Request::Find(true), Some(&link)),
            Some(FIND_NOT_NAMED),
            "{}",
            m.name
        );
    }
}

// Bit 5 is `0x0400` (derived-private: PN-OPPO-421; realme-buds-control protocol.py L108 `5:
// [0x0400]`; PairFree `docs/oneplus/CAPABILITIES.md` L12). No bitmap, or one with bit 5 clear:
// nothing is sent, as for the other gated commands. The frame is `0400 <01|00>`, both buds, no side
// byte (PN-OPPO-420; PairFree `docs/oneplus/PROTOCOL.md` L122; BudsLink opoBudsSocket.js:987-994).
#[test]
fn find_needs_bit_5_and_goes_out_as_one_byte() {
    let buds3 = by_id(0x06_3C14);
    for on in [true, false] {
        let r = Request::Find(on);
        assert_eq!(write_off_on_link(buds3, &r, None), Some(FIND_CAPS_NOT_READ));
        let status_only = crate::oppo::bitmap::Capabilities::from_reply(&[0x00]).unwrap();
        assert_eq!(
            write_off_on_link(buds3, &r, Some(&status_only)),
            Some(FIND_CAPS_NOT_READ)
        );
        assert_eq!(
            write_off_on_link(buds3, &r, Some(&caps(&[3, 7]))),
            Some(NO_FIND)
        );
        assert_eq!(write_off_on_link(buds3, &r, Some(&caps(&[5]))), None);
        assert_eq!(r.command(), 0x0400);
        assert_eq!(r.reply_command(), 0x8400);
        assert_eq!(
            r.encode(7).unwrap(),
            [
                0xaa,
                0x08,
                0x00,
                0x00,
                0x00,
                0x04,
                0x07,
                0x01,
                0x00,
                u8::from(on)
            ]
        );
    }
}

// The answers to the earbuds' own requests: their own path and list, one source each.
#[test]
fn answers_have_their_own_list_and_say_one_source() {
    let listed: Vec<Option<u16>> = ANSWERED.iter().map(|a| a.command).collect();
    assert_eq!(
        listed,
        [
            Some(0x8500),
            Some(0x850C),
            Some(0x851C),
            Some(0x851D),
            Some(0x8204),
            None
        ]
    );
    for a in ANSWERED {
        assert!(a.source.starts_with("derived-private: PN-OPPO-"));
        assert!(a.second.is_none(), "{}", a.what);
        assert_ne!(a.what, "");
    }
    // none of them is a request this app sends
    for a in ANSWERED.iter().filter_map(|a| a.command) {
        assert!(encode(a, 1, &[0x00]).is_err());
    }
}

#[test]
fn only_the_listed_answers_pass() {
    let payloads: [&[u8]; 8] = [
        &[0x00, 1, 2, 3, 4],
        &[0x00, 0x01, 0x00],
        &[0x00, 0x00, 0x00],
        &[0x01],
        &[0x00, 0xF2],
        &[0x00, 0xF4],
        &[0x01, 0xF4],
        b"\x00\xf4{}",
    ];
    for command in 0..=u16::MAX {
        let passes = payloads
            .iter()
            .any(|p| encode_answer(command, 1, p).is_ok());
        let group = (command & 0x7FFF) >> 8;
        let expected = command & 0x8000 != 0
            && ([0x8500, 0x850C, 0x851C, 0x851D, 0x8204].contains(&command)
                || ![0x01, 0x02, 0x03, 0x04, 0x05, 0x0F].contains(&group));
        assert_eq!(passes, expected, "{command:#06x}");
    }
}

#[test]
fn an_answer_with_another_payload_is_refused() {
    for (command, payload) in [
        (0x8500, &[0x00, 1, 2, 3][..]),
        (0x8500, &[0x01, 1, 2, 3, 4]),
        (0x850C, &[0x00, 0x00, 0x00]),
        (0x851C, &[0x00, 0x01, 0x00]),
        (0x851D, &[0x00]),
        (0x8204, &[0x00, 0xF3]),
        (0x8204, &[0x01, 0xF2]),
        (0x8204, b"\x00\xf4{\"cmd\":5}"),
        (0x8204, b"\x00\xf4[1]"),
        (0x8204, b"\x00\xf4{\"cmd\":\"x\""),
        (0x8601, &[0x00]),
        (0x8601, &[0x01, 0x00]),
    ] {
        assert_eq!(
            encode_answer(command, 1, payload),
            Err(Refusal::Payload(command)),
            "{command:#06x} {payload:?}"
        );
    }
    assert!(encode_answer(0x8204, 1, b"\x00\xf4{\"cmd\":\"log\"}").is_ok());
    // a request, and a reply in a known group that is not on the list
    assert_eq!(
        encode_answer(0x0500, 1, &[0x00, 1, 2, 3, 4]),
        Err(Refusal::NotListed(0x0500))
    );
    assert_eq!(
        encode_answer(0x8106, 1, &[0x01]),
        Err(Refusal::NotListed(0x8106))
    );
}

// The init requests of the paced session: their own path and list.
#[test]
fn init_requests_have_their_own_list() {
    let listed: Vec<u16> = INIT_SENT.iter().map(|s| s.command).collect();
    assert_eq!(listed, [0x0200, 0x0201, 0x0205, 0x012F]);
    for s in INIT_SENT {
        assert!(s.source.starts_with("derived-private: PN-OPPO-"));
        let second = s.second.expect(s.what);
        assert!(second.agrees_id(s.command), "{:#06x}", s.command);
    }
    // 0x0200, 0x0201 and 0x012F stay out of the plain request path
    for command in [0x0200, 0x0201, 0x012F] {
        assert_eq!(encode(command, 1, &[]), Err(Refusal::NotListed(command)));
    }
}

#[test]
fn the_init_path_lets_out_its_requests_and_the_plain_ones() {
    for (command, payload) in [
        (0x0200, &[][..]),
        (0x0201, &[0x01]),
        (0x0201, &[0x03]),
        (0x0205, &[0x01, 0x02]),
        (0x0205, &[0x02, 0x01, 0x03]),
        (0x0205, &[0x03, 0x01, 0x02, 0x03]),
        // the plain requests pass too
        (0x0100, &[]),
        (0x0106, &[]),
        (0x010C, &[0x01, 0x01]),
        // a batch of three reads
        (
            0x012F,
            &[
                0x03, 0x06, 0x01, 0x00, 0x00, 0x0C, 0x01, 0x02, 0x00, 0x01, 0x01, 0x0F, 0x01, 0x00,
                0x00,
            ],
        ),
    ] {
        assert!(
            encode_init(command, 1, payload).is_ok(),
            "{command:#06x} {payload:?}"
        );
    }
}

#[test]
fn the_init_path_refuses_anything_else() {
    for (command, payload) in [
        (0x0200, &[0x00][..]),
        (0x0201, &[0x04]),
        (0x0201, &[0xF1]),
        (0x0201, &[]),
        (0x0205, &[0x00]),
        (0x0205, &[0x01, 0xF1]),
        (0x0205, &[0x02, 0x02, 0x01]),
        (0x0205, &[0x02, 0x01, 0x01]),
        (0x0205, &[0x03, 0x01, 0x02]),
        (0x0205, &[0x04, 0x01, 0x02, 0x03, 0x04]),
        // a batch: count wrong, a write inside, a read with a payload we do not send, a nested
        // batch, a cut item, bytes left over
        (0x012F, &[0x02, 0x06, 0x01, 0x00, 0x00]),
        (0x012F, &[0x01, 0x06, 0x04, 0x01, 0x00, 0x00]),
        (0x012F, &[0x01, 0x0C, 0x01, 0x02, 0x00, 0x02, 0x01]),
        (0x012F, &[0x01, 0x2F, 0x01, 0x00, 0x00]),
        (0x012F, &[0x01, 0x06, 0x01, 0x01, 0x00]),
        (0x012F, &[0x01, 0x06, 0x01, 0x00, 0x00, 0x00]),
        (0x012F, &[0x01, 0x07, 0x01, 0x00, 0x00]),
    ] {
        assert!(
            encode_init(command, 1, payload).is_err(),
            "{command:#06x} {payload:?}"
        );
    }
    // the denylist still wins, and a command on no list is refused
    assert_eq!(
        encode_init(0x040B, 1, &[0x01]),
        Err(Refusal::NeverSent("Device action"))
    );
    // no ring and no change on this path, though `encode` lets each out (find my earbuds left the
    // denylist for `SENT`)
    for (command, payload) in [
        (0x0400, &[0x01][..]),
        (0x0400, &[0x00]),
        (0x0403, &[0x04, 0x01]),
        (0x0404, &[0x01, 0x01, 0x01]),
        (0x0406, &[0x00]),
        (0x041B, &[0xFB, 0x05, 0x00]),
    ] {
        assert!(encode(command, 1, payload).is_ok(), "{command:#06x}");
        assert_eq!(
            encode_init(command, 1, payload),
            Err(Refusal::NotListed(command))
        );
    }
    assert_eq!(encode_init(0x0130, 1, &[]), Err(Refusal::NotListed(0x0130)));
}

// The owner's yes of 2027-01-01 covers one action of `0x0418`: 02, a change of a curve already saved.
// Every other action, adding (01) and deleting (03) among them, is refused by both encoders.
#[test]
fn only_a_change_of_a_saved_curve_leaves_the_app() {
    let six = curve(&SIX_BANDS, [0xFA, 0x06], 0);
    assert!(encode_custom_eq(0x06_4414, 1, &six).is_ok());
    for action in 0..=u8::MAX {
        let mut payload = six.clone();
        payload[0] = action;
        assert!(refusal(0x0418, &payload).is_some(), "{action:#x}");
        let sent = encode_custom_eq(0x06_4414, 1, &payload);
        if action == CURVE_CHANGE {
            assert!(sent.is_ok());
        } else {
            assert!(matches!(sent, Err(Refusal::NeverSent(_))), "{action:#x}");
        }
    }
    assert!(matches!(
        encode_custom_eq(0x06_4414, 1, &[]),
        Err(Refusal::NeverSent(_))
    ));
}

#[test]
fn a_curve_is_the_exact_frame() {
    // Preset 4, "Gym", six bands: -6, -1, 0, 1, 2, 6.
    let mut payload = vec![0x02, 0xFA, 0x06, 0x04, 0x03, b'G', b'y', b'm', 0x06];
    for (hz, gain) in SIX_BANDS
        .iter()
        .zip([0xFA_u8, 0xFF, 0x00, 0x01, 0x02, 0x06])
    {
        payload.extend(hz.to_le_bytes());
        payload.push(gain);
    }
    let frame = encode_custom_eq(0x06_4414, 7, &payload).unwrap();
    assert_eq!(frame[..6], [0xAA, 0x22, 0x00, 0x00, 0x18, 0x04]);
    assert_eq!(frame[9..], payload[..]);
}

#[test]
fn a_curve_outside_what_the_sources_give_is_refused() {
    let refused = |model, payload: &[u8]| encode_custom_eq(model, 1, payload).unwrap_err();
    let good = curve(&SIX_BANDS, [0xFA, 0x06], 0);
    // A model whose curves are not changed.
    assert_eq!(refused(0x05_0410, &good), Refusal::NotListed(0x0418));
    // Six bands on a ten-band model, and ten on a six-band one.
    assert_eq!(refused(0x06_7814, &good), Refusal::Payload(0x0418));
    let ten = curve(&TEN_BANDS, [0xFA, 0x06], 0);
    assert!(encode_custom_eq(0x06_7814, 1, &ten).is_ok());
    assert_eq!(refused(0x06_4414, &ten), Refusal::Payload(0x0418));
    // Other frequencies, a range past -6 to +6, min above max, a gain outside the record's range.
    for payload in [
        curve(&[100, 170, 400, 4300, 9500, 12_000], [0xFA, 0x06], 0),
        curve(&SIX_BANDS, [0xF9, 0x06], 0),
        curve(&SIX_BANDS, [0xFA, 0x07], 0),
        curve(&SIX_BANDS, [0x01, 0xFF], 0),
        curve(&SIX_BANDS, [0xFB, 0x05], 6),
    ] {
        assert_eq!(refused(0x06_4414, &payload), Refusal::Payload(0x0418));
    }
    // Cut short, a byte too many, a name that is not text.
    assert_eq!(
        refused(0x06_4414, &good[..good.len() - 1]),
        Refusal::Payload(0x0418)
    );
    let mut long = good.clone();
    long.push(0);
    assert_eq!(refused(0x06_4414, &long), Refusal::Payload(0x0418));
    let mut name = good;
    name[5] = 0xFF;
    assert_eq!(refused(0x06_4414, &name), Refusal::Payload(0x0418));
}

/// A `0x0418` change of preset 4, "Gym": `range` is its min and max, `gain` every band's.
fn curve(bands: &[u16], range: [u8; 2], gain: u8) -> Vec<u8> {
    let mut out = vec![0x02, range[0], range[1], 0x04, 0x03, b'G', b'y', b'm'];
    out.push(u8::try_from(bands.len()).unwrap());
    for hz in bands {
        out.extend(hz.to_le_bytes());
        out.push(gain);
    }
    out
}

// Each model whose curves are changed is one whose curves are read, listed under one maker's source,
// and its bands are those the catalogue gives.
#[test]
fn every_model_whose_curves_change_has_a_maker_s_source() {
    use crate::oppo::models::CUSTOM_EQ_MODELS;
    let mut all: Vec<u32> = HEYMELODY_CURVES.into_iter().chain(REALME_CURVES).collect();
    all.sort_unstable();
    let mut read = CUSTOM_EQ_MODELS.to_vec();
    read.sort_unstable();
    assert_eq!(all, read);
    for source in [HEYMELODY_CURVE_SOURCE, REALME_CURVE_SOURCE] {
        assert!(source.agrees_id(0x0418) && !source.label().is_empty());
    }
    assert!(TEN_BAND_CURVES.iter().all(|m| HEYMELODY_CURVES.contains(m)));
    assert_eq!(curve_bands(0x06_4414), Some(&SIX_BANDS[..]));
    assert_eq!(curve_bands(0x06_7814), Some(&TEN_BANDS[..]));
    assert_eq!(curve_bands(0x06_1C12), Some(&REALME_PRO_BANDS[..]));
    assert_eq!(
        curve_bands(0x06_3012),
        Some(&[100, 170, 400, 4300, 9500, 12_000][..])
    );
    assert_eq!(curve_bands(0x05_0410), None);
}
