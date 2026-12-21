//! The device manager's Bose decisions: which devices are Bose, the profile they open on, and
//! the snapshot a Bose device starts from.

use dc_protocol::bose::models::BoseModelId;
use dc_protocol::model::{BOSE_UUID, SPP_UUID};
use dc_transport::LinkProfile;

use super::*;

// derived-upstream: boseBuds/boseBudsDevice.js (BoseBudsUUID plus SPP, modalias `v009Ep<id>d`),
// c7d169b; product id 4072 is the QuietComfort Ultra Earbuds (boseBudsConfig.js).
fn bose_device(modalias: Option<&str>) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("Pocket Buds".to_owned()),
        modalias: modalias.map(str::to_owned),
        uuids: vec![BOSE_UUID, SPP_UUID],
        connected: false,
        identity_known: true,
    }
}

#[test]
fn bose_kind_by_uuid_and_modalias() {
    let device = bose_device(Some("bluetooth:v009Ep4072d0100"));
    let Kind::Bose(model) = Kind::of(&device) else {
        panic!("not Bose: {:?}", Kind::of(&device));
    };
    assert_eq!(model.id, BoseModelId::QcUltraEarbuds);
    let s = Kind::of(&device).snapshot(DeviceId::from_bytes([1; 16]), device.name.clone(), None);
    assert_eq!(s.model, Some("QuietComfort Ultra Earbuds"));
    assert_eq!(s.brand, Some(Brand::Bose));
    assert_eq!(
        s.parts,
        &[
            dc_core::Part::Left,
            dc_core::Part::Right,
            dc_core::Part::Case
        ]
    );
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert!(s.bose.is_some());
}

#[test]
fn bose_waits_for_modalias() {
    let device = bose_device(None);
    assert!(matches!(Kind::of(&device), Kind::NeedsModalias));
}

// The service id is not Bose's alone: a Sony WF-1000XM5, a Jabra Elite 8 Active Gen 2 and a Skullcandy
// Crusher Evo list it too. provenance: derived-doc: Omega-Destroyer/PairFree
// docs/skullcandy/PROTOCOL.md:656, 0ebba78, read 2026-12-21. The product ids are made up but the vendors are
// not Bose's 009E. Such a device with a serial port gets no session, so nothing is sent to it, and it is not
// called Bose, with or without its modalias.
#[test]
fn another_makers_device_with_the_same_service_is_sent_nothing() {
    for modalias in [
        None,
        Some(""),
        Some("bluetooth:v0067p0000d0100"),
        Some("bluetooth:v054Cp0000d0100"),
        Some("usb:v05A7p4072d0100"),
    ] {
        let device = bose_device(modalias);
        let kind = Kind::of(&device);
        assert!(!matches!(kind, Kind::Bose(_)), "{modalias:?}");
        assert!(kind.session().is_none(), "{modalias:?}");
        let s = kind.snapshot(DeviceId::from_bytes([1; 16]), device.name.clone(), None);
        assert_eq!((s.brand, s.model), (None, None), "{modalias:?}");
        assert!(s.bose.is_none(), "{modalias:?}");
    }
}

#[test]
fn bose_device_opens_on_spp() {
    let device = bose_device(Some("bluetooth:v009Ep4072d0100"));
    let Kind::Bose(model) = Kind::of(&device) else {
        panic!("not Bose");
    };
    let kind = supervisor::SessionKind::Bose { model };
    assert!(matches!(
        kind.profile(),
        LinkProfile::Rfcomm { service } if service == SPP_UUID
    ));
}

#[test]
fn bose_sony_fields_are_unsupported() {
    let device = bose_device(Some("bluetooth:v009Ep4072d0100"));
    let s = Kind::of(&device).snapshot(DeviceId::from_bytes([1; 16]), device.name.clone(), None);
    let reason = || "not available on QuietComfort Ultra Earbuds".to_owned();
    assert_eq!(s.listening, Reading::Unsupported { reason: reason() });
    assert_eq!(s.equalizer, Reading::Unsupported { reason: reason() });
    assert_eq!(s.speak_to_chat, Reading::Unsupported { reason: reason() });
    assert_eq!(s.dsee, Reading::Unsupported { reason: reason() });
    assert_eq!(s.paired_hosts, Reading::Unsupported { reason: reason() });
    assert_eq!(s.auto_power_off, Reading::Unsupported { reason: reason() });
    assert_eq!(
        s.voice_notifications,
        Reading::Unsupported { reason: reason() }
    );
}

#[test]
fn other_devices_have_no_bose_readings() {
    let sony = PairedDevice {
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        uuids: vec![dc_protocol::model::SONY_V1_UUID],
        ..bose_device(None)
    };
    let s = Kind::of(&sony).snapshot(DeviceId::from_bytes([1; 16]), None, None);
    assert!(s.bose.is_none());
    let unknown = PairedDevice {
        uuids: Vec::new(),
        ..bose_device(None)
    };
    let s = Kind::of(&unknown).snapshot(DeviceId::from_bytes([1; 16]), None, None);
    assert!(s.bose.is_none());
}

// The decision "is this a Bose device" is made once (`bose_of`) for the manager and the tap.
#[tokio::test]
async fn the_manager_and_the_tap_agree_on_which_devices_are_bose() {
    use std::sync::Arc;
    let devices = [
        (bose_device(Some("bluetooth:v009Ep4072d0100")), true),
        // no modalias yet: not a model, so neither opens nor scrubs it as Bose
        (bose_device(None), false),
        // an unknown product id
        (bose_device(Some("bluetooth:v009Ep0000d0100")), false),
        // SPP alone
        (
            PairedDevice {
                uuids: vec![SPP_UUID],
                ..bose_device(Some("bluetooth:v009Ep4072d0100"))
            },
            false,
        ),
    ];
    for (device, bose) in devices {
        let transport = Arc::new(dc_transport::RecordedTransport::new(
            device.clone(),
            dc_transport::parse("").unwrap(),
        ));
        let tap = Tap::new(transport, FrameSink::masked(|_| {}), [0; 32]);
        tap.paired_devices().await.unwrap();
        assert_eq!(matches!(Kind::of(&device), Kind::Bose(_)), bose, "Kind::of");
        assert_eq!(tap.chooses_bose(device.addr), bose, "the tap");
    }
}

// derived-doc: docs/bose-id-audit.md, "Models": the QuietComfort Earbuds of 2020 list Bose's
// service and no serial port, and are opened on it.
#[test]
fn the_earbuds_without_a_serial_port_open_on_the_bose_service() {
    let mut device = bose_device(Some("bluetooth:v009Ep402Fd0100"));
    device.uuids = vec![BOSE_UUID];
    let Kind::Bose(model) = Kind::of(&device) else {
        panic!("not Bose");
    };
    assert_eq!(model.id, BoseModelId::QcEarbuds);
    let kind = supervisor::SessionKind::Bose { model };
    assert!(matches!(
        kind.profile(),
        LinkProfile::Rfcomm { service } if service == BOSE_UUID
    ));
}

// our rule A1: a model that is only recognised gets no session, and says it is not supported.
#[test]
fn a_recognised_bose_model_that_is_not_read_has_no_session() {
    let device = bose_device(Some("bluetooth:v009Ep4014d0100"));
    let kind = Kind::of(&device);
    assert!(kind.session().is_none());
    let s = kind.snapshot(DeviceId::from_bytes([1; 16]), device.name.clone(), None);
    assert_eq!(s.model, Some("QuietControl 30"));
    assert_eq!(s.settings, SettingsSupport::NotSupported);
}
