//! The session on the chip's shared service (`OPPO_SHARED_UUID`): other makers' devices have it, so
//! nothing but the product id is asked for until the answer names a model of the table.
//!
//! The rule is ours. Lockstep replay makes each write part of the expectation: a second frame before
//! the answer, or any after an unknown id, is a mismatch.

use dc_protocol::model::OPPO_SHARED_UUID;

use super::*;
use crate::oppo::OppoSetting;

/// Product id replies: status `00`, then the id, low byte first.
// provenance: derived-upstream: the layout is opoBudsSocket.js, c7d169b (dc-protocol
// `messages::tests::product_id_reply`); the id is the OnePlus Buds Z2's, 061014
// (chiragverma11/melodyctl 9d15fc5 whitelist.json).
const BUDS_Z2: [u8; 4] = [0x00, 0x14, 0x10, 0x06];
/// An id of no model.
const UNKNOWN_ID: [u8; 4] = [0x00, 0xEF, 0xBE, 0xAD];

fn head(lines: &[(u64, &str, Vec<u8>)]) -> String {
    let mut text = String::from(
        "# provenance: derived-upstream\n# model: OnePlus Buds Z2\n# address: 02:00:00:00:00:01\n# name: Studio Cans\n",
    );
    for (t, dir, bytes) in lines {
        let _ = writeln!(text, "{t} {dir} {}", hex_of(bytes));
    }
    text
}

async fn shared(text: &str, earlier: Option<DeviceSnapshot>) -> Harness {
    Box::pin(start_from(text, None, earlier, OPPO_SHARED_UUID)).await
}

fn connected(s: &DeviceSnapshot) -> bool {
    matches!(s.link, dc_core::LinkState::Connected { .. })
}

#[tokio::test(start_paused = true)]
async fn the_product_id_goes_out_first_and_the_rest_after_its_answer() {
    let text = head(&[
        (0, "out", raw(0x0103, 1, &[])),
        (900, "in", raw(0x8103, 1, &BUDS_Z2)),
        (910, "out", raw(0x0100, 2, &[])),
        (920, "in", raw(0x8100, 2, &[0x00])),
        (930, "out", raw(0x0205, 3, &REGISTER)),
        (940, "in", raw(0x8205, 3, &[0x00])),
        (950, "out", raw(0x0105, 4, &[])),
        (960, "in", raw(0x8105, 4, b"\0\0BT,1.2.3.4\0")),
        (970, "out", raw(0x0106, 5, &[])),
    ]);
    let mut h = shared(&text, None).await;
    h.at(800).await;
    assert_eq!(h.state.borrow().model, Some(FAMILY_LABEL));
    let s = h
        .until("the version", |s| {
            matches!(s.firmware, Reading::Value { .. })
        })
        .await;
    assert_eq!(s.model, Some("Buds Z2"));
    h.at(1000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(connected(&h.state.borrow()));
}

#[tokio::test(start_paused = true)]
async fn an_id_of_no_model_ends_the_questions() {
    let text = head(&[
        (0, "out", raw(0x0103, 1, &[])),
        (50, "in", raw(0x8103, 1, &UNKNOWN_ID)),
        // Neither a request nor a report of a device that is not ours is taken.
        (100, "in", raw(0x0500, 9, &[])),
    ]);
    let mut h = shared(&text, None).await;
    let s = h
        .until("the verdict", |s| {
            s.firmware == Reading::Error(ReadError::ModelNotRecognised)
        })
        .await;
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert!(matches!(
        s.oppo.as_ref().unwrap().noise_control,
        Reading::Unsupported { .. }
    ));
    h.refresh().await;
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(connected(&h.state.borrow()));
}

#[tokio::test(start_paused = true)]
async fn a_device_that_does_not_answer_is_asked_twice_and_then_left() {
    let text = head(&[
        (0, "out", raw(0x0103, 1, &[])),
        // A device that asks for the time gets no answer: it has not said it is one of ours.
        (100, "in", raw(0x0500, 9, &[])),
        (5000, "out", raw(0x0103, 2, &[])),
    ]);
    let mut h = shared(&text, None).await;
    h.until("no reply", |s| {
        s.firmware == Reading::Error(ReadError::NoReply)
    })
    .await;
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(connected(&h.state.borrow()));
}

// The model an earlier link named does not stand in for the answer of this one.
#[tokio::test(start_paused = true)]
async fn a_remembered_model_sends_nothing_before_the_answer() {
    let mut earlier = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Studio Cans".to_owned()),
        Some("Buds Z2"),
        Some(dc_core::DeviceClass::Earbuds),
    );
    earlier.brand = Some(Brand::OnePlus);
    oppo_unreadable(&mut earlier, &ReadError::NotConnected);
    assert!(crate::oppo::model_of(&earlier).is_some());
    let text = head(&[
        (0, "out", raw(0x0103, 1, &[])),
        (5000, "out", raw(0x0103, 2, &[])),
    ]);
    let h = shared(&text, Some(earlier)).await;
    h.at(12_000).await;
    let reply = h
        .set(Setting::Oppo(OppoSetting::Switch(
            dc_protocol::oppo::models::Feature::InEarDetection,
            true,
        )))
        .await;
    assert!(reply.await.unwrap().is_err());
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(connected(&h.state.borrow()));
}
