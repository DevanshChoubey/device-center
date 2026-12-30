//! Which paired devices the manager takes for a model of `crate::earbuds`.

use dc_protocol::earbuds::models::AIROHA_UUID;
use dc_protocol::model::{GFPS_UUID, SPP_UUID};

use super::*;

fn device(name: &str, uuids: &[Uuid128]) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    }
}

fn kind(name: &str, uuids: &[Uuid128]) -> Kind {
    Kind::of(&device(name, uuids))
}

// provenance: docs/earbuds-id-audit.md, "Recognised by"
#[test]
fn the_whole_name_and_the_serial_port_make_a_model() {
    for (name, brand, batteries) in [
        ("SOUNDPEATS H3", Brand::Soundpeats, 3),
        ("SOUNDPEATS Space", Brand::Soundpeats, 1),
        ("TRUEFREE Clip C10", Brand::Truefree, 3),
        ("EarFun Air Pro 4+", Brand::Earfun, 3),
        ("EarFun Free 2S", Brand::Earfun, 2),
        ("1MORE SonoFlow", Brand::OneMore, 1),
        ("1MORE S11", Brand::OneMore, 2),
        ("Baseus Bowie MH1", Brand::Baseus, 1),
    ] {
        let found = kind(name, &[SPP_UUID, GFPS_UUID]);
        assert!(found.session().is_some(), "{name}");
        let s = found.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
        assert_eq!(
            (s.model, s.brand, s.battery.len()),
            (Some(name), Some(brand), batteries)
        );
        let not_connected = Reading::Error(dc_core::ReadError::NotConnected);
        assert!(s.battery.iter().all(|p| p.reading == not_connected));
    }
}

#[test]
fn a_technics_model_has_the_service_of_its_chip() {
    let found = kind("EAH-AZ100", &[AIROHA_UUID, GFPS_UUID]);
    let s = found.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
    assert_eq!(
        (s.model, s.brand),
        (Some("Technics EAH-AZ100"), Some(Brand::Technics))
    );
}

// provenance: docs/earbuds-id-audit.md, "Older Pixel Buds" and "Beats": the service of the first, and for the second the serial port, only
// where Apple's own link cannot be opened.
#[test]
fn older_pixel_buds_and_beats() {
    use dc_protocol::airpods::models::AIRPODS_UUID;
    use dc_protocol::earbuds::models::PIXEL_UUID;
    use dc_protocol::model::GOOGLE_MAESTRO_UUID;
    let found = kind("Pixel Buds A-Series", &[PIXEL_UUID, GFPS_UUID]);
    let s = found.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
    assert_eq!(
        (s.model, s.brand, s.battery.len()),
        (Some("Pixel Buds A-Series"), Some(Brand::Google), 3)
    );
    // Without that service it is what it was: a Fast Pair device.
    assert_eq!(
        kind("Pixel Buds A-Series", &[GFPS_UUID]),
        Kind::Gfps(GFPS_UUID)
    );
    // The later ones have the same name, and a service that decides first.
    assert!(matches!(
        kind("Pixel Buds", &[GOOGLE_MAESTRO_UUID, GFPS_UUID]),
        Kind::Pixel(_)
    ));
    let fit = PairedDevice {
        modalias: Some("bluetooth:v004Cp2012d0100".to_owned()),
        ..device("Buds of Alice", &[SPP_UUID, AIRPODS_UUID])
    };
    let serial = Kind::beats(&fit).unwrap();
    let s = serial.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
    assert_eq!(
        (s.model, s.brand, s.class, s.battery.len()),
        (
            Some("Beats Fit Pro"),
            Some(Brand::Apple),
            Some(dc_core::DeviceClass::Earbuds),
            1
        )
    );
    // Linux has Apple's link, which says more.
    assert_eq!(
        matches!(Kind::of(&fit), Kind::Airpods(_)),
        cfg!(target_os = "linux")
    );
    assert_eq!(Kind::beats(&device("SOUNDPEATS H3", &[SPP_UUID])), None);
}

