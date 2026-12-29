//! provenance: every frame and payload is derived-doc, read 2026-12-21. `K`:
//! Kindleshard/unofficial-jabra-elite-8-active cb19218 (a real Elite 8 Active, firmware 4.6.0),
//! `android/app/src/test/java/io/github/kindleshard/elite8active/gnp/{GnpTest,LevelsTest}.kt` and
//! `jabra-protocol-notes.md`. `J`: pLum0/JabraLibre 0abedd6 `README.md` (a real Elite 10 and Elite
//! Active 75t). `E`: undone37/EarCtl 8ea6751 `src/jabra.rs` tests (a real Elite 10). `P`:
//! Omega-Destroyer/PairFree 0ebba78 `data/jabra/reports/` (an Elite Active 75t and an Elite 7
//! Active of users). Where a source gives only the payload, the header is built around it here.

use super::super::frame::tests::{hex, one};
use super::*;

/// A reply with sequence number 1 around a payload.
fn reply(command: u8, payload: &str) -> Frame {
    Frame {
        kind: Kind::Reply,
        sequence: 1,
        command,
        payload: hex(payload),
    }
}

fn read(request: Request, command: u8, payload: &str) -> Value {
    match answer(request, &reply(command, payload)) {
        Answer::Value(value) => value,
        other @ (Answer::Acknowledged | Answer::Refused(_) | Answer::Unrelated) => {
            panic!("{payload}: {other:?}")
        }
    }
}

// K GnpTest `buildsCapturedRequests`, `buildsCapturedEqWrite`; E L237-L244; J kt:263
#[test]
fn captured_requests_are_built_byte_for_byte() {
    for (request, sequence, frame) in [
        (Request::Firmware, 0x03, "04 09 03 46 02 03"),
        (Request::Mode, 0x6F, "04 09 6f 47 13 be 01"),
        (
            Request::SetMode(NoiseMode::HearThrough),
            0x6C,
            "04 09 6c 88 13 be 01 02",
        ),
        (
            Request::SetMode(NoiseMode::Anc),
            0,
            "04 09 00 88 13 be 01 04",
        ),
        (Request::Battery, 0, "04 09 00 46 12 02"),
        (Request::Subscribe, 1, "04 09 01 8a 0d 4c 00 00 02 96"),
        (
            Request::SetEqualizer(EqPreset::BassBoost),
            0x48,
            "04 09 48 a8 13 7d 05 00 00 00 00 b4 01 0e 06 c2 02 ee ff 8a 06 76 0b b8 00 00 06 29 \
             2e e0 00 00 06 3d 59 10 00 00 08 28",
        ),
    ] {
        assert_eq!(request.encode(sequence), Ok(hex(frame)), "{request:?}");
    }
}

// K notes L113, L123-L124, GnpTest `parsesReplyHeader`; E L246-L254
#[test]
fn identity_and_acknowledgements() {
    let firmware = one("09 04 03 cc 02 03 05 34 2e 36 2e 30");
    assert_eq!(
        answer(Request::Firmware, &firmware),
        Answer::Value(Value::Firmware("4.6.0".to_owned()))
    );
    assert_eq!(
        read(Request::ProductId, 0x02, "11 47 2e"),
        Value::ProductId(11847)
    );
    let taken = one("09 04 6c ca ff 04 09 6c 88 13");
    let change = Request::SetMode(NoiseMode::HearThrough);
    assert_eq!(answer(change, &taken), Answer::Acknowledged);
    // The head of another request, a question, or another sequence number is no acknowledgement.
    assert_eq!(answer(Request::Mode, &taken), Answer::Unrelated);
    assert_eq!(answer(Request::EqualizerOn, &taken), Answer::Unrelated);
    // An answer about something else is not the version.
    assert_eq!(answer(Request::ProductId, &firmware), Answer::Unrelated);
}

// K notes L115 and L171 (codes FA and FD); the frame around them follows J README L95-L98
#[test]
fn a_refusal_carries_its_code() {
    let refused = one("09 04 01 cb fe fa 04 09 01 47 13");
    assert_eq!(answer(Request::Level, &refused), Answer::Refused(0xFA));
    let write = Request::SetMode(NoiseMode::Off);
    assert_eq!(answer(write, &refused), Answer::Refused(0xFA));
}

// K GnpTest `parsesBattery`; E L275-L286; J README L109-L120; P 9420 and 9447 reports
#[test]
fn battery_layouts_of_four_models() {
    for (payload, holder, other, case) in [
        (
            "02 80 50 00 00 02 15 00 5a 05 00 55",
            80,
            Some(85),
            Some(90),
        ),
        (
            "02 80 1e 00 00 02 15 00 5a 05 00 14",
            30,
            Some(20),
            Some(90),
        ),
        (
            "02 80 5a 00 00 02 15 00 50 05 00 55",
            90,
            Some(85),
            Some(80),
        ),
        ("02 94 29 0e bf 01 15 00 64", 41, None, Some(100)),
        ("02 a4 64 0f ba 01 15 00 64", 100, None, Some(100)),
        (
            "02 a4 53 0f 8e 02 15 00 57 05 00 64",
            83,
            Some(100),
            Some(87),
        ),
    ] {
        let want = Battery {
            holder,
            other,
            case,
        };
        assert_eq!(
            read(Request::Battery, 0x12, payload),
            Value::Battery(want),
            "{payload}"
        );
    }
    // ours: a count that does not fit, a cut unit, the same unit twice, both earbuds as "other"
    for payload in [
        "02 80 50 00 00 02 15 00 5a",
        "02 80 50 00 00 01 15 00",
        "02 80 50 00 00 02 15 00 5a 15 00 5b",
        "02 80 50 00 00 02 04 00 5a 05 00 5b",
        "02 80 50 00",
    ] {
        assert!(
            matches!(read(Request::Battery, 0x12, payload), Value::Malformed(_)),
            "{payload}"
        );
    }
}

