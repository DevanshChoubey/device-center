//! The dual connection device list: read at the end of the init where the link's bitmap lists it
//! (bit 29), and taken from the earbuds' push; never an address.
//!
//! The read `0112` with no payload, its reply and the push `0204` code `06` are derived-private:
//! PN-OPPO-415 to PN-OPPO-418 (BudsLink opoBudsSocket.js `_getMultiConnectInfo` :996-998,
//! `_parseMultiConnectInfo` :1000-1065; `PairFree` `data/oneplus/commands.json` L36,
//! `docs/oneplus/CATALOG_MAPPING.md` L49; realme-buds-control `buds/protocol.py` L113 for bit 29).
//! The bitmaps are captures used for the bits they carry (see `nord3`); every list is synthetic,
//! laid out by hand from those notes.

use dc_protocol::oppo::hosts::{Host, HostState};

use super::nord3::{AIR7_PRO_BITMAP, nord3_with};
use super::*;
use crate::oppo::{HOSTS_CAPS_NOT_READ, HOSTS_NOT_LISTED};

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

/// [`HOSTS_LIST`] as it reads: "Desk Laptop", connected, this computer (flag bit 0), not the main
/// audio, not playing.
fn desk_laptop() -> Vec<Host> {
    vec![Host {
        name: "Desk Laptop".to_owned(),
        state: HostState::Connected,
        this_device: true,
        main_audio: false,
        playing: false,
    }]
}

/// The Air7 Pro's capture with bit 29 cleared: byte 3 after the status, bit 5.
fn bit29_clear() -> [u8; 9] {
    let mut clear = AIR7_PRO_BITMAP;
    clear[4] &= !0x20;
    clear
}

// Bit 29 set (the Air7 Pro's capture) on a row with switch `11` (the Nord Buds 3): `0112` with no
// payload goes out after the hearing profile, and the list is shown as the earbuds report it.
#[tokio::test(start_paused = true)]
async fn the_list_is_read_last_where_the_bitmap_lists_it() {
    let script = nord3_with(&AIR7_PRO_BITMAP);
    let text = script.text();
    // After the custom list (180) and the hearing profile (200): `0112`, no payload, at 220.
    assert!(text.contains("220 out aa 07 00 00 12 01 "), "{text}");
    assert!(text.contains(" 00 00\n230 in aa "), "{text}");
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).hosts,
        Reading::Value {
            value: desk_laptop(),
            freshness: snapshot_at(230)
        }
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// No bitmap (the scripts' `00`): not asked, and the reason says the capabilities are not read. Bit
// 29 clear: not asked, and the reason says the earbuds do not list it. A later link whose bitmap
// lists it reads it again.
#[tokio::test(start_paused = true)]
async fn the_list_is_read_only_where_the_bitmap_lists_it() {
    let mut h = start(&Script::nord3().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).hosts,
        Reading::Unsupported {
            reason: HOSTS_CAPS_NOT_READ.to_owned()
        }
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let mut h = start(&nord3_with(&bit29_clear()).text(), Some(2000)).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).hosts,
        Reading::Unsupported {
            reason: HOSTS_NOT_LISTED.to_owned()
        }
    );
    let (earlier, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    let mut h = start_after(earlier, &nord3_with(&AIR7_PRO_BITMAP).text(), None).await;
    let s = h
        .until("the dual connection list", |s| {
            matches!(oppo(s).hosts, Reading::Value { .. })
        })
        .await;
    assert_eq!(
        oppo(&s).hosts,
        Reading::Value {
            value: desk_laptop(),
            freshness: snapshot_at(230)
        }
    );
}

// A row without switch `11` is not asked the list, and says so (the Buds Wireless 3 row).
#[tokio::test(start_paused = true)]
async fn a_row_without_dual_connection_is_not_asked() {
    let mut h = start(WIRELESS3, None).await;
    let s = h.init_done().await;
    assert!(matches!(
        &oppo(&s).hosts,
        Reading::Unsupported { reason } if reason == "not on Buds Wireless 3"
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A reply with a status other than 0 is not a list: the reading says what the status was. A list
// that does not decode is not shown either.
#[tokio::test(start_paused = true)]
async fn a_refused_or_broken_list_is_not_shown() {
    let mut script = nord3_with(&AIR7_PRO_BITMAP);
    script.reply(0x0112, &[0x01]);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(
        oppo(&s).hosts,
        Reading::Error(ReadError::InvalidValue {
            what: "dual connection list status",
            raw: 1
        })
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    // Count 2, one entry.
    let mut broken = HOSTS_LIST.to_vec();
    broken[1] = 2;
    let mut script = nord3_with(&AIR7_PRO_BITMAP);
    script.reply(0x0112, &broken);
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(oppo(&s).hosts, Reading::Error(ReadError::NotReported));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The earbuds push the list (`0204`, code `06`): it is shown live. A push that does not decode
// changes nothing.
#[tokio::test(start_paused = true)]
async fn a_pushed_list_is_shown_live() {
    let mut script = nord3_with(&AIR7_PRO_BITMAP);
    // Code 06, then "Pocket Phone" not connected, flags 02 (main audio): 02:00:00:00:00:22.
    let mut phone = vec![
        0x06, 0x01, 0x22, 0x00, 0x00, 0x00, 0x00, 0x02, 0x0F, 0x00, 0x02, 0x0C,
    ];
    phone.extend(b"Pocket Phone");
    script
        .pushes
        .push((900, raw(0x0204, 0, &[0x06, 0x02, 0x21])));
    script.pushes.push((1000, raw(0x0204, 0, &phone)));
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(950).await;
    assert_eq!(
        oppo(&h.state.borrow()).hosts,
        Reading::Value {
            value: desk_laptop(),
            freshness: snapshot_at(230)
        }
    );
    let s = h
        .until("the pushed list", |s| {
            matches!(&oppo(s).hosts, Reading::Value { value, .. } if value.len() == 1
                && value[0].name == "Pocket Phone")
        })
        .await;
    assert_eq!(
        oppo(&s).hosts,
        Reading::Value {
            value: vec![Host {
                name: "Pocket Phone".to_owned(),
                state: HostState::NotConnected,
                this_device: false,
                main_audio: true,
                playing: false,
            }],
            freshness: live_at(1000)
        }
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