// provenance: docs/earbuds-id-audit.md, "JBL with Airoha's chips": the name, and the chip maker's serial service.
#[test]
fn a_jbl_with_airohas_chip_needs_its_service() {
    let tune = kind("JBL Tune 770NC", &[AIROHA_UUID, GFPS_UUID]);
    let s = tune.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
    assert_eq!(
        (s.model, s.brand, s.battery.len()),
        (Some("JBL Tune 770NC"), Some(Brand::Jbl), 1)
    );
    // A real one listed no such service (PairFree 67877f47 docs/jbl/PROTOCOL.md section 10, issue 247): it stays what it was.
    assert_eq!(kind("JBL Tune 770NC", &[GFPS_UUID]), Kind::Gfps(GFPS_UUID));
}

#[test]
fn anything_less_is_not_opened_as_one() {
    for (name, uuids) in [
        ("SOUNDPEATS H3", &[][..]),
        ("My H3", &[SPP_UUID]),
        ("SOUNDPEATS H33", &[SPP_UUID]),
        // other chips, whose protocols this app does not speak
        ("EarFun Air", &[SPP_UUID]),
        // Technics is not on the serial port, and others have its service
        ("Technics EAH-AZ100", &[SPP_UUID]),
        ("Somebody's Buds", &[AIROHA_UUID]),
        ("EarFun Free Pro 2", &[SPP_UUID]),
        ("SOUNDPEATS Capsule3 Pro", &[SPP_UUID]),
    ] {
        assert_eq!(kind(name, uuids), Kind::NotRecognised, "{name}");
    }
    // Fast Pair still reads the batteries of those
    assert_eq!(
        kind("EarFun Air", &[SPP_UUID, GFPS_UUID]),
        Kind::Gfps(GFPS_UUID)
    );
}

// provenance: docs/earbuds-id-audit.md, "Haylou", "QCY" and "TOZO"
#[test]
fn a_model_on_low_energy_needs_no_service_and_keeps_its_fast_pair() {
    for (name, brand, batteries) in [
        ("QCY H3 Pro", Brand::Qcy, 1),
        ("QCY MeloBuds N30", Brand::Qcy, 3),
        ("QCY MeloBuds Pro", Brand::Qcy, 3),
        ("QCY C1", Brand::Qcy, 1),
        ("TOZO AeroSound6 Pro", Brand::Tozo, 2),
        ("TOZO H20", Brand::Tozo, 1),
    ] {
        let found = kind(name, &[]);
        let s = found.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
        assert_eq!(
            (s.model, s.brand, s.battery.len()),
            (Some(name), Some(brand), batteries)
        );
        let with = kind(name, &[SPP_UUID, GFPS_UUID]);
        assert!(matches!(with, Kind::Earbuds(_, Some(GFPS_UUID))), "{name}");
    }
    // on the serial port Fast Pair has less to say
    assert!(matches!(
        kind("SOUNDPEATS H3", &[SPP_UUID, GFPS_UUID]),
        Kind::Earbuds(_, None)
    ));
    // a QCY name of two kinds of chip, and TOZO with another protocol
    for name in ["QCY T13", "TOZO-NC7"] {
        assert_eq!(kind(name, &[SPP_UUID]), Kind::NotRecognised, "{name}");
    }
}

#[test]
fn a_haylou_s40_has_the_service_of_its_maker() {
    use dc_protocol::earbuds::models::HAYLOU_UUID;
    let found = kind("Haylou S40", &[SPP_UUID, HAYLOU_UUID]);
    let s = found.snapshot(dc_core::DeviceId::from_bytes([7; 16]), None, None);
    assert_eq!(
        (s.model, s.brand),
        (Some("Haylou S40"), Some(Brand::Haylou))
    );
    assert_eq!(kind("Haylou S40", &[SPP_UUID]), Kind::NotRecognised);
}
