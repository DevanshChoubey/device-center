//! What the session shows of headphones: one part, and only what their row reads.

use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::SoundcoreAutoPowerOff;
use dc_protocol::soundcore::models::{Body, StateLayout};

use super::rows::{applied_body, low_battery, read_session, row, unsupported};
use super::*;
use crate::soundcore::{class, parts};

// our rule A1: headphones have one battery and one firmware version. The case and the earbud link are absent:
// not zero, and not "not reported". A charging byte with no known meaning says nothing.
#[test]
fn headphones_have_one_part() {
    let headphones = SoundcoreModel {
        body: Body::Headband,
        layout: StateLayout {
            body_len: 7,
            earbud_link: None,
            battery: 0,
            charging: Some(1),
            firmware_left: Some((2, 5)),
            firmware_right: None,
            buttons: None,
            ..row([0x39, 0x09]).layout
        },
        unported: &[],
        ..*row([0x39, 0x09])
    };
    assert_eq!(parts(&headphones), [Part::Single]);
    assert_eq!(class(&headphones), dc_core::DeviceClass::Headphones);
    assert_eq!(class(liberty()), dc_core::DeviceClass::Earbuds);
    for (byte, charging) in [(0, Some(false)), (1, Some(true)), (0xff, None)] {
        let s = applied_body(&headphones, vec![3, byte, b'0', b'1', b'.', b'2', b'3']);
        assert_eq!(
            s.battery,
            [dc_core::PartReading {
                part: Part::Single,
                reading: Reading::Value {
                    value: battery(60, charging),
                    freshness: snapshot_at(1)
                }
            }]
        );
        assert_eq!(s.firmware.value().map(String::as_str), Some("01.23"));
    }
}

// observed, second hand: the captures named here, from dc-protocol. The levels are 5 of 5, 2 of 5, and one more than the
// byte of ten (OpenSCQ30 a3062.rs:115 and d1402.rs:130 and :158, b9d2bab). Only the level and the firmware
// version of one part are shown.
#[tokio::test(start_paused = true)]
async fn headphones_are_read() {
    const Q30: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_04.33.txt");
    const Q30_LONGER: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_05.19.txt");
    const TUNE: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3029_03.50.txt");
    const Q20I: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    const ONE_PRO: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3062_03.37.txt");
    const SPACE_2: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_02.59.txt");
    const SPACE_2_OLDER: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_01.59.txt");
    let still = Some(false);
    for (code, capture, percent, charging, firmware, preset) in [
        ([0x30, 0x28], Q30, 100, still, "04.33", EqPreset::Piano),
        (
            [0x30, 0x28],
            Q30_LONGER,
            100,
            still,
            "05.19",
            EqPreset::SoundcoreSignature,
        ),
        (
            [0x30, 0x29],
            TUNE,
            100,
            still,
            "03.50",
            EqPreset::SoundcoreSignature,
        ),
        ([0x30, 0x04], Q20I, 40, still, "05.08", EqPreset::Rock),
        ([0x30, 0x62], ONE_PRO, 50, None, "03.37", EqPreset::Podcast),
        (
            [0x14, 0x02],
            SPACE_2,
            30,
            still,
            "02.59",
            EqPreset::Acoustic,
        ),
        (
            [0x14, 0x02],
            SPACE_2_OLDER,
            50,
            still,
            "01.59",
            EqPreset::SoundcoreSignature,
        ),
    ] {
        let model = row(code);
        let s = read_session(model, capture).await;
        assert_eq!(s.class, Some(dc_core::DeviceClass::Headphones));
        assert_eq!(
            s.battery,
            [dc_core::PartReading {
                part: Part::Single,
                reading: Reading::Value {
                    value: battery(percent, charging),
                    freshness: snapshot_at(140)
                }
            }],
            "{}",
            model.name
        );
        assert_eq!(s.firmware.value().map(String::as_str), Some(firmware));
        let r = s.soundcore.as_ref().unwrap();
        let shown = r.equalizer.value().map(|w| *w.shown());
        assert_eq!(shown, Some(EqState::Preset(preset)), "{}", model.name);
        assert!(unsupported(&r.hosts).is_some(), "{}", model.name);
    }
}

// observed, second hand: captures/d1402_01.59.txt, the values OpenSCQ30 d1402.rs:152-180 asserts; and a3028_04.33.txt and
// a3004_05.08.txt for what those models do not give (our rule A1: the reason, not a value).
#[tokio::test(start_paused = true)]
async fn headphones_show_what_their_row_reads() {
    let at = snapshot_at(140);
    let space_2 = include_str!("../../../../../dc-protocol/src/soundcore/captures/d1402_01.59.txt");
    let s = read_session(row([0x14, 0x02]), space_2).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(300), at)
    );
    let limit = r.volume_limit.value().unwrap();
    assert_eq!((limit.enabled, limit.db), (true, 90));
    assert_eq!(r.ldac.value(), Some(&false));
    assert_eq!(r.multipoint.value(), Some(&true));
    assert!(unsupported(low_battery(&s)).is_some());
    let q30 = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3028_04.33.txt");
    let s = read_session(row([0x30, 0x28]), q30).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(60), at)
    );
    assert_eq!(
        unsupported(&r.multipoint),
        Some("not available on Life Q30 / Q30")
    );
    let tune = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3029_03.50.txt");
    let s = read_session(row([0x30, 0x29]), tune).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        unsupported(&r.auto_power_off),
        Some("the status of this model does not say what its automatic power off is set to")
    );
    let q20i = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    let s = read_session(row([0x30, 0x04]), q20i).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(
        unsupported(&r.auto_power_off),
        Some("not available on Q20i")
    );
    assert!(r.flags.iter().all(|f| f.reading.value().is_none()));
}
