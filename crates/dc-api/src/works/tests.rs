//! What a report says, what it never says, and the link it is opened with.

use dc_core::{ReadError, Timestamp};
use proptest::prelude::*;

use super::*;

const FORM: &str = include_str!("../../../../.github/ISSUE_TEMPLATE/device.yml");
const MOCK: &str = include_str!("../../../../design/mock/report.js");

fn system() -> System {
    System {
        name: "macOS 15.2".to_owned(),
        processor: "aarch64",
    }
}

fn subject(model: Option<&str>) -> Subject {
    let groups = Group::ALL[..7].to_vec();
    let made = Subject::new(
        model.map(str::to_owned),
        &system(),
        Connection::Bluetooth,
        groups,
    );
    Subject {
        firmware: Some("1.2.3.4".to_owned()),
        app: "0.1.25".to_owned(),
        ..made.with_ids((0x22D9, 0x2A3B))
    }
}

/// The fields a browser would hand to GitHub, unescaped, in order.
fn read_back(link: &str) -> Vec<(String, String)> {
    let (address, query) = link.split_once('?').unwrap();
    assert_eq!(
        address,
        "https://github.com/DevanshChoubey/device-center/issues/new"
    );
    let plain = |text: &str| {
        let mut bytes = Vec::new();
        let mut rest = text.as_bytes();
        while let [first, after @ ..] = rest {
            rest = after;
            if *first == b'%' {
                let hex = std::str::from_utf8(&after[..2]).unwrap();
                bytes.push(u8::from_str_radix(hex, 16).unwrap());
                rest = &after[2..];
            } else {
                assert!(first.is_ascii_alphanumeric() || b"-._~".contains(first));
                bytes.push(*first);
            }
        }
        String::from_utf8(bytes).unwrap()
    };
    query
        .split('&')
        .map(|part| {
            let (key, value) = part.split_once('=').unwrap();
            (key.to_owned(), plain(value))
        })
        .collect()
}

// derived-doc: the text is design/mock/report.js's `text()`, its scene `report-chosen`.
#[test]
fn the_text_is_the_mocks() {
    let mut told = Told::about(subject(Some("OnePlus Nord Buds 4")));
    assert!(!told.says_something());
    for group in told.subject().groups().to_vec() {
        assert_eq!(told.answer(group), Answer::NotTried, "{group:?}");
        assert!(MOCK.contains(&format!("\"{}\"", group.label())));
    }
    told.say(Group::Connecting, Answer::Works);
    told.say(Group::Battery, Answer::Works);
    told.say(Group::Noise, Answer::Works);
    told.say(Group::Sound, Answer::DoesNotWork);
    // The device has none.
    told.say(Group::Dpi, Answer::Works);
    assert!(told.says_something());
    assert_eq!(
        told.text(),
        "Brand and model: OnePlus Nord Buds 4\nProduct id: 22D9:2A3B\nFirmware: 1.2.3.4\n\
         Device Center: 0.1.25\nSystem: macOS 15.2 (aarch64)\nConnection: Bluetooth\n\
         What was tried:\n- Connecting: works\n- Battery: works\n- Noise control: works\n\
         - Sound: does not work\n- Buttons and gestures: not tried\n- Wearing detection: not tried\n\
         - Connections: not tried\n"
    );
    told.say(Group::Connecting, Answer::NotTried);
    assert_eq!(told.answer(Group::Connecting), Answer::NotTried);
    let nameless = Told::about(subject(None));
    assert!(
        nameless
            .text()
            .starts_with(&format!("Brand and model: {NO_MODEL}\n"))
    );
    assert!(MOCK.contains(NO_MODEL));
    for answer in Answer::ALL {
        assert!(MOCK.contains(&format!("\"{}\": \"{}\"", answer.label(), answer.words())));
    }
}

/// The form has a field of this id and label for each line of the text, and GitHub fills it from the link.
#[test]
fn every_line_has_its_field_in_the_form() {
    let told = Told::about(subject(Some("OnePlus Nord Buds 4")));
    let mut at = 0;
    for Field { id, label, .. } in told.fields() {
        let field = format!("    id: {id}\n    attributes:\n      label: {label}\n");
        let found = FORM[at..].find(&field);
        at += found.unwrap_or_else(|| panic!("{field} is not in the form, or not in this order"));
    }
    assert_eq!(FORM.matches("\n    id: ").count(), told.fields().len());
}

#[test]
fn the_link_holds_what_the_text_says() {
    let mut told = Told::about(subject(Some("OnePlus Nord Buds 4")));
    told.say(Group::Sound, Answer::DoesNotWork);
    let mut from_link = read_back(&told.link()).into_iter();
    let mut next = || from_link.next().unwrap();
    assert_eq!(next(), ("template".to_owned(), "device.yml".to_owned()));
    let title = "[device] OnePlus Nord Buds 4".to_owned();
    assert_eq!(next(), ("title".to_owned(), title));
    let mut text = String::new();
    for Field { id, label, .. } in told.fields() {
        let (key, value) = next();
        assert_eq!(key, id);
        let sign = if id == "checked" { '\n' } else { ' ' };
        writeln!(text, "{label}:{sign}{value}").unwrap();
    }
    assert_eq!(text, told.text());
    // What is not known is left for the person to write.
    let nameless = read_back(&Told::about(subject(None)).link());
    assert!(nameless.iter().all(|(key, _)| key != "model"));
}

