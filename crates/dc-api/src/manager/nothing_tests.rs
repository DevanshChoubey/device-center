//! The device manager's Nothing and CMF decisions: which devices are Nothing, and what a
//! Nothing device's snapshot says before any session has read it.

use dc_core::Part;
use dc_protocol::model::{SONY_V1_UUID, SPP_UUID};
use dc_protocol::nothing::models::NOTHING_UUID;

use super::*;

fn nothing_device(uuids: Vec<Uuid128>, name: Option<&str>) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 0x21]),
        name: name.map(str::to_owned),
        modalias: None,
        uuids,
        connected: false,
        identity_known: true,
    }
}

// derived-upstream: nothingBudsDevice.js:16-21 (the vendor UUID identifies the family; the
// name only picks a model, nothingBudsSocket.js:335-356), c7d169b.
#[test]
fn nothing_uuid_is_nothing_kind() {
    let named = nothing_device(vec![SPP_UUID, NOTHING_UUID], Some("Nothing Ear (a)"));
    let Kind::Nothing { by_name, profile } = Kind::of(&named) else {
        panic!("not Nothing: {:?}", Kind::of(&named));
    };
    assert_eq!(by_name.map(|m| m.id), Some(0xB162));
    assert_eq!(profile, NOTHING_UUID);
    let other = nothing_device(vec![NOTHING_UUID], Some("Studio Cans"));
    assert!(matches!(
        Kind::of(&other),
        Kind::Nothing { by_name: None, .. }
    ));
    let unnamed = nothing_device(vec![NOTHING_UUID], None);
    assert!(matches!(
        Kind::of(&unnamed),
        Kind::Nothing { by_name: None, .. }
    ));
}

// Never waits for a modalias: the vendor UUID alone decides.
#[test]
fn nothing_never_needs_a_modalias() {
    let device = nothing_device(vec![NOTHING_UUID], Some("Nothing Ear (a)"));
    assert!(!matches!(Kind::of(&device), Kind::NeedsModalias));
}

// The Nothing UUID decides before the Sony table, whatever else the device lists.
#[test]
fn nothing_uuid_beats_a_sony_uuid() {
    let device = nothing_device(vec![SONY_V1_UUID, NOTHING_UUID], Some("Nothing Ear"));
    assert!(matches!(Kind::of(&device), Kind::Nothing { .. }));
}

// A device with no Nothing UUID is not Nothing, whatever its name says.
#[test]
fn a_nothing_name_without_the_uuid_is_not_nothing() {
    let device = nothing_device(vec![SPP_UUID], Some("Nothing Ear (a)"));
    assert!(matches!(Kind::of(&device), Kind::NotRecognised));
}

#[test]
fn nothing_before_connect_snapshot() {
    let device = nothing_device(vec![NOTHING_UUID], Some("Nothing Ear (a)"));
    let id = DeviceId::from_bytes([3; 16]);
    let s = Kind::of(&device).snapshot(id, device.name.clone(), None);
    assert_eq!(s.brand, Some(Brand::Nothing));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.model, Some("Nothing Ear (a)"));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.battery.len(), 3);
    assert!(
        s.battery
            .iter()
            .all(|b| b.reading == Reading::Error(ReadError::NotConnected))
    );
    let n = s.nothing.expect("Nothing readings");
    assert_eq!(n.noise_control, Reading::Error(ReadError::NotConnected));
    // derived-upstream: deviceConfigs/NothingEarA.js has no personalised ANC or spatial audio.
    assert!(matches!(n.spatial_audio, Reading::Unsupported { .. }));
    assert!(matches!(s.listening, Reading::Unsupported { .. }));

    let headphone = nothing_device(vec![NOTHING_UUID], Some("Nothing Headphone (1)"));
    let s = Kind::of(&headphone).snapshot(id, headphone.name.clone(), None);
    assert_eq!(s.model, Some("Nothing Headphone (1)"));
    assert_eq!(s.class, Some(DeviceClass::Headphones));
    assert_eq!(s.parts, &[Part::Single]);

    // a name that points at no model: nothing is known until the device reports its id
    let unknown = nothing_device(vec![NOTHING_UUID], Some("Studio Cans"));
    let s = Kind::of(&unknown).snapshot(id, unknown.name.clone(), None);
    assert_eq!(s.model, None);
    assert_eq!(s.brand, Some(Brand::Nothing));
    assert_eq!(s.parts, <&[Part]>::default());
}
