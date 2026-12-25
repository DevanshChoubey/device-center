//! Personal data fed into a check from every side: the names and addresses the system lists, the
//! texts of its errors, and everything a device can send. None of it may be in the report.
//! (`src/check/privacy_tests.rs` tries every message number of every family.)

use super::*;

/// A phone the earbuds know and this computer does not.
const PHONE: &str = "Mias Telefon";
const PHONE_ADDR: [u8; 6] = [0x7C, 0x11, 0x22, 0xAA, 0xBB, 0xCC];
const LAPTOP: &str = "Ann-Kathrins Laptop";
const SERIAL: &str = "RFCT10ABCDEF";
const PRESET: &str = "Mias Lieblingsklang";

/// The version text with more in it than a version.
pub(crate) const VERSION: &[u8] = b"\0\0BT,1.2.3.4,SN,RFCT10ABCDEF\0";

/// The connected devices as the earbuds list them (derived-private: PN-OPPO-247): status, count, then for
/// each its address (last byte first), its name's length and name, and its state.
pub(crate) fn hosts() -> Vec<u8> {
    let mut out = vec![0, 1];
    out.extend(PHONE_ADDR.iter().rev());
    out.push(u8::try_from(PHONE.len()).unwrap());
    out.extend(PHONE.as_bytes());
    out.extend([2, 1]);
    out
}

/// What the earbuds send unasked.
pub(crate) fn chatter() -> Vec<Vec<u8>> {
    let text = |head: &[u8], text: &str| [head, text.as_bytes()].concat();
    let json = format!(r#"{{"cmd":"{PHONE}","mac":"7C:11:22:AA:BB:CC","sn":"{SERIAL}"}}"#);
    let listed = hosts();
    let mut out = vec![
        // the lists of devices, the diagnostic text
        frame(0x0204, 1, &[&[0x06][..], &listed[1..]].concat()),
        frame(0x0204, 2, &text(&[0xF2, 1], PHONE)),
        frame(0x0204, 3, &text(&[0xF4], &json)),
        // the person's own equalizer names
        frame(0x8122, 4, &text(&[0, 1, 9, 19], PRESET)),
        // messages with numbers nobody knows, and known ones with too much in them
        frame(0x0777, 5, &text(&[0], SERIAL)),
        frame(0x8117, 6, &text(&[0], SERIAL)),
        frame(0x0204, 7, &text(&[0x01], NAME)),
        frame(0x8106, 8, &text(&[0, 3], LAPTOP)),
        frame(0x810C, 9, &text(&[0], PHONE)),
        // no message at all
        PHONE.as_bytes().to_vec(),
        text(&[0xAA, 0x7F], "Mias Telefon 7C:11:22:AA:BB:CC"),
    ];
    // one split over three chunks, and one cut short at the end
    let split = frame(0x0204, 10, &text(&[0x06, 1], PHONE));
    out.extend(split.chunks(9).map(<[u8]>::to_vec));
    out.push(split[..split.len() - 3].to_vec());
    out
}

/// Every form in which one of the secrets could stand in a text or in bytes written in hexadecimal.
fn forms() -> Vec<String> {
    let texts = [
        NAME, PHONE, LAPTOP, SERIAL, PRESET, "Mias", "Telefon", "Kathrin", "mia", "hci0", "/org",
        "/home", "Users",
    ];
    let mut out: Vec<String> = texts.iter().map(|t| (*t).to_owned()).collect();
    for address in [ADDR.0, PHONE_ADDR, [2, 0, 0, 0, 0x0B, 2]] {
        let mut turned = address;
        turned.reverse();
        for bytes in [address, turned] {
            for sign in [":", "-", "_", " ", ""] {
                let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                out.push(hex.join(sign));
            }
        }
    }
    let bytes: Vec<String> = texts
        .iter()
        .filter(|t| t.len() > 3)
        .map(|t| {
            let hex: Vec<String> = t.bytes().map(|b| format!("{b:02x}")).collect();
            hex.join(" ")
        })
        .collect();
    out.extend(bytes);
    out
}

fn assert_clean(report: &Report) {
    let text = report.text.to_lowercase();
    for form in forms() {
        let form = form.to_lowercase();
        // `mia` is looked for as a word: it is part of no word of ours, but could become one.
        assert!(!text.contains(&form), "{form:?} is in\n{}", report.text);
    }
    // "Report that it works" is written from the same check.
    if let Some(subject) = &report.subject {
        let told = dc_api::works::Told::about(subject.clone());
        let link = told.link().replace("%20", " ").replace("%3A", ":");
        let both = format!("{}{link}", told.text()).to_lowercase();
        for form in forms() {
            assert!(
                !both.contains(&form.to_lowercase()),
                "{form:?} is in\n{both}"
            );
        }
    }
}

fn other(last: u8, name: &str) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0x0B, last]),
        name: Some(name.to_owned()),
        ..paired(true, Vec::new())
    }
}

/// An error whose text holds all a system could put in one.
fn telling() -> TransportError {
    TransportError::Os(format!(
        "/org/bluez/hci0/dev_02_00_00_00_0A_01: {NAME} at 02:00:00:00:0a:01 (02-00-00-00-0A-01) \
         refused {LAPTOP}, {SERIAL}, see /home/mia/log and C:\\Users\\mia\\log"
    ))
}

#[tokio::test(start_paused = true)]
async fn nothing_a_device_sends_is_in_the_report() {
    let mut fake = Fake::buds(Buds::Chatty);
    fake.others = vec![other(2, LAPTOP)];
    let report = check(fake).await;
    assert_clean(&report);
    // They were seen, and are told by kind or by length.
    assert!(
        report
            .text
            .contains("[0204] left out: such a message can hold names of devices")
    );
    assert!(report.text.contains("that are no whole message"));
    assert!(report.text.contains("Firmware: 1.2.3.4"), "{}", report.text);
    let told = dc_api::works::Told::about(report.subject.unwrap()).text();
    assert!(told.contains("\nFirmware: 1.2.3.4\n"), "{told}");
    assert!(
        told.contains("\n- Battery: not tried\n- Noise control: not tried\n"),
        "{told}"
    );
}

#[tokio::test(start_paused = true)]
async fn nothing_the_system_says_is_in_the_report() {
    // A failed open, a failed listing, a device that could not be read.
    let steps = [FOUND, LinkStep::Opening];
    let mut fake = Fake::fails(&steps, 500, telling());
    fake.others = vec![other(2, LAPTOP)];
    let report = check(fake).await;
    assert!(report.first_line.contains("the system reported an error"));
    assert_clean(&report);

    let mut fake = Fake::buds(Buds::Well);
    fake.listing = Some(telling());
    fake.health.radio = Radio::NotKnown(Some(SystemCode::Number(4)));
    assert_clean(&check(fake).await);

    let mut fake = Fake::buds(Buds::Well);
    *fake.device.lock().unwrap() = None;
    fake.unread = vec![Unread {
        addr: ADDR,
        name: Some(NAME.to_owned()),
        connected: true,
        error: telling(),
    }];
    let report = check(fake).await;
    assert!(report.text.contains("WHAT THE PAGE SHOWS"));
    assert_clean(&report);

    let started = ApiError::Transport(telling().to_string());
    assert_clean(&dc_api::check::without_bluetooth(&started.to_string()));
}
