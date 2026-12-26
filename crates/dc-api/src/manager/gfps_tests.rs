//! The device manager's Fast Pair decisions: which devices are Fast Pair, and that a brand
//! module always wins over Fast Pair (plan "Recognition and precedence").

use dc_protocol::model::{
    BOSE_UUID, GALAXY_MEP_UUID, GFPS_UUID, GOOGLE_MAESTRO_UUID, SONY_V1_UUID, SONY_V2_UUID,
    SPP_UUID,
};

use super::*;

fn device(uuids: Vec<Uuid128>, name: Option<&str>, modalias: Option<&str>) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 9]),
        name: name.map(str::to_owned),
        modalias: modalias.map(str::to_owned),
        uuids,
        connected: true,
        identity_known: true,
    }
}

// derived-upstream: enhancedDeviceSupportManager.js:102-207 (GFPS is the last check, the first
// match wins), c7d169b
#[test]
fn fast_pair_alone_is_gfps() {
    let d = device(vec![GFPS_UUID], None, None);
    assert_eq!(Kind::of(&d), Kind::Gfps(GFPS_UUID));
}

// derived-upstream: enhancedDeviceSupportManager.js:102-207, c7d169b: a brand check earlier in
// the list answers first, whether or not the model has a ported session (plan call 1)
#[test]
fn brand_wins_over_fast_pair() {
    // derived-upstream: cfg/WH-1000XM5.js modaliasPrefix, c7d169b
    let xm5 = device(
        vec![SONY_V2_UUID, GFPS_UUID],
        Some("Studio Cans"),
        Some("bluetooth:v054Cp0DF0d0C00"),
    );
    assert!(
        matches!(Kind::of(&xm5), Kind::SonyV2 { .. }),
        "{:?}",
        Kind::of(&xm5)
    );

    // derived-upstream: galaxyBudsDetector.js (MEP + SPP + colour id 0x012A is a Buds Pro), c7d169b
    let pro_uuids = |extra: &str| {
        vec![
            GALAXY_MEP_UUID,
            SPP_UUID,
            Uuid128::parse(extra).unwrap(),
            GFPS_UUID,
        ]
    };
    let pro = device(
        pro_uuids("d908aab5-7a90-4cbe-8641-86a553db012a"),
        Some("Pocket Buds"),
        None,
    );
    assert!(
        matches!(Kind::of(&pro), Kind::Galaxy(..)),
        "{:?}",
        Kind::of(&pro)
    );
}

// provenance: observed, the LinkBuds Clip speaks protocol v2 and reports this name (mos9527
// docs/device-support/WF-LC900.md, 6d6296ad); only one source knows it, so it is only read (ours).
#[test]
fn linkbuds_clip_gets_a_sony_session_and_is_only_read() {
    let clip = device(
        vec![SONY_V2_UUID, GFPS_UUID],
        Some("LinkBuds Clip"),
        Some("bluetooth:v0000p0000"),
    );
    let kind = Kind::of(&clip);
    assert!(matches!(kind, Kind::SonyV2 { .. }), "{kind:?}");
    let s = kind.snapshot(dc_core::DeviceId::from_bytes([1; 16]), None, None);
    assert_eq!(s.model, Some("LinkBuds Clip"));
    assert_eq!(s.settings, SettingsSupport::ReadingsOnly);
}

// derived-upstream: galaxyBudsDetector.js (MEP + SPP + colour id 0x0116 is a Buds Live), c7d169b:
// a Galaxy model that also advertises Fast Pair stays Galaxy; it does not fall back to Fast Pair
// (plan call 1). (Written while only the Buds Pro layout was decoded, so the Live had no session;
// the rule is the same now that it has one.)
#[test]
fn unported_galaxy_model_with_fast_pair_stays_galaxy() {
    let live = device(
        vec![
            GALAXY_MEP_UUID,
            SPP_UUID,
            Uuid128::parse("d908aab5-7a90-4cbe-8641-86a553db0116").unwrap(),
            GFPS_UUID,
        ],
        Some("Pocket Buds"),
        None,
    );
    assert!(
        matches!(Kind::of(&live), Kind::Galaxy(..)),
        "{:?}",
        Kind::of(&live)
    );
}

// derived-upstream: enhancedDeviceSupportManager.js:184-191 (a `pending` answer stops the loop),
// c7d169b
#[test]
fn sony_waiting_for_modalias_is_not_fast_pair() {
    let d = device(vec![SONY_V1_UUID, GFPS_UUID], Some("Studio Cans"), None);
    assert_eq!(Kind::of(&d), Kind::NeedsModalias);
}

