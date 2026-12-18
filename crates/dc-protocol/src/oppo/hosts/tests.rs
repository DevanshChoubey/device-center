//! Tests for the dual connection device list.
//!
//! Every list below is written by hand from the layout (derived-private: PN-OPPO-415; the same
//! layout in Omega-Destroyer/PairFree `docs/oneplus/CATALOG_MAPPING.md:49`, 46e760b, and BudsLink
//! opoBudsSocket.js `_parseMultiConnectInfo` :1000-1065, c7d169b): a count, then per device six
//! address bytes, `len` (3 + the name's length), the state, the flags, the name's length and the
//! name. The addresses and names are fictional.

use super::*;

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

const COMMAND: u16 = 0x8112;

// "Desk Laptop" (11 bytes, len 0e), state 02, flags 05 (bits 0 and 2); "Pocket Phone" (12 bytes, len
// 0f), state 00, flags 02 (bit 1). Addresses 02:00:00:00:00:21 and :22, written reversed.
const TWO: &str = "02 \
    21 00 00 00 00 02 0e 02 05 0b 44 65 73 6b 20 4c 61 70 74 6f 70 \
    22 00 00 00 00 02 0f 00 02 0c 50 6f 63 6b 65 74 20 50 68 6f 6e 65";

#[test]
fn two_devices_as_the_earbuds_list_them() {
    let list = hosts(COMMAND, &hex(TWO)).unwrap();
    // derived-private: PN-OPPO-416 (02 connected, 00 not), PN-OPPO-417 (flag bits 0, 1, 2).
    assert_eq!(
        list,
        vec![
            Host {
                name: "Desk Laptop".to_owned(),
                state: HostState::Connected,
                this_device: true,
                main_audio: false,
                playing: true,
            },
            Host {
                name: "Pocket Phone".to_owned(),
                state: HostState::NotConnected,
                this_device: false,
                main_audio: true,
                playing: false,
            },
        ]
    );
}

#[test]
fn an_empty_list_has_no_device() {
    // derived-private: PN-OPPO-415 (a count of 0 and no entry).
    assert_eq!(hosts(COMMAND, &hex("00")).unwrap(), Vec::new());
}

#[test]
fn a_state_the_sources_disagree_on_is_kept_raw() {
    // State 01: connected in BudsLink (opoBudsSocket.js:1046), connecting in PairFree
    // (CATALOG_MAPPING.md:49); the private notes name only 00 and 02 (PN-OPPO-416).
    let list = hosts(COMMAND, &hex("01 21 00 00 00 00 02 04 01 00 01 41")).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].state, HostState::Unknown(0x01));
    assert_eq!(list[0].name, "A");
}

#[test]
fn an_entry_whose_length_is_not_its_names_is_invalid() {
    // len 05 for a one-byte name: PN-OPPO-415 says len counts state, flags, name length and name (4).
    assert!(matches!(
        hosts(COMMAND, &hex("01 21 00 00 00 00 02 05 02 00 01 41 00")),
        Err(MessageError::Invalid {
            what: "dual connection entry length",
            raw: 5,
            ..
        })
    ));
}

#[test]
fn a_list_cut_short_is_too_short() {
    // Count 2, one entry; and an entry cut inside its name.
    for cut in [
        "02 21 00 00 00 00 02 04 02 00 01 41",
        "01 21 00 00 00 00 02 05 02 00 02 41",
        "01 21 00 00",
        "",
    ] {
        assert!(
            matches!(
                hosts(COMMAND, &hex(cut)),
                Err(MessageError::TooShort { command: COMMAND })
            ),
            "{cut}"
        );
    }
}

#[test]
fn bytes_after_the_last_entry_make_the_list_invalid() {
    assert!(matches!(
        hosts(COMMAND, &hex("01 21 00 00 00 00 02 04 02 00 01 41 ff")),
        Err(MessageError::Invalid {
            what: "dual connection list length",
            raw: 1,
            ..
        })
    ));
}

#[test]
fn the_spans_cover_each_address_and_each_name() {
    // The whole reply payload: status 00, then the list from offset 1.
    let mut payload = vec![0x00];
    payload.extend(hex(TWO));
    let spans = personal_spans(COMMAND, &payload, 1).unwrap();
    // status 0, count 1; entry 1: address 2..8, len/state/flags/nameLen 8..12, name 12..23;
    // entry 2: address 23..29, then 29..33, name 33..45 (counted by hand).
    assert_eq!(spans, vec![(2..8, 12..23), (23..29, 33..45)]);
    assert_eq!(payload.len(), 45);
    assert_eq!(&payload[12..23], b"Desk Laptop");
    assert_eq!(&payload[33..45], b"Pocket Phone");
    // A list that does not decode has no spans.
    assert_eq!(personal_spans(COMMAND, &hex("00 02 21 00"), 1), None);
}

#[test]
fn debug_prints_no_name() {
    let list = hosts(COMMAND, &hex(TWO)).unwrap();
    let printed = format!("{list:?}");
    assert!(!printed.contains("Desk"), "{printed}");
    assert!(!printed.contains("Pocket"), "{printed}");
}
