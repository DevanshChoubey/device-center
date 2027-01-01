//! TOZO's products on Airoha's SDK.
//!
//! derived-doc: `PairFree` 67877f47, `docs/tozo/PROTOCOL.md` section 10.1 (TOZO 5.5.2), read 2027-01-01. The values in the
//! answers are ours.

use super::frame::Frame;
use super::guard;
use super::models::{detect, model_by_name};
use super::*;
use crate::model::{DeviceFacts, SPP_UUID};

#[test]
fn the_noise_state_is_the_raw_filter() {
    let model = model_by_name("TOZO-NC9").unwrap();
    let read = |filter| {
        let frame = Frame {
            command: 0x0901,
            payload: vec![5, 0, 0, filter],
        };
        heard(model, &frame)
    };
    for (filter, ours) in [(0, 0), (1, 1), (3, 1), (9, 2)] {
        assert_eq!(read(filter), [Heard::Setting(What::Noise, ours)]);
    }
    assert_eq!(read(4), []);
}

#[test]
fn each_choice_is_written_in_the_apps_form() {
    let model = model_by_name("TOZO-NC9").unwrap();
    for (choice, payload) in [
        (Choice::NoiseCancelling, &[0, 0x0A, 1, 0, 1][..]),
        (Choice::Transparency, &[0, 0x0A, 9, 4, 1]),
        (Choice::Off, &[0, 0x0B, 1]),
    ] {
        let bytes = guard::change(model, What::Noise, choice, None, 0).unwrap();
        assert_eq!(&bytes[4..6], [0x06, 0x0E], "{choice:?}");
        assert_eq!(&bytes[6..], payload, "{choice:?}");
    }
}

/// The name has a hyphen where the products on TOZO's own protocol have a space, and the service decides.
#[test]
fn one_is_opened_only_with_airohas_service() {
    let facts = |uuids| DeviceFacts {
        name: Some("TOZO-NC9"),
        modalias: None,
        uuids,
    };
    assert!(detect(&facts(&[SPP_UUID])).is_none());
    assert!(detect(&facts(&[models::AIROHA_UUID])).is_some());
}