// K notes L132; J README L102; the unknown byte (calibration) is from PairFree's PROTOCOL.md L67
#[test]
fn noise_modes_and_levels() {
    for (payload, mode) in [
        ("be 01", Ok(NoiseMode::Off)),
        ("be 02", Ok(NoiseMode::HearThrough)),
        ("be 04", Ok(NoiseMode::Anc)),
        ("be 80", Err(0x80)),
    ] {
        assert_eq!(read(Request::Mode, 0x13, payload), Value::Mode(mode));
    }
    // K LevelsTest `hearThroughLevelIsStoredReversed`: 0 is the most
    let level = |l| Ok(HearThroughLevel::new(l).unwrap());
    for (payload, want) in [("be 00", level(4)), ("be 04", level(0)), ("be 05", Err(5))] {
        assert_eq!(read(Request::Level, 0x13, payload), Value::Level(want));
    }
    assert_eq!(
        Request::SetLevel(HearThroughLevel::new(3).unwrap()).encode(1),
        Ok(hex("04 09 01 88 13 be 02 01"))
    );
    assert_eq!(HearThroughLevel::new(5), None);
}

// K GnpTest `parsesEqReadBackAndMatchesPreset`; P 9420 and 9447 reports; E L257-L262 (the curve
// has 180 in its second band there: EarCtl's own gain)
#[test]
fn equalizer_curves_of_four_models() {
    for (payload, want) in [
        (
            "7d 05 00 00 1e 00 b4 01 0e 06 c2 18 02 ee ff 8a 06 76 18 0b b8 00 00 06 29 18 2e e0 \
             00 00 06 3d 28 59 10 00 00 08 28",
            Equalizer::Preset(EqPreset::BassBoost),
        ),
        (
            "7d 05 00 00 1e 00 b4 00 b4 06 c2 18 02 ee 00 00 06 76 18 0b b8 ff 8a 06 29 18 2e e0 \
             ff c3 06 3d 28 59 10 00 b4 08 28",
            Equalizer::Preset(EqPreset::Energize),
        ),
        (
            "7d 05 00 00 1e 00 b4 00 08 06 c2 18 02 ee 01 0a 06 76 18 0b b8 ff 8a 06 29 18 2e e0 \
             00 64 06 3d 28 59 10 ff f5 08 28",
            Equalizer::Custom([8, 266, -118, 100, -11]),
        ),
        (
            "7d 05 00 00 1e 00 b4 00 00 06 c2 18 02 ee 00 b4 06 76 18 0b b8 00 00 06 29 18 2e e0 \
             00 00 06 3d 28 59 10 00 00 08 28",
            Equalizer::Custom([0, 180, 0, 0, 0]),
        ),
    ] {
        assert_eq!(
            read(Request::Equalizer, 0x13, payload),
            Value::Equalizer(want)
        );
    }
    // ours: another centre in the first band, and an overall gain, are curves this app does not write; a cut one is none
    for payload in [
        "7d 05 00 00 1e 00 b5 00 00 06 c2 18 02 ee 00 b4 06 76 18 0b b8 00 00 06 29 18 2e e0 00 \
         00 06 3d 28 59 10 00 00 08 28",
        "7d 05 00 01 1e 00 b4 00 00 06 c2 18 02 ee 00 b4 06 76 18 0b b8 00 00 06 29 18 2e e0 00 \
         00 06 3d 28 59 10 00 00 08 28",
        "7d 01 00 00 1e 00 b4 00 00 06 c2",
    ] {
        assert_eq!(read(Request::Equalizer, 0x13, payload), Value::OtherCurve);
    }
    for payload in ["7d 05 00 00 1e 00 b4 00 00 06 c2", "7d 00 00 00"] {
        assert!(matches!(
            read(Request::Equalizer, 0x13, payload),
            Value::Malformed(_)
        ));
    }
}

