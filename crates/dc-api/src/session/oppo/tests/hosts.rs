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

fn set_at(command: u16, payload: &[u8], ack: &[u8], at: u64) -> Step {
    let mut s = step(command, payload, ack);
    s.at = Some(at);
    s
}

async fn write(
    script: &Script,
    setting: crate::oppo::OppoSetting,
) -> (Harness, Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    let s = h.state.borrow().clone();
    (h, outcome, s)
}

// Dual connection off on the Nord Buds 3, whose owner line names it (derived-private: PN-OPPO-9),
// on a link whose bitmap lists switch changes (bit 7) and the list (bit 29): `0403 [11 00]` once
// (realme-buds-control protocol.py L45, L80), the switch read gives the new value, then the list
// is read again, since the earbuds may have dropped a device. The list's answer is synthetic.
#[tokio::test(start_paused = true)]
async fn dual_connection_is_switched_and_the_list_read_again() {
    use super::nord3::NORD3_IDS;
    use dc_protocol::oppo::models::Feature;
    let off: Vec<(u8, u8)> = NORD3_IDS
        .iter()
        .map(|id| (*id, u8::from(*id != 0x11)))
        .collect();
    // After the switch: "Desk Laptop" only, not connected.
    let mut after = HOSTS_LIST;
    after[9] = 0x00;
    let script = nord3_with(&AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x11, 0x00], &[0], 1000))
        .push_step(step(
            0x010D,
            &feature_request(&NORD3_IDS),
            &feature_reply(&off),
        ))
        .push_step(step(0x0112, &[], &after));
    let (h, outcome, _) = write(
        &script,
        crate::oppo::OppoSetting::Switch(Feature::DualConnection, false),
    )
    .await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        oppo(&s).dual_connection,
        confirmed(false, snapshot_at(1030))
    );
    let mut want = desk_laptop();
    want[0].state = HostState::NotConnected;
    let mut h = h;
    let s = h
        .until("the list read again", |s| {
            matches!(&oppo(s).hosts, Reading::Value { value, .. }
                if value.first().is_some_and(|d| d.state == HostState::NotConnected))
        })
        .await;
    assert_eq!(
        oppo(&s).hosts,
        Reading::Value {
            value: want,
            freshness: snapshot_at(1050)
        }
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Turning it off can end this computer's own link. The earbuds acknowledge the change, then the link drops
// before the switch read is answered: the change is not confirmed, what is kept is stale, nothing is sent
// again, and the next link's read says what holds (rules A1, A2, A5).
#[tokio::test(start_paused = true)]
async fn dual_connection_that_ends_the_link_is_not_confirmed() {
    use super::nord3::NORD3_IDS;
    use dc_protocol::oppo::models::Feature;
    let off = crate::oppo::OppoSetting::Switch(Feature::DualConnection, false);
    let mut unanswered = step(0x010D, &feature_request(&NORD3_IDS), &[]);
    unanswered.reply = None;
    let script = nord3_with(&AIR7_PRO_BITMAP)
        .push_step(set_at(0x0403, &[0x11, 0x00], &[0], 1000))
        .push_step(unanswered);
    let mut h = start(&script.text(), Some(1200)).await;
    h.init_done().await;
    h.at(1000).await;
    let rx = h.set(Setting::Oppo(off)).await;
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(matches!(
        oppo(&s).dual_connection,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: false,
                last_confirmed: true,
            },
            freshness: Freshness::Stale { .. },
        }
    ));

    let pairs: Vec<(u8, u8)> = NORD3_IDS
        .iter()
        .map(|id| (*id, u8::from(*id != 0x11)))
        .collect();
    let mut next = nord3_with(&AIR7_PRO_BITMAP);
    next.reply(0x010D, &feature_reply(&pairs));
    let mut h = start_after(s, &next.text(), None).await;
    let s = h
        .until("dual connection read again", |s| {
            matches!(
                oppo(s).dual_connection,
                Reading::Value {
                    freshness: Freshness::Snapshot { .. },
                    ..
                }
            )
        })
        .await;
    assert!(matches!(
        oppo(&s).dual_connection,
        Reading::Value {
            value: WriteState::Confirmed(false),
            ..
        }
    ));
}

// Where the switch may not be changed, nothing is sent: a bitmap without switch changes (bit 7
// clear), no bitmap, and a row whose owner line does not name it (the Buds Pro 2, PN-OPPO-10). The
// earbuds' refusal (status `01`, captured for switches) is not retried and
// the list is not read again.
#[tokio::test(start_paused = true)]
async fn dual_connection_is_refused_before_any_byte_where_it_may_not_change() {
    use dc_protocol::oppo::guard::{CAPS_NOT_READ, DUAL_NOT_NAMED, NO_SWITCH_SET};
    use dc_protocol::oppo::models::Feature;
    let off = crate::oppo::OppoSetting::Switch(Feature::DualConnection, false);
    let mut no_bit7 = AIR7_PRO_BITMAP;
    no_bit7[1] &= !0x80;
    for (script, reason) in [
        (nord3_with(&no_bit7), NO_SWITCH_SET),
        (Script::nord3(), CAPS_NOT_READ),
        (Script::buds_pro_2(), DUAL_NOT_NAMED),
    ] {
        let (h, outcome, _) = write(&script, off).await;
        assert!(
            matches!(&outcome, Err(ApiError::NotSupported { reason: r }) if *r == reason),
            "{outcome:?}"
        );
        h.at(9000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
    let script = nord3_with(&AIR7_PRO_BITMAP).push_step(set_at(0x0403, &[0x11, 0x00], &[1], 1000));
    let (h, outcome, _) = write(&script, off).await;
    assert!(
        matches!(&outcome, Err(ApiError::Refused { reason }) if reason.contains("do not have")),
        "{outcome:?}"
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
