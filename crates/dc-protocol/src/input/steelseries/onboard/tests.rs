//! Synthetic reports in the format tested against the GG 1.1.5 firmware.
//! See docs/research/input/aerox-gen2-lighting.md for the protocol.

use super::*;
use crate::input::{Family, find, models};
use dc_core::input::Colour;

// Independent fixtures. The three static zones intentionally have different colours.
const TABLE: [u8; 32] = [
    3, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 255, 0, 0, 0, 0, 2, 0, 0, 255, 0, 0, 0, 0, 3, 0,
    0, 0,
];
const STATIC: [u8; 56] = [
    255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 78, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255,
    255, 255, 255, 17, 33, 222, 1, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 77, 88, 99,
    2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

fn report(header: &[u8], data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0];
    bytes.extend_from_slice(header);
    bytes.extend_from_slice(data);
    bytes.resize(65, 0);
    bytes
}

fn colour(zone: LiveZone, [r, g, b]: [u8; 3]) -> LiveLights {
    LiveLights::Colour {
        zone,
        colour: Colour { r, g, b },
    }
}

#[test]
fn only_the_two_gen2_products_can_use_the_program_guard() {
    for model in models() {
        let supported = model.vendor == 0x1038 && matches!(model.product, 0x1890 | 0x1892);
        assert_eq!(Lighting::for_model(model).is_some(), supported);
        if !supported {
            for command in [0x11, 0x51] {
                assert!(Frame::aerox_program(model, report(&[command, 2], &[])).is_none());
            }
            for command in [0x20, 0x60] {
                let stage = report(&[command, 56, 0x94, 0], &STATIC);
                assert!(Frame::aerox_program(model, stage).is_none());
            }
        }
    }
}

#[test]
fn only_reads_can_address_the_receivers_copy_directly() {
    for (product, read, stage, commit) in [(0x1892, 0xA0, 0x20, 0x11), (0x1890, 0xE0, 0x60, 0x51)] {
        let model = find(0x1038, product).unwrap();
        let lights = Lighting::for_model(model).unwrap();
        assert_eq!(lights.mirrored(), product == 0x1890);
        let program = Program::parse(&STATIC).unwrap();
        for (ask, expected) in [
            (Request::Layout, report(&[read, 32, 0x74, 0], &[])),
            (Request::Read, report(&[read, 56, 0x94, 0], &[])),
            (
                Request::Stage(program),
                report(&[stage, 56, 0x94, 0], &STATIC),
            ),
            (Request::Commit, report(&[commit, 2], &[])),
        ] {
            let exchange = lights.request(ask, false).unwrap();
            assert!(exchange.read);
            let frame = exchange.frame.unwrap();
            assert_eq!(frame.bytes(), expected);
            assert!(Frame::new(Family::SteelSeries, expected.clone()).is_err());
            assert!(Frame::unread(model, expected.clone()).is_err());
            let mirror = lights.request(ask, true);
            if product == 0x1890 && matches!(ask, Request::Read | Request::Layout) {
                let mut local = expected;
                local[1] = 0xA0;
                assert_eq!(mirror.unwrap().frame.unwrap().bytes(), local);
            } else {
                assert!(mirror.is_none());
            }
        }
    }
}

#[test]
fn guards_reject_other_lengths_offsets_routes_commands_and_dirty_padding() {
    for (product, read, stage, commit) in [(0x1892, 0xA0, 0x20, 0x11), (0x1890, 0xE0, 0x60, 0x51)] {
        let model = find(0x1038, product).unwrap();
        let refused = |bytes| Frame::aerox_program(model, bytes).is_none();
        for original in [
            report(&[read, 32, 0x74, 0], &[]),
            report(&[read, 56, 0x94, 0], &[]),
            report(&[stage, 56, 0x94, 0], &STATIC),
            report(&[commit, 2], &[]),
        ] {
            assert!(refused(original[..64].to_vec()));
            let mut long = original.clone();
            long.push(0);
            assert!(refused(long));
            for at in [0, 2, 3, 4, 64] {
                let mut other = original.clone();
                other[at] ^= 1;
                assert!(refused(other), "byte {at}");
            }
        }
        for op in [commit, commit ^ 0x40, 0x91, 0xD1] {
            for selector in 0..=u8::MAX {
                let allowed = op == commit && selector == 2;
                assert_eq!(!refused(report(&[op, selector], &[])), allowed);
            }
        }
        assert!(refused(report(&[stage ^ 0x40, 56, 0x94, 0], &STATIC)));
        for op in [0x21, 0x61, 0x22, 0x62, 0x23, 0x63, 0x2B, 0x6B, 0x2D, 0x6D] {
            assert!(refused(report(&[op, 1], &[])));
        }
    }
}