// Two sources: K notes L188-L197 (seen in captures of the vendor's app), and P
// `docs/jabra/PROTOCOL.md` L99-L108 (each percentage of the band's highest gain, cut towards zero)
#[test]
fn preset_gains_are_the_percentages_of_the_vendors_app() {
    let percentages: [[i32; 5]; 6] = [
        [0, 0, 0, 0, 0],
        [60, -33, 0, 0, 0],
        [0, 33, 0, -33, 0],
        [-60, 0, 0, 17, -20],
        [-20, -33, 0, 33, 40],
        [40, 0, -33, -17, 30],
    ];
    for (preset, wanted) in EqPreset::ALL.into_iter().zip(percentages) {
        for (i, (max, _, _)) in BANDS.into_iter().enumerate() {
            // quarter decibels to sixtieths: times 15
            let gain = i32::from(max) * 15 * wanted[i] / 100;
            assert_eq!(i32::from(preset.gains()[i]), gain, "{preset:?} band {i}");
        }
    }
}

// K notes L235-L242 and GnpTest `parsesLinkAndMapsBatteryBySide`; E L246-L254; K notes L253
#[test]
fn events_say_what_changed() {
    let link = |together, holder| Some(Event::Link(EarbudLink { together, holder }));
    for (frame, want) in [
        ("09 04 00 09 0d 4c 07 01 00", link(true, Side::Left)),
        ("09 04 00 09 0d 4c 07 01 01", link(true, Side::Right)),
        ("09 04 00 09 0d 4c 07 00 01", link(false, Side::Right)),
        ("09 04 00 09 0d 4c 07 02 01", None),
        ("09 04 00 09 0d 4c 09 01 01", Some(Event::ModeChanged)),
        ("09 04 00 08 0d 4c 04 ef", Some(Event::SettingChanged(0xEF))),
    ] {
        assert_eq!(event(&one(frame)), want, "{frame}");
    }
    let battery = one("09 04 00 11 12 02 80 4b 00 00 02 15 00 5a 05 00 64");
    assert_eq!(
        event(&battery),
        Some(Event::Battery(Battery {
            holder: 75,
            other: Some(100),
            case: Some(90)
        }))
    );
    // An event is never an answer, and an answer never an event.
    assert_eq!(answer(Request::Battery, &battery), Answer::Unrelated);
    assert_eq!(event(&one("09 04 03 cc 02 03 05 34 2e 36 2e 30")), None);
}

// ours: a version with other characters is not shown
#[test]
fn a_strange_version_is_malformed() {
    assert_eq!(
        read(Request::Firmware, 0x02, "03 01 41"),
        Value::Malformed(2)
    );
    assert_eq!(
        read(Request::Firmware, 0x02, "03 05 34"),
        Value::Malformed(2)
    );
    assert_eq!(read(Request::Firmware, 0x02, "03 00"), Value::Malformed(1));
}

// K notes L255-L264 (wind: the slot is in the question and the answer), L266-L277 (in-ear detection: no slot) and L339-L346 (the pause: `00 VV`, asked without a
// slot). P docs/jabra/SETTINGS.md L56 and L81 have the same bytes in the form of this model, and L209 the wind in that of its successor.
#[test]
fn the_on_off_settings() {
    for (switch, question) in [
        (Switch::InEarDetection, "04 09 01 46 13 92"),
        (Switch::AutoPause, "04 09 01 46 13 8e"),
        (Switch::ReduceWind, "04 09 01 47 13 ef 00"),
    ] {
        assert_eq!(Request::Switch(switch).encode(1), Ok(hex(question)));
    }
    let change = |switch, on| Request::SetSwitch(switch, on).encode(1);
    assert_eq!(
        change(Switch::AutoPause, true),
        Ok(hex("04 09 01 88 13 8e 00 01"))
    );
    assert_eq!(
        change(Switch::AutoPause, false),
        Ok(hex("04 09 01 88 13 8e 00 00"))
    );
    // provenance: observed, Kindleshard's notes L255-L280 (cb19218): what the maker's app wrote to a real Elite 8 Active
    for (switch, on, bytes) in [
        (Switch::InEarDetection, true, "04 09 01 87 13 92 01"),
        (Switch::InEarDetection, false, "04 09 01 87 13 92 00"),
        (Switch::ReduceWind, true, "04 09 01 88 13 ef 00 01"),
        (Switch::ReduceWind, false, "04 09 01 88 13 ef 00 00"),
    ] {
        assert_eq!(change(switch, on), Ok(hex(bytes)));
    }
    let ask = |switch, payload| read(Request::Switch(switch), 0x13, payload);
    assert_eq!(
        ask(Switch::InEarDetection, "92 01"),
        Value::Switch(Switch::InEarDetection, Ok(true))
    );
    assert_eq!(
        ask(Switch::AutoPause, "8e 00 00"),
        Value::Switch(Switch::AutoPause, Ok(false))
    );
    assert_eq!(
        ask(Switch::ReduceWind, "ef 00 01"),
        Value::Switch(Switch::ReduceWind, Ok(true))
    );
    assert_eq!(
        ask(Switch::ReduceWind, "ef 00 02"),
        Value::Switch(Switch::ReduceWind, Err(2))
    );
    // another layout is no value
    assert_eq!(ask(Switch::InEarDetection, "92 00 01"), Value::Malformed(2));
    assert_eq!(ask(Switch::AutoPause, "8e 01"), Value::Malformed(1));
    assert_eq!(ask(Switch::AutoPause, "8e 01 01"), Value::Malformed(2));
}
