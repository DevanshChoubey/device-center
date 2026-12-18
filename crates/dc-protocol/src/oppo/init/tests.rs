//! Expected values: derived-private PN-OPPO-405, PN-OPPO-411 and PN-OPPO-412, laid out by hand.

use super::*;
use crate::oppo::models::Feature;

#[test]
fn the_counter_runs_from_01_to_bf() {
    assert_eq!(next_paced_seq(0x00), 0x01);
    assert_eq!(next_paced_seq(0x01), 0x02);
    assert_eq!(next_paced_seq(0xBE), 0xBF);
    assert_eq!(next_paced_seq(0xBF), 0x01);
    // never the switch read's 00, the battery read's F0 or C0-DF
    let mut seq = 0;
    for _ in 0..600 {
        seq = next_paced_seq(seq);
        assert!((0x01..=0xBF).contains(&seq));
    }
}

#[test]
fn offered_codes_are_counted() {
    assert_eq!(
        offered_codes(&[
            0x00, 0x09, 0x01, 0x02, 0x03, 0x04, 0x08, 0x0B, 0xF1, 0xF2, 0xF3
        ]),
        Some(vec![0x01, 0x02, 0x03, 0x04, 0x08, 0x0B, 0xF1, 0xF2, 0xF3])
    );
    assert_eq!(
        offered_codes(&[0x00, 0x02, 0x02, 0x01]),
        Some(vec![0x02, 0x01])
    );
    assert_eq!(offered_codes(&[0x00, 0x00]), Some(vec![]));
    assert_eq!(offered_codes(&[0x00, 0x03, 0x01]), None);
    assert_eq!(offered_codes(&[0x01, 0x01, 0x01]), None);
    assert_eq!(offered_codes(&[0x00]), None);
}

#[test]
fn a_batch_reply_is_its_answers() {
    // two answers (battery, noise), then one cut short
    let frame = Frame {
        command: BATCH_REPLY,
        seq: 7,
        payload: vec![
            0x00, 0x03, 0x06, 0x01, 0x04, 0x00, 0x00, 0x01, 0x01, 0x64, 0x0C, 0x01, 0x02, 0x00,
            0x00, 0x02, 0x0D, 0x01, 0x09, 0x00, 0x00,
        ],
    };
    assert_eq!(
        unbatch(&frame),
        [
            Frame {
                command: 0x8106,
                seq: 7,
                payload: vec![0x00, 0x01, 0x01, 0x64]
            },
            Frame {
                command: 0x810C,
                seq: 7,
                payload: vec![0x00, 0x02]
            }
        ]
    );
    // fewer answers than the count says, an empty list, another command
    let short = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![0x00, 0x02, 0x0F, 0x01, 0x02, 0x00, 0x00, 0x01],
    };
    assert_eq!(unbatch(&short).len(), 1);
    let empty = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![0x00, 0x00],
    };
    assert_eq!(unbatch(&empty), []);
    let other = Frame {
        command: 0x8106,
        seq: 1,
        payload: vec![0x00, 0x01, 0x06, 0x01, 0x00, 0x00],
    };
    assert_eq!(unbatch(&other), []);
    // a non-zero status, and an answer naming the batch itself
    let refused = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![0x01, 0x01, 0x06, 0x01, 0x00, 0x00],
    };
    assert_eq!(unbatch(&refused), []);
    let nested = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![
            0x00, 0x02, 0x2F, 0x01, 0x00, 0x00, 0x0F, 0x01, 0x01, 0x00, 0x00,
        ],
    };
    assert_eq!(
        unbatch(&nested),
        [Frame {
            command: 0x810F,
            seq: 1,
            payload: vec![0x00]
        }]
    );
}

#[test]
fn init_requests_are_laid_out() {
    static IDS: [Feature; 2] = [Feature::InEarDetection, Feature::DualConnection];
    assert_eq!(
        InitRequest::BroadcastCodes.encode(3).unwrap(),
        [0xAA, 0x07, 0x00, 0x00, 0x00, 0x02, 0x03, 0x00, 0x00]
    );
    assert_eq!(
        InitRequest::Subscribe(vec![0x01, 0x02, 0x03])
            .encode(4)
            .unwrap(),
        [
            0xAA, 0x0B, 0x00, 0x00, 0x05, 0x02, 0x04, 0x04, 0x00, 0x03, 0x01, 0x02, 0x03
        ]
    );
    assert_eq!(
        InitRequest::Subscribe(vec![0x01, 0x02]).encode(4).unwrap(),
        [
            0xAA, 0x0A, 0x00, 0x00, 0x05, 0x02, 0x04, 0x03, 0x00, 0x02, 0x01, 0x02
        ]
    );
    assert_eq!(
        InitRequest::SubscribeOne(0x03).encode(9).unwrap(),
        [0xAA, 0x08, 0x00, 0x00, 0x01, 0x02, 0x09, 0x01, 0x00, 0x03]
    );
    let batch = InitRequest::Batch(vec![
        Request::FeatureSwitches(&IDS),
        Request::NoiseControl,
        Request::Battery,
    ]);
    assert_eq!(
        batch.payload(),
        [
            0x03, 0x0D, 0x01, 0x03, 0x00, 0x02, 0x04, 0x11, 0x0C, 0x01, 0x02, 0x00, 0x01, 0x01,
            0x06, 0x01, 0x00, 0x00
        ]
    );
    assert!(batch.encode(5).is_ok());
}
