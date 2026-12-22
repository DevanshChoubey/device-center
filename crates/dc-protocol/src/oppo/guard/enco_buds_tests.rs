//! Tests of what the guard allows on the OPPO Enco Buds (`062410`). Every expected value is typed
//! out from the private notes (`derived-private: PN-OPPO-<n>`), never from our own output.

use super::*;
use crate::oppo::gestures::{Gesture, Side};
use crate::oppo::models::model_by_product_id;

fn caps(bits: &[u16]) -> Capabilities {
    let mut payload = vec![0u8; 10];
    for bit in bits {
        payload[usize::from(bit / 8) + 1] |= 1 << (bit % 8);
    }
    Capabilities::from_reply(&payload).unwrap()
}

fn set_gesture() -> Request {
    Request::SetGesture {
        side: Side::Left,
        gesture: Gesture::DoubleTap,
        buttons: 0b10,
        function: 0x06,
    }
}

// derived-private: PN-OPPO-425 (the owner line of the OPPO Enco Buds, newer tag: "battery, low
// latency, gestures, find my earbuds"; `confirmed` has `gestures`). Gestures are changed on a
// link whose bitmap lists bit 3 (PN-OPPO-248), and refused with the usual reasons when it does not.
#[test]
fn the_enco_buds_changes_gestures_on_a_link_with_bit_3() {
    let buds = model_by_product_id(0x06_2410).unwrap();
    let write = set_gesture();
    assert!(GESTURE_WRITES.contains(&0x06_2410));
    assert_eq!(write_off(buds, &write), None);
    assert_eq!(
        write_off_on_link(buds, &write, None),
        Some(GESTURES_CAPS_NOT_READ)
    );
    assert_eq!(
        write_off_on_link(buds, &write, Some(&caps(&[7]))),
        Some(NO_GESTURE_SET)
    );
    assert_eq!(write_off_on_link(buds, &write, Some(&caps(&[3]))), None);
    // The read is never gated.
    assert_eq!(write_off_on_link(buds, &Request::Gestures, None), None);
}

// derived-private: PN-OPPO-425 names find my earbuds, and PN-OPPO-87 said it plays no sound; this
// app does not ring this model (left out on purpose): no tone is sent, with every bit set.
#[test]
fn the_enco_buds_is_not_rung() {
    let buds = model_by_product_id(0x06_2410).unwrap();
    assert!(!FIND_WRITES.contains(&0x06_2410));
    assert_eq!(
        write_off_on_link(buds, &Request::Find(true), Some(&caps(&[3, 5, 7]))),
        Some(FIND_NOT_NAMED)
    );
}
