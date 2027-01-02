//! Skullcandy's Rail, against messages laid out as the reading has them.
//!
//! derived-doc: `PairFree` 67877f47, `docs/skullcandy/PROTOCOL.md` sections 14 and 16 (the Skullcandy app 5.0.6), read 2027-01-01.
//! The values in the answers are ours.

use super::frame::Frame;
use super::guard;
use super::models::{Model, detect, model_by_name};
use super::*;
use crate::model::{DeviceFacts, SPP_UUID};

fn model(name: &str) -> &'static Model {
    model_by_name(name).unwrap()
}

fn says(name: &str, command: u16, payload: &[u8]) -> Vec<Heard> {
    let frame = Frame {
        command,
        payload: payload.to_vec(),
    };
    heard(model(name), &frame)
}

/// The reading writes filter 4 for the outside sound and reads 9 to 11 as it, and on Airoha's chips 4 is a noise cancelling
/// filter: it contradicts itself, so noise control is closed. It is not read either.
#[test]
fn noise_control_is_closed() {
    for name in ["Rail", "Rail ANC"] {
        assert_eq!(model(name).offers().count(), 0, "{name}");
        assert_eq!(
            guard::change(model(name), What::Noise, Choice::Off, None, 0),
            Err(guard::Refused::NotOnModel)
        );
        assert_eq!(super::question(Protocol::SkullcandyRail, What::Noise), None);
    }
}

/// Only the battery of the earbud that was asked about is taken: TOZO's reading of the same reply has the two levels there
/// where this one has the role and the level (`docs/earbuds-id-audit.md`, TOZO).
#[test]
fn only_the_asked_earbuds_battery_is_taken() {
    assert_eq!(says("Rail", 0x0CD6, &[0, 1, 70]), []);
    assert_eq!(
        says("Rail", 0x0CD6, &[0, 0, 70]),
        [Heard::Role {
            leads: true,
            level: Some(70)
        }]
    );
}

/// The name "Rail" is common, so the model is taken only with the service.
#[test]
fn a_rail_is_one_only_with_airohas_service() {
    let facts = |uuids| DeviceFacts {
        name: Some("Rail"),
        modalias: None,
        uuids,
    };
    assert!(detect(&facts(&[SPP_UUID])).is_none());
    assert!(detect(&facts(&[models::SKULLCANDY_UUID])).is_some());
}