#[test]
fn every_fixed_byte_of_a_program_is_checked_in_both_directions() {
    let model = find(0x1038, 0x1892).unwrap();
    let lights = Lighting::for_model(model).unwrap();
    for at in 0..STATIC.len() {
        if matches!(at, 8..=10 | 24..=26 | 40..=42) {
            continue;
        }
        let mut wrong = STATIC;
        wrong[at] ^= 2;
        let reply = report(&[0xA0], &wrong);
        assert_eq!(
            lights.answer(Request::Read, false, &reply),
            Answer::Unknown,
            "byte {at}"
        );
        assert!(Frame::aerox_program(model, report(&[0x20, 56, 0x94, 0], &wrong)).is_none());
    }
    assert!(Program::parse(&STATIC[..55]).is_none());
    for at in 0..TABLE.len() {
        let mut wrong = TABLE;
        wrong[at] ^= 1;
        assert_eq!(
            lights.answer(Request::Layout, false, &report(&[0xA0], &wrong)),
            Answer::Unknown
        );
    }
}

#[test]
fn a_single_zone_never_overwrites_its_neighbours_or_disables_an_animation() {
    let program = Program::parse(&STATIC).unwrap();
    let mut off = STATIC;
    for range in [8..11, 24..27, 40..43] {
        off[range].fill(0);
    }
    assert_eq!(
        program.with_lights(colour(LiveZone::All, [0; 3])),
        Some(Program(off))
    );
    let mut rainbow = off;
    rainbow[48] = 1;
    let animated = program.with_lights(LiveLights::Rainbow).unwrap();
    assert_eq!(animated, Program(rainbow));
    let rgb = [18, 52, 86];
    let mut all = off;
    for (zone, range) in [
        (LiveZone::Top, 8..11),
        (LiveZone::Middle, 24..27),
        (LiveZone::Bottom, 40..43),
    ] {
        let mut changed = STATIC;
        changed[range.clone()].copy_from_slice(&rgb);
        all[range].copy_from_slice(&rgb);
        assert_eq!(
            program.with_lights(colour(zone, rgb)),
            Some(Program(changed))
        );
        assert_eq!(animated.with_lights(colour(zone, rgb)), None);
    }
    assert_eq!(
        animated.with_lights(colour(LiveZone::All, rgb)),
        Some(Program(all))
    );
}

#[test]
fn receipts_must_match_the_endpoint_operation_and_report_size() {
    let program = Program::parse(&STATIC).unwrap();
    for (product, read, stage, commit) in [(0x1892, 0xA0, 0x20, 0x11), (0x1890, 0xE0, 0x60, 0x51)] {
        let lights = Lighting::for_model(find(0x1038, product).unwrap()).unwrap();
        for (ask, reply, accepted) in [
            (Request::Layout, report(&[read], &TABLE), Answer::Accepted),
            (
                Request::Read,
                report(&[read], &STATIC),
                Answer::Program(program),
            ),
            (
                Request::Stage(program),
                report(&[stage, 0], &[]),
                Answer::Accepted,
            ),
            (Request::Commit, report(&[commit, 0], &[]), Answer::Accepted),
        ] {
            let answer = |data: &[u8]| lights.answer(ask, false, data);
            assert_eq!(answer(&reply), accepted);
            for len in 0..65 {
                assert_eq!(answer(&reply[..len]), Answer::Other);
            }
            assert_eq!(answer(&report(&[0x40, 0xff], &[])), Answer::Asleep);
            let mut wrong = reply.clone();
            wrong[0] = 1;
            assert_eq!(answer(&wrong), Answer::Other);
            let mut routed = reply.clone();
            routed[1] ^= 0x40;
            assert_eq!(answer(&routed), Answer::Other);
            if product == 0x1890 && matches!(ask, Request::Layout | Request::Read) {
                assert_eq!(lights.answer(ask, true, &reply), Answer::Other);
                assert_eq!(lights.answer(ask, true, &routed), accepted);
            }
            if matches!(ask, Request::Stage(_) | Request::Commit) {
                for status in [1, 2, 3, 0xff] {
                    assert_eq!(answer(&report(&[reply[1], status], &[])), Answer::Refused);
                }
            }
        }
        // The two reads have the same echo. An old reply cannot pass as the other layout.
        assert_eq!(
            lights.answer(Request::Read, false, &report(&[read], &TABLE)),
            Answer::Unknown
        );
        assert_eq!(
            lights.answer(Request::Layout, false, &report(&[read], &STATIC)),
            Answer::Unknown
        );
    }
}

#[test]
fn each_program_operation_names_the_firmware_record_and_the_gg_transport() {
    for item in COMMANDS {
        let [record, transport] = item.proofs;
        assert_eq!(record.real, matches!(item.command, 0xE0 | 0x60 | 0x51));
        assert!(
            record
                .url
                .ends_with("/docs/research/input/aerox-gen2-lighting.md#reports")
        );
        assert!(crate::sources::official(transport.url).is_some());
        let basis = crate::sources::basis(item.command, item.name, item.proofs.map(|p| p.url));
        assert_eq!(basis.lacks(item.command), None);
        if let Purpose::Change { read_back } = item.purpose {
            assert!(
                COMMANDS
                    .iter()
                    .any(|other| other.command == read_back && other.purpose == Purpose::Ask)
            );
        }
    }
}
