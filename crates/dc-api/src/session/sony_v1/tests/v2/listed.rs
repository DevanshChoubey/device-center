//! The equalizer and DSEE go by the device's own function list: a ten-band model must list an equalizer it
//! can use, and a model whose changes were opened on two sources ([`SonyCaps::by_list`]) lists both.
//!
//! [`SonyCaps::by_list`]: dc_protocol::model::SonyCaps

// provenance: derived-doc, the ids 50 PRESET_EQ, 51 EBB, 57 PRESET_EQ_AND_ERRORCODE, E2 UPSCALING_AUTO_OFF:
// mos9527 `ProtocolV2.hpp` (5e02de2); which of them a list holds is synthetic.

use dc_protocol::sony::v1::Message;
use dc_protocol::sony::v2::{NO_DSEE, NO_EQUALIZER};

use super::firmware::session;
use super::*;
use crate::session::sony_v1::{Protocol, Session};

const TEN_BANDS: Setting = Setting::TenBandEqBands([0; 10]);

fn listing(name: &str, ids: &[u8]) -> (Session, DeviceSnapshot) {
    let (mut session, watch) = session(model(name));
    session.apply(Message::SupportFunctions(ids.to_vec()));
    let snapshot = watch.borrow().clone();
    (session, snapshot)
}

fn refused(session: &Session, setting: Setting, reason: &str) -> bool {
    matches!(session.prepare(setting), Err(ApiError::NotSupported { reason: r }) if r == reason)
}

#[test]
fn a_ten_band_equalizer_the_list_does_not_name_is_not_offered() {
    for name in ["WH-1000XM6", "WF-1000XM6", "WH-1000XM4C"] {
        // None at all, and a type no ten-band model is known to use.
        for ids in [&[0x28, 0x29, 0x22, 0x25][..], &[0x28, 0x29, 0x22, 0x51]] {
            let (session, s) = listing(name, ids);
            assert_eq!(
                s.ten_band_equalizer,
                Some(unsupported(NO_EQUALIZER)),
                "{name} {ids:02x?}"
            );
            assert!(refused(&session, TEN_BANDS, NO_EQUALIZER), "{name}");
            let preset = Setting::TenBandEqPreset(TenBandPreset::Heavy);
            assert!(refused(&session, preset, NO_EQUALIZER), "{name}");
            assert!(!session.ten_bands_on(), "never asked for: {name}");
        }
        for id in [0x50, 0x57] {
            let (session, s) = listing(name, &[0x28, id]);
            assert!(matches!(s.ten_band_equalizer, Some(Reading::Error(_))));
            assert!(session.ten_bands_on(), "asked for: {name}");
            assert!(session.prepare(TEN_BANDS).is_ok(), "{name}");
        }
    }
}

#[test]
fn a_model_that_goes_by_its_list_has_no_equalizer_or_dsee_it_does_not_name() {
    for name in ["WH-1000XM4C", "WH-CH520"] {
        let (session, s) = listing(name, &[0x28, 0x57, 0x50]);
        assert_eq!(s.dsee, unsupported(NO_DSEE), "{name}");
        assert!(refused(&session, Setting::Dsee(true), NO_DSEE), "{name}");
        let (session, s) = listing(name, &[0x28, 0xE2]);
        assert!(matches!(s.dsee, Reading::Error(_)), "{name}");
        assert!(session.prepare(Setting::Dsee(true)).is_ok(), "{name}");
    }
    let (session, s) = listing("WH-CH520", &[0x28, 0xE2]);
    assert_eq!(s.equalizer, unsupported(NO_EQUALIZER));
    assert!(!session.equalizer_on());
    let preset = Setting::EqPreset(crate::EqPreset::Bright);
    assert!(refused(&session, preset, NO_EQUALIZER));
    // Noise control and power off of the WH-1000XM4C already went by the list.
    let (session, s) = listing("WH-1000XM4C", &[0x28]);
    assert!(s.listening_modes.is_empty());
    assert!(matches!(s.auto_power_off, Reading::Unsupported { .. }));
    let off = Setting::AutoPowerOff(crate::AutoPowerOff::Off);
    assert!(session.prepare(off).is_err());
    // Before any list, nothing is sent.
    let (session, _watch) = self::session(model("WH-1000XM4C"));
    for setting in [Setting::Dsee(true), TEN_BANDS] {
        assert!(matches!(
            session.prepare(setting),
            Err(ApiError::StateUnknown { .. })
        ));
    }
}

/// What a list ruled out is forgotten on a new link.
#[test]
fn a_new_link_forgets_what_the_last_list_ruled_out() {
    let (mut session, watch) = session(model("WH-1000XM4C"));
    session.apply(Message::SupportFunctions(vec![0x28]));
    assert_eq!(watch.borrow().dsee, unsupported(NO_DSEE));
    session.protocol = Protocol::V2 { context: None };
    session.start();
    let s = watch.borrow().clone();
    assert_eq!(s.dsee, Reading::Error(ReadError::NotReadYet));
    assert_eq!(
        s.ten_band_equalizer,
        Some(Reading::Error(ReadError::NotReadYet))
    );
}
