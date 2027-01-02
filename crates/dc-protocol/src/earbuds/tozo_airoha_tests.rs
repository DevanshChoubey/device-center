//! TOZO's products on Airoha's SDK.
//!
//! derived-doc: `PairFree` 67877f47, `docs/tozo/PROTOCOL.md` section 10.1 (TOZO 5.5.2), read 2027-01-01. The values in the
//! answers are ours.

use super::frame::Frame;
use super::guard;
use super::models::{detect, model_by_name};
use super::*;
use crate::model::{DeviceFacts, SPP_UUID};

/// TOZO's app writes mode byte 0 for noise cancelling, on products that are all on AB1562 chips. The same project's reading of
/// JBL's app says that an AB1562 wants 1, and a real `Wave Beam 2` dropped its link on 0: known harm, so noise control is closed.
#[test]
fn noise_control_is_closed() {
    for m in super::models::all().filter(|m| m.protocol == Protocol::TozoAiroha) {
        assert_eq!(m.offers().count(), 0, "{}", m.name);
        assert_eq!(
            guard::change(m, What::Noise, Choice::Off, None, 0),
            Err(guard::Refused::NotOnModel)
        );
    }
    assert_eq!(super::question(Protocol::TozoAiroha, What::Noise), None);
}

#[test]
fn only_the_asked_earbuds_battery_is_taken() {
    let model = model_by_name("TOZO-NC9 Plus").unwrap();
    let read = |payload: &[u8]| {
        let frame = Frame {
            command: 0x0CD6,
            payload: payload.to_vec(),
        };
        heard(model, &frame)
    };
    assert_eq!(read(&[0, 1, 70]), []);
    assert_eq!(
        read(&[0, 0, 70]),
        [Heard::Role {
            leads: true,
            level: Some(70)
        }]
    );
}

/// `TOZO-NC9`, `-NC9 Pro`, `-T10`, `-T10S`, `-T6` and `-T6S` are sold on both stacks, and only the advert tells which, which
/// our link does not pass on: none of them is a model.
#[test]
fn a_name_on_both_stacks_is_no_model() {
    for name in [
        "TOZO-NC9",
        "TOZO-NC9 Pro",
        "TOZO-T10",
        "TOZO-T10S",
        "TOZO-T6",
        "TOZO-T6S",
    ] {
        assert!(model_by_name(name).is_none(), "{name}");
    }
}

/// The name has a hyphen where the products on TOZO's own protocol have a space, and the service decides.
#[test]
fn one_is_opened_only_with_airohas_service() {
    let facts = |uuids| DeviceFacts {
        name: Some("TOZO-NC9 Plus"),
        modalias: None,
        uuids,
    };
    assert!(detect(&facts(&[SPP_UUID])).is_none());
    assert!(detect(&facts(&[models::AIROHA_UUID])).is_some());
}
