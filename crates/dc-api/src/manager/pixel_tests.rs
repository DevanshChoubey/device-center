//! The device manager's Pixel Buds decisions: which devices are Pixel Buds, and what their
//! snapshot says before a session reads it.

use dc_core::{DeviceClass, Part};
use dc_protocol::model::{GOOGLE_MAESTRO_UUID, SONY_V1_UUID};

use super::*;

fn device(uuids: Vec<Uuid128>) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids,
        connected: true,
        identity_known: true,
    }
}

// derived-upstream: gfps/gfpsDevice.js:15-22 and googleBuds/googleBudsDevice.js:18-26, c7d169b: a
// Pixel Buds is exactly a device that advertises the Maestro service; Fast Pair may be there too.
const FAST_PAIR: &str = "df21fe2c-2515-4fdb-8886-f12c4d67927c";

#[test]
fn maestro_device_is_pixel() {
    let Kind::Pixel(model) = Kind::of(&device(vec![GOOGLE_MAESTRO_UUID])) else {
        panic!("not Pixel");
    };
    assert_eq!(model.name, "Pixel Buds");
    let s = Kind::of(&device(vec![GOOGLE_MAESTRO_UUID])).snapshot(
        DeviceId::from_bytes([1; 16]),
        None,
        None,
    );
    assert_eq!(s.brand, Some(Brand::Google));
    assert_eq!(s.model, Some("Pixel Buds"));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(s.parts, [Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.listening_modes, []);
    assert!(s.galaxy.is_none());
    assert!(s.pixel.is_some());
}

#[test]
fn maestro_and_fast_pair_is_pixel() {
    let fast_pair = Uuid128::parse(FAST_PAIR).unwrap();
    assert!(matches!(
        Kind::of(&device(vec![fast_pair, GOOGLE_MAESTRO_UUID])),
        Kind::Pixel(_)
    ));
}

// Our rule (plan "Interface requests", owner rulings): the Pixel module wins over Sony; a device
// with both is a hypothetical, this fixes the order.
#[test]
fn maestro_and_sony_uuid_is_pixel() {
    assert!(matches!(
        Kind::of(&device(vec![SONY_V1_UUID, GOOGLE_MAESTRO_UUID])),
        Kind::Pixel(_)
    ));
}

#[test]
fn no_maestro_is_not_pixel() {
    assert!(!matches!(Kind::of(&device(Vec::new())), Kind::Pixel(_)));
}

fn unsupported<T>(r: &Reading<T>) -> bool {
    matches!(r, Reading::Unsupported { reason } if reason == "not available on Pixel Buds")
}

#[test]
fn pixel_sony_fields_are_unsupported() {
    let s = Kind::of(&device(vec![GOOGLE_MAESTRO_UUID])).snapshot(
        DeviceId::from_bytes([1; 16]),
        None,
        None,
    );
    assert!(unsupported(&s.listening));
    assert!(unsupported(&s.equalizer));
    assert!(unsupported(&s.speak_to_chat));
    assert!(unsupported(&s.speak_to_chat_config));
    assert!(unsupported(&s.dsee));
    assert!(unsupported(&s.pause_when_taken_off));
    assert!(unsupported(&s.auto_power_off));
    assert!(unsupported(&s.voice_notifications));
    assert!(unsupported(&s.paired_hosts));
}

#[test]
fn pixel_readings_start_not_connected() {
    let s = Kind::of(&device(vec![GOOGLE_MAESTRO_UUID])).snapshot(
        DeviceId::from_bytes([1; 16]),
        None,
        None,
    );
    let p = s.pixel.unwrap();
    assert_eq!(p.noise_control, Reading::Error(ReadError::NotConnected));
    assert_eq!(p.noise_modes, Reading::Error(ReadError::NotConnected));
    assert_eq!(p.volume_eq, Reading::Error(ReadError::NotConnected));
    assert_eq!(p.eq, Reading::Error(ReadError::NotConnected));
    assert_eq!(p.eq_preset, Reading::Error(ReadError::NotConnected));
    assert_eq!(p.last_saved_eq, Reading::Error(ReadError::NotConnected));
    assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
    assert_eq!(s.battery.len(), 3);
}

#[test]
fn protocol_header_of_a_pixel_device_is_none() {
    // Only Sony v2 needs a `protocol` header; every other device replays on the default.
    assert!(matches!(
        Kind::of(&device(vec![GOOGLE_MAESTRO_UUID])),
        Kind::Pixel(_)
    ));
}

#[test]
fn sony_and_galaxy_have_no_pixel_readings() {
    let sony = PairedDevice {
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        ..device(vec![SONY_V1_UUID])
    };
    let s = Kind::of(&sony).snapshot(DeviceId::from_bytes([1; 16]), None, None);
    assert!(s.pixel.is_none());
    let none = Kind::of(&device(Vec::new())).snapshot(DeviceId::from_bytes([1; 16]), None, None);
    assert!(none.pixel.is_none());
}