// derived-upstream: enhancedDeviceSupportManager.js:102-207 (`isSonyV1` says no, the loop goes
// on to `isGfps`), c7d169b
#[test]
fn sony_uuid_without_table_entry_falls_back() {
    let d = device(
        vec![SONY_V1_UUID, GFPS_UUID],
        Some("Studio Cans"),
        Some("bluetooth:v0000p0000d0000"),
    );
    assert_eq!(Kind::of(&d), Kind::Gfps(GFPS_UUID));
}

// derived-doc: GalaxyBudsClient GalaxyBudsRFCommProtocol.md:302-306, 9896f5e (the id 0x016B). The kind
// holds the service and nothing of the model, so a Galaxy Buds On gets what any unknown device gets.
#[test]
fn a_buds_on_with_fast_pair_is_any_unknown_fast_pair_device() {
    let id = Uuid128::parse("d908aab5-7a90-4cbe-8641-86a553db016b").unwrap();
    let buds_on = device(
        vec![GALAXY_MEP_UUID, SPP_UUID, id, GFPS_UUID],
        Some("Galaxy Buds On"),
        None,
    );
    let unknown = device(vec![GFPS_UUID], Some("Pocket Buds"), None);
    assert_eq!(Kind::of(&buds_on), Kind::of(&unknown));
    assert_eq!(Kind::of(&buds_on), Kind::Gfps(GFPS_UUID));
}

// derived-upstream: gfpsDevice.js:17-19 (the Maestro UUID is skipped), c7d169b
#[test]
fn maestro_uuid_is_not_fast_pair() {
    let d = device(vec![GFPS_UUID, GOOGLE_MAESTRO_UUID], None, None);
    assert!(matches!(Kind::of(&d), Kind::Pixel(_)));
}

#[test]
fn gfps_snapshot_lists_without_session() {
    let id = DeviceId::from_bytes([3; 16]);
    let s = Kind::Gfps(GFPS_UUID).snapshot(id, None, None);
    assert_eq!(s.model, Some("Fast Pair device"));
    assert_eq!(s.brand, None);
    assert_eq!(s.settings, SettingsSupport::ReadingsOnly);
    assert_eq!(
        s.gfps.as_ref().map(|g| g.noise_control.clone()),
        Some(Reading::Error(ReadError::NotConnected))
    );
    assert!(matches!(&s.listening, Reading::Unsupported { .. }));
}

// our plan call 1 (a brand module always wins), for the brands that were merged before Fast Pair; and
// a device their modules do not claim is still found by its Fast Pair service
#[test]
fn nothing_soundcore_and_bose_win_over_fast_pair() {
    use dc_protocol::soundcore::models::{SOUNDCORE_MODELS, vendor_uuid};
    let soundcore = vendor_uuid(SOUNDCORE_MODELS.first().unwrap().code);
    let d = device(vec![NOTHING_UUID, GFPS_UUID], None, None);
    assert!(matches!(Kind::of(&d), Kind::Nothing { .. }));
    let d = device(vec![SPP_UUID, soundcore, GFPS_UUID], None, None);
    assert!(matches!(Kind::of(&d), Kind::Soundcore(..)));
    let bose = Some("bluetooth:v009Ep4072d0100");
    let d = device(vec![BOSE_UUID, SPP_UUID, GFPS_UUID], None, bose);
    assert!(matches!(Kind::of(&d), Kind::Bose(_)));

    for uuids in [vec![SPP_UUID, GFPS_UUID], vec![soundcore, GFPS_UUID]] {
        assert_eq!(Kind::of(&device(uuids, None, None)), Kind::Gfps(GFPS_UUID));
    }
}

// provenance: observed, a real WH-1000XM4C gives this name and modalias and offers protocol v2
// (BudsLink issue 158, duckysilicon/BudsLink 61fb995). Two sources have some of its settings since
// 2026-12-25 (dc-protocol `sony::v2::opened_tests`); before, it was only read.
#[test]
fn xm4c_is_its_own_model() {
    let xm4c = device(
        vec![SONY_V2_UUID],
        Some("WH-1000XM4C"),
        Some("usb:v054Cp1020d0112"),
    );
    let kind = Kind::of(&xm4c);
    assert!(matches!(kind, Kind::SonyV2 { .. }), "{kind:?}");
    let s = kind.snapshot(dc_core::DeviceId::from_bytes([1; 16]), None, None);
    assert_eq!(s.model, Some("WH-1000XM4C"));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.listening_modes, []);
}