#[test]
fn signs_that_mean_something_in_a_link_are_escaped() {
    for name in [
        "A & B #1 100% \"quoted\" 'it' <b>",
        "Enco Air2（新声版）",
        "a+b=c?d/e\\f;g",
        "Høretelefoner 🎧",
        "&model=other&body=x",
    ] {
        let link = Told::about(subject(Some(name))).link();
        assert!(link.is_ascii(), "{link}");
        let model = read_back(&link).into_iter().find(|(key, _)| key == "model");
        assert_eq!(model.unwrap().1, name);
    }
    // derived-doc: RFC 3986, section 2.1 (`%20` for a space) and its table of UTF-8 in 2.5 (`%E3%82%A2`
    // for KATAKANA LETTER A).
    let mut out = String::new();
    encode(&mut out, "a b\u{30A2}\n~");
    assert_eq!(out, "a%20b%E3%82%A2%0A~");
}

proptest! {
    #[test]
    fn a_link_is_never_too_long(
        model in "\\PC{0,300}",
        firmware in "\\PC{0,300}",
        name in "\\PC{0,300}",
    ) {
        let system = System { name, processor: "aarch64" };
        let made = Subject::new(Some(model), &system, Connection::UsbReceiver, Group::ALL.to_vec());
        let mut told = Told::about(Subject {
            firmware: Some(short(&firmware)),
            ..made.with_ids((0xFFFF, 0xFFFF))
        });
        for group in Group::ALL {
            told.say(group, Answer::DoesNotWork);
        }
        let link = told.link();
        prop_assert!(link.len() <= LONGEST_LINK, "{}", link.len());
        read_back(&link);
    }
}

#[test]
fn the_longest_link_there_can_be_is_short_enough() {
    // Four bytes a character, each escaped: nothing is longer.
    let long = "🎧".repeat(500);
    let system = System {
        name: long.clone(),
        processor: "aarch64",
    };
    let made = Subject::new(
        Some(long.clone()),
        &system,
        Connection::UsbReceiver,
        Group::ALL.to_vec(),
    );
    let mut told = Told::about(Subject {
        firmware: Some(short(&long)),
        ..made.with_ids((0xFFFF, 0xFFFF))
    });
    for group in Group::ALL {
        told.say(group, Answer::DoesNotWork);
    }
    assert!(told.link().len() <= LONGEST_LINK, "{}", told.link().len());
    assert!(told.text().contains('…'));
}

const NAME: &str = "Mias Nord";

fn device() -> DeviceSnapshot {
    crate::testing::nothing_snapshot(NAME, 0xB171).unwrap()
}

fn firmware(value: &str, freshness: Freshness) -> Reading<String> {
    Reading::Value {
        value: value.to_owned(),
        freshness,
    }
}

/// What a person or a serial number could bring in by the firmware, the one text a Bluetooth device writes here.
#[test]
fn nothing_personal_is_in_the_text_or_the_link() {
    let at = Timestamp::from_millis(1);
    let personal = Personal::new([NAME.to_owned()]);
    for said in [
        "1.0 Mias Nord",
        "1.0 02:00:00:00:0A:01",
        "1.0 02-00-00-00-0A-01",
        "1.0 02000000A001FF",
        "1.0 /home/mia/x",
        "1.0 mia@example.org",
    ] {
        let mut device = device();
        device.firmware = firmware(said, Freshness::Live { received_at: at });
        let subject = Subject::of_device(&device, Some((0x2B, 1)), &system(), &personal);
        let told = Told::about(subject);
        let link: String = read_back(&told.link())
            .into_iter()
            .map(|(_, v)| v + "\n")
            .collect();
        for text in [told.text(), link] {
            for secret in ["mia", "nord", "0a", "02000000", "example"] {
                assert!(
                    !text.to_lowercase().contains(secret),
                    "{secret} of {said} in {text}"
                );
            }
            assert!(text.contains("1.0 "), "{text}");
            assert!(!text.contains(&device.id.to_string()), "{text}");
        }
    }
}

#[test]
fn an_old_firmware_version_is_not_told_as_the_one_it_has() {
    let at = Timestamp::from_millis(1);
    let of = |firmware: Reading<String>| {
        let mut device = device();
        device.firmware = firmware;
        Subject::of_device(&device, None, &system(), &Personal::default()).firmware
    };
    let live = Freshness::Live { received_at: at };
    assert_eq!(of(firmware("1.2", live)).as_deref(), Some("1.2"));
    assert_eq!(of(firmware("1.2", Freshness::Stale { since: at })), None);
    assert_eq!(of(Reading::Error(ReadError::NotReported)), None);
}

/// One owner's word for a "Fast Pair device" would stand on the page of every other maker's.
#[test]
fn a_name_that_stands_for_many_models_is_no_model() {
    for (brand, many) in [
        (None, "Fast Pair device"),
        (Some(Brand::Google), "Pixel Buds"),
    ] {
        let mut device = device();
        device.brand = brand;
        device.model = Some(many);
        assert_eq!(full_model(&device), None, "{many}");
        assert_eq!(confirmed::of_device(&device), None, "{many}");
    }
}
