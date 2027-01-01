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

#[test]
fn the_noise_state_is_read_from_the_module_as_the_app_reads_it() {
    let read = |state| says("Rail ANC", 0x0901, &[5, 0, 0, state]);
    for (state, ours) in [(1, 1), (4, 1), (9, 2), (11, 2), (0, 0), (5, 0)] {
        assert_eq!(
            read(state),
            [Heard::Setting(What::Noise, ours)],
            "state {state}"
        );
    }
    assert_eq!(says("Rail ANC", 0x0901, &[5, 0, 2]), [Heard::Refused]);
}

#[test]
fn each_choice_is_written_in_the_form_of_the_chip() {
    for (choice, payload) in [
        (Choice::NoiseCancelling, &[0, 0x0A, 3, 0, 1][..]),
        (Choice::Transparency, &[0, 0x0A, 4, 4, 1]),
        (Choice::Off, &[0, 0x0B, 1]),
    ] {
        let bytes = guard::change(model("Rail ANC"), What::Noise, choice, None, 0).unwrap();
        assert_eq!(&bytes[..2], [0x05, 0x5A], "{choice:?}");
        assert_eq!(&bytes[4..6], [0x06, 0x0E], "{choice:?}");
        assert_eq!(&bytes[6..], payload, "{choice:?}");
    }
    assert!(guard::change(model("Rail"), What::Noise, Choice::NoiseCancelling, None, 0).is_err());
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
