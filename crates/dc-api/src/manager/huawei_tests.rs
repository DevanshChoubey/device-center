//! Which paired devices the manager takes for Huawei and Honor earbuds, and how it opens them.

use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_protocol::huawei::models::model_by_name;
use dc_protocol::model::{GFPS_UUID, SONY_V1_UUID, SPP_UUID};
use dc_transport::LinkProfile;

use super::*;

fn kind(name: &str, uuids: &[Uuid128]) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    })
}

fn huawei(name: &str) -> Kind {
    Kind::Huawei(model_by_name(name).unwrap())
}

// provenance: derived-doc: the names are those of OpenFreebuds d2b4905 driver/constants.py. The serial
// port service is anyone's, so a name that is not in the table is never opened.
#[test]
fn the_whole_name_decides_and_every_other_brand_comes_first() {
    let name = "HUAWEI FreeBuds 5";
    assert_eq!(kind(name, &[SPP_UUID]), huawei(name));
    assert_eq!(kind(name, &[GFPS_UUID, SPP_UUID]), huawei(name));
    assert_eq!(kind(name, &[SPP_UUID, EDIFIER_UUID]), Kind::Edifier);
    assert!(!matches!(
        kind(name, &[SPP_UUID, SONY_V1_UUID]),
        Kind::Huawei(_)
    ));
    for other in ["My FreeBuds 5", "HUAWEI WATCH GT 5", "HONOR 200"] {
        assert_eq!(kind(other, &[SPP_UUID]), Kind::NotRecognised, "{other}");
    }
}

#[test]
fn listed_earbuds_say_what_can_be_done_with_them() {
    let id = dc_core::DeviceId::from_bytes([7; 16]);
    for (name, brand, settings, batteries) in [
        (
            "HUAWEI FreeBuds 5",
            Brand::Huawei,
            SettingsSupport::CliOnly,
            3,
        ),
        (
            "HUAWEI FreeLace Pro",
            Brand::Huawei,
            SettingsSupport::ReadingsOnly,
            1,
        ),
        (
            "HONOR Earbuds 4",
            Brand::Honor,
            SettingsSupport::ReadingsOnly,
            3,
        ),
        (
            "HUAWEI FreeBuds 3",
            Brand::Huawei,
            SettingsSupport::ReadingsOnly,
            3,
        ),
        (
            "HUAWEI FreeLace Pro 2",
            Brand::Huawei,
            SettingsSupport::CliOnly,
            1,
        ),
        (
            "HUAWEI FreeBuds 4",
            Brand::Huawei,
            SettingsSupport::NotSupported,
            3,
        ),
    ] {
        let s = huawei(name).snapshot(id, None, None);
        assert_eq!((s.model, s.brand), (Some(name), Some(brand)));
        assert_eq!((s.settings, s.battery.len()), (settings, batteries));
        match session_kind(huawei(name)) {
            // Nothing is sent to a model known by name only.
            None => assert_eq!(settings, SettingsSupport::NotSupported),
            Some(session) => {
                assert_eq!(session.profile(), LinkProfile::Rfcomm { service: SPP_UUID });
            }
        }
    }
}
