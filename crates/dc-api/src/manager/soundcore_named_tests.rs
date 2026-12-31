//! A name of a Soundcore model decides only for a device that nothing else claims.

use dc_protocol::airpods::models::AIRPODS_UUID;
use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_protocol::model::{
    BOSE_UUID, GALAXY_MEP_UUID, GFPS_UUID, GOOGLE_MAESTRO_UUID, OPPO_UUID, SONY_V1_UUID,
    SONY_V2_UUID, SPP_UUID, Uuid128,
};
use dc_protocol::nothing::models::NOTHING_UUID;
use dc_protocol::sennheiser::models::SENNHEISER_UUID;
use dc_protocol::soundcore::models::vendor_uuid;
use dc_protocol::vivo::models::VIVO_UUID;
use dc_protocol::xiaomi::models::XIAOMI_UUID;
use dc_transport::{BtAddr, PairedDevice};

use super::Kind;

fn q30_named(more: Option<Uuid128>, modalias: Option<&str>) -> Kind {
    Kind::of(&PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: Some("Soundcore Life Q30".to_owned()),
        modalias: modalias.map(str::to_owned),
        uuids: std::iter::once(SPP_UUID).chain(more).collect(),
        connected: true,
        identity_known: true,
    })
}

// our rule A1: a Soundcore service that no row knows says more than Fast Pair does, so the R50i VI that lists one is checked, not
// read as Fast Pair alone. With the serial port alone Fast Pair still goes first.
#[test]
fn an_unknown_soundcore_service_wins_over_fast_pair() {
    let named = |uuids: Vec<Uuid128>| {
        Kind::of(&PairedDevice {
            addr: BtAddr([2, 0, 0, 0, 0, 7]),
            name: Some("soundcore R50i VI".to_owned()),
            modalias: None,
            uuids,
            connected: true,
            identity_known: true,
        })
    };
    let listed = vendor_uuid([0x39, 0x99]);
    let kind = named(vec![SPP_UUID, GFPS_UUID, listed]);
    assert!(matches!(kind, Kind::MaybeSoundcore(..)), "{kind:?}");
    let kind = named(vec![SPP_UUID, GFPS_UUID]);
    assert!(matches!(kind, Kind::Gfps(_)), "{kind:?}");
}

// our rule (docs/soundcore-id-audit.md, "Models tried by their name"): the service of every other brand, and Fast Pair, decide first
#[test]
fn a_service_of_any_brand_wins_over_the_name() {
    assert!(matches!(q30_named(None, None), Kind::MaybeSoundcore(..)));
    for service in [
        GFPS_UUID,
        GOOGLE_MAESTRO_UUID,
        NOTHING_UUID,
        OPPO_UUID,
        XIAOMI_UUID,
        EDIFIER_UUID,
        SENNHEISER_UUID,
        VIVO_UUID,
        vendor_uuid([0x39, 0x36]),
    ] {
        let kind = q30_named(Some(service), None);
        assert!(
            !matches!(
                kind,
                Kind::MaybeSoundcore(..) | Kind::NotRecognised | Kind::NeedsModalias
            ),
            "{service:?}: {kind:?}"
        );
    }
    let bose = q30_named(Some(BOSE_UUID), Some("bluetooth:v009Ep4072d0100"));
    assert!(matches!(bose, Kind::Bose(_)), "{bose:?}");
    // these need the modalias, and wait for it
    for service in [BOSE_UUID, AIRPODS_UUID, SONY_V1_UUID, SONY_V2_UUID] {
        assert_eq!(q30_named(Some(service), None), Kind::NeedsModalias);
    }
    // a brand's service without a model of that brand: still not ours to try
    let unknown = Some("bluetooth:v1234p0001d0100");
    assert_eq!(q30_named(Some(GALAXY_MEP_UUID), None), Kind::NotRecognised);
    for service in [BOSE_UUID, AIRPODS_UUID, SONY_V1_UUID, SONY_V2_UUID] {
        let kind = q30_named(Some(service), unknown);
        assert_eq!(kind, Kind::NotRecognised, "{service:?}");
    }
}
