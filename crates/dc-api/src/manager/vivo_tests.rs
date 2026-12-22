//! Which paired devices the manager takes for vivo, and what it lists for the rest of the table.

use dc_core::{LinkState, Timestamp};
use dc_protocol::model::{GFPS_UUID, OPPO_UUID};
use dc_protocol::vivo::models::{VIVO_MODELS, VIVO_UUID, model_by_name};

use super::*;

fn kind(name: Option<&str>, uuids: &[Uuid128]) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: name.map(str::to_owned),
        modalias: None,
        uuids: uuids.to_vec(),
        connected: false,
        identity_known: true,
    })
}

// The service and the names: docs/vivo-id-audit.md ("Recognition").
#[test]
fn a_session_runs_only_for_a_tried_model_with_the_service() {
    for m in VIVO_MODELS {
        let with_service = kind(Some(m.name), &[GFPS_UUID, VIVO_UUID]);
        match m.tested {
            Some(tested) => {
                assert_eq!(with_service, Kind::Vivo(m, tested));
                assert!(matches!(
                    session_kind(with_service),
                    Some(supervisor::SessionKind::Vivo { .. })
                ));
            }
            // An untried model keeps its Fast Pair readings where it has them.
            None => assert!(matches!(with_service, Kind::Gfps(_)), "{}", m.name),
        }
        let by_name = kind(Some(m.name), &[]);
        assert_eq!(by_name, Kind::VivoListed(Some(m)));
        assert!(session_kind(by_name).is_none());
    }
    assert_eq!(
        kind(Some("My earbuds"), &[VIVO_UUID]),
        Kind::VivoListed(None)
    );
    assert_eq!(kind(None, &[VIVO_UUID]), Kind::NeedsModalias);
    assert_eq!(kind(Some("vivo X200"), &[]), Kind::NotRecognised);
    // Another family decides first.
    assert!(matches!(
        kind(Some("vivo TWS 4"), &[OPPO_UUID, VIVO_UUID]),
        Kind::Oppo { .. }
    ));
}

#[test]
fn a_listed_device_says_what_it_has() {
    let id = dc_core::DeviceId::from_bytes([7; 16]);
    let since = Timestamp::from_millis(5);
    let tried = kind(Some("vivo TWS 4"), &[VIVO_UUID]).snapshot(id, None, None);
    assert_eq!(
        (tried.model, tried.brand, tried.settings),
        (
            Some("vivo TWS 4"),
            Some(Brand::Vivo),
            SettingsSupport::CliOnly
        )
    );
    assert_eq!(
        tried.vivo.unwrap().noise_control,
        Reading::Error(ReadError::NotConnected)
    );
    for (name, brand, reason) in [
        (
            "iQOO TWS Air2",
            Brand::Iqoo,
            "not confirmed on this model yet, so Device Center reads nothing",
        ),
        // A tried model without the service.
        (
            "vivo TWS 4",
            Brand::Vivo,
            "does not list the control service",
        ),
    ] {
        let model = model_by_name(name);
        let s = Kind::VivoListed(model).snapshot(id, None, Some(since));
        assert_eq!((s.model, s.brand), (Some(name), Some(brand)));
        assert_eq!(s.settings, SettingsSupport::NotSupported);
        assert_eq!(s.link, LinkState::Connected { since });
        assert_eq!(s.battery.len(), 3);
        for part in s.battery {
            assert!(
                matches!(&part.reading, Reading::Unsupported { reason: r } if r.contains(reason)),
                "{name}"
            );
        }
    }
    let unknown = Kind::VivoListed(None).snapshot(id, None, None);
    assert_eq!(unknown.model, Some(crate::vivo::FAMILY_LABEL));
}
