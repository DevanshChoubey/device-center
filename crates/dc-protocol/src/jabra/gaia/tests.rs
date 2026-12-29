use super::super::bands::Bands;
use super::super::frame::tests::hex;
use super::super::models::{JABRA_MODELS, model_by_name};
use super::*;

/// Five bands of 6 dB each way.
fn six() -> Bands {
    Bands::new([60, 250, 1000, 4000, 8000], [6; 5]).unwrap()
}

/// Every request that can be built for these earbuds.
fn every() -> Vec<Request> {
    let mut all = vec![
        Request::Features,
        Request::Battery,
        Request::Level,
        Request::HighestLevel,
        Request::HighestGains,
        Request::Equalizer,
        Request::SetGains(six(), [0; 5]),
    ];
    all.extend((0..=u8::MAX).map(Request::Reports));
    all.extend((0..=LEVELS).filter_map(|l| HearThroughLevel::new(l).map(Request::SetLevel)));
    for switch in Switch::ALL {
        all.push(Request::Switch(switch));
        all.extend([true, false].map(|on| Request::SetSwitch(switch, on)));
    }
    for extra in Extra::ALL {
        all.push(Request::Extra(extra));
        all.extend((0..=u8::MAX).map(|place| Request::SetExtra {
            extra,
            place,
            kept: None,
        }));
    }
    all
}

fn frame(feature: u8, kind: u16, operation: u8, payload: &[u8]) -> Frame {
    Frame {
        vendor: VENDOR,
        command: packed(feature, kind, operation),
        payload: payload.to_vec(),
    }
}

fn reply(request: Request, payload: &[u8]) -> Answer {
    let (feature, operation, _) = parts(request).unwrap();
    let vendor = vendor(request);
    let frame = Frame {
        vendor,
        ..frame(feature, REPLY, operation, payload)
    };
    answer(request, &frame)
}

const fn set(extra: Extra, place: u8) -> Request {
    Request::SetExtra {
        extra,
        place,
        kept: None,
    }
}

// provenance: derived-doc, PairFree 67877f47 docs/jabra/VIRTUAL_TESTING.md L41-L48 (the first question, a noise mode, the music) and
// docs/jabra/PROTOCOL.md L139-L153, the numbers put together by hand: feature << 9 | operation.
#[test]
fn requests_byte_for_byte() {
    for (request, bytes) in [
        (Request::Features, "ff 03 00 00 00 67 02 01"),
        (Request::Reports(10), "ff 03 00 01 00 67 04 01 0a"),
        (Request::Battery, "ff 03 00 00 00 67 0a 01"),
        (Request::Extra(Extra::NoiseModes), "ff 03 00 00 00 67 14 04"),
        (set(Extra::NoiseModes, 2), "ff 03 00 01 00 67 14 05 02"),
        (set(Extra::NoiseModes, 0), "ff 03 00 01 00 67 14 05 00"),
        (
            set(Extra::ButtonModes, 0),
            "ff 03 00 03 00 67 14 07 02 01 00",
        ),
        (set(Extra::ButtonModes, 2), "ff 03 00 02 00 67 14 07 02 01"),
        (Request::Level, "ff 03 00 01 00 67 08 03 00"),
        (
            Request::SetLevel(HearThroughLevel::LEAST),
            "ff 03 00 01 00 67 08 04 04",
        ),
        (
            set(Extra::HearThroughMusic, 0),
            "ff 03 00 01 00 67 08 06 01",
        ),
        (
            set(Extra::HearThroughAlone, 0),
            "ff 03 00 01 00 67 08 02 02",
        ),
        (set(Extra::OwnVoice, 1), "ff 03 00 01 00 67 06 02 01"),
        (
            Request::SetSwitch(Switch::InEarDetection, false),
            "ff 03 00 01 00 67 20 02 02",
        ),
        (
            Request::SetSwitch(Switch::AutoPause, true),
            "ff 03 00 01 00 67 20 08 01",
        ),
        (set(Extra::MuteByTakingOut, 1), "ff 03 00 01 00 67 20 06 01"),
    ] {
        assert_eq!(encode(request), Ok(hex(bytes)), "{request:?}");
    }
}

// Rule H1, typed out: a change to the list cannot move with the test. Features 9, 12 and 13, a change of the highest gains (7, 1), the levels of the own voice (3, 3) and the
// reminder (16, 10) are on no list.
#[test]
fn nothing_else_can_be_built() {
    let mut built: Vec<(u8, u8)> = every()
        .into_iter()
        .filter(|r| encode(*r).is_ok())
        .filter_map(|r| parts(r).map(|(feature, operation, _)| (feature, operation)))
        .collect();
    built.sort_unstable();
    built.dedup();
    let mut want = vec![(1, 1), (2, 1), (3, 1), (3, 2), (5, 1)];
    want.extend((1..=7).map(|operation| (4, operation)));
    want.extend((4..=7).map(|operation| (10, operation)));
    want.extend((1..=8).map(|operation| (16, operation)));
    // How far the bands go; and Qualcomm's part, the bands and their gains.
    want.extend([(7, 2), (5, 5), (5, 6)]);
    want.sort_unstable();
    assert_eq!(built, want);
    let mut listed: Vec<_> = SENT.iter().map(|s| (s.feature, s.operation)).collect();
    listed.sort_unstable();
    assert_eq!(listed, want);
    // What only the other models know.
    for request in [
        Request::ProductId,
        Request::Firmware,
        Request::Subscribe,
        Request::Mode,
        Request::SetCurve([0; 5]),
        Request::EqualizerOn,
        Request::Switch(Switch::ReduceWind),
        Request::Extra(Extra::MuteReminder),
        set(Extra::NoiseModes, 3),
        Request::Reports(13),
    ] {
        assert!(encode(request).is_err(), "{request:?}");
    }
}

// Rule H2.
#[test]
fn every_command_names_the_app_and_the_place() {
    for request in every() {
        if encode(request).is_ok() {
            let (id, basis) = rests_on(request).unwrap();
            assert_eq!(basis.lacks(id), None, "{request:?}");
            assert!(matches!(basis, Basis::Official { .. }));
        }
    }
    let models: Vec<_> = JABRA_MODELS.iter().filter(|m| m.is_gaia()).collect();
    assert_eq!(models.len(), 7);
    for model in models {
        for extra in model.extras() {
            assert!(encode(Request::Extra(*extra)).is_ok(), "{extra:?}");
            assert_eq!(extra.places(), {
                let places = (0..=u8::MAX).filter(|p| encode(set(*extra, *p)).is_ok());
                u8::try_from(places.count()).unwrap()
            });
        }
        for switch in model.switches() {
            assert!(encode(Request::Switch(*switch)).is_ok(), "{switch:?}");
        }
    }
}

// provenance: derived-doc, PairFree 67877f47 docs/jabra/PROTOCOL.md L147-L153 and L222-L226: the values; 0 is "not supported".
#[test]
fn answers_say_what_the_source_says() {
    let extra = |extra, place| {
        Answer::Value(Value::Extra {
            extra,
            place,
            last: None,
        })
    };
    // more to come: no; the battery, the noise modes, in-ear detection, each with its version
    assert_eq!(
        reply(Request::Features, &[0, 5, 1, 10, 1, 16, 2]),
        Answer::Value(Value::Features(vec![5, 10, 16]))
    );
    let battery = |case| {
        Answer::Value(Value::Battery(Battery {
            holder: 80,
            other: Some(70),
            case,
        }))
    };
    assert_eq!(reply(Request::Battery, &[80, 70, 50]), battery(Some(50)));
    assert_eq!(reply(Request::Battery, &[80, 70]), battery(None));
    assert_eq!(reply(Request::Battery, &[80, 70, 0xFF]), battery(None));
    let modes = Request::Extra(Extra::NoiseModes);
    assert_eq!(reply(modes, &[0]), extra(Extra::NoiseModes, Ok(0)));
    assert_eq!(reply(modes, &[2]), extra(Extra::NoiseModes, Ok(2)));
    assert_eq!(
        reply(modes, &[3]),
        extra(Extra::NoiseModes, Err(Unknown::Value(3)))
    );
    // the order does not matter
    let button = Request::Extra(Extra::ButtonModes);
    assert_eq!(reply(button, &[0, 1, 2]), extra(Extra::ButtonModes, Ok(0)));
    assert_eq!(reply(button, &[1, 2]), extra(Extra::ButtonModes, Ok(2)));
    assert_eq!(
        reply(button, &[0, 1]),
        extra(Extra::ButtonModes, Err(Unknown::Length(2)))
    );
    let voice = Request::Extra(Extra::OwnVoice);
    assert_eq!(reply(voice, &[1]), extra(Extra::OwnVoice, Ok(1)));
    assert_eq!(reply(voice, &[2]), extra(Extra::OwnVoice, Ok(0)));
    assert_eq!(reply(voice, &[0]), Answer::Value(Value::Missing));
    let pause = Request::Switch(Switch::AutoPause);
    let paused = |on| Answer::Value(Value::Switch(Switch::AutoPause, on));
    assert_eq!(reply(pause, &[1]), paused(Ok(true)));
    assert_eq!(reply(pause, &[2]), paused(Ok(false)));
    assert_eq!(reply(pause, &[3]), paused(Err(3)));
    assert_eq!(reply(pause, &[0]), Answer::Value(Value::Missing));
    let level = |l| Answer::Value(Value::Level(l));
    let most = HearThroughLevel::new(4).unwrap();
    assert_eq!(reply(Request::Level, &[0]), level(Ok(most)));
    assert_eq!(
        reply(Request::Level, &[4]),
        level(Ok(HearThroughLevel::LEAST))
    );
    assert_eq!(reply(Request::Level, &[5]), level(Err(5)));
}

#[test]
fn a_reply_answers_its_own_question_only() {
    let modes = Request::Extra(Extra::NoiseModes);
    for other in [
        frame(SOUND_MODES, REPLY, 6, &[1]),
        frame(SOUND_MODES, REPORT, 1, &[1]),
        frame(HEAR_THROUGH, REPLY, 4, &[1]),
        Frame {
            vendor: 0x001D,
            ..frame(SOUND_MODES, REPLY, 4, &[1])
        },
    ] {
        assert_eq!(answer(modes, &other), Answer::Unrelated, "{other:?}");
    }
    assert_eq!(
        answer(modes, &frame(SOUND_MODES, REFUSED, 4, &[5])),
        Answer::Refused(5)
    );
    assert_eq!(reply(set(Extra::NoiseModes, 1), &[]), Answer::Acknowledged);
    assert_eq!(report(&frame(SOUND_MODES, REPORT, 1, &[2])), Some(10));
    assert_eq!(report(&frame(SOUND_MODES, REPLY, 1, &[2])), None);
    assert_eq!(report(&frame(13, REPORT, 1, &[2])), None);
}

#[test]
fn broken_answers_have_no_value() {
    for (request, payload) in [
        (Request::Features, &[][..]),
        (Request::Features, &[0, 5]),
        (Request::Battery, &[80]),
        (Request::Battery, &[80, 70, 60, 50]),
        (Request::Level, &[]),
        (Request::HighestLevel, &[1, 2]),
        (Request::Switch(Switch::AutoPause), &[]),
    ] {
        assert_eq!(
            reply(request, payload),
            Answer::Value(Value::Malformed(payload.len())),
            "{request:?}"
        );
    }
}

#[test]
fn the_name_is_not_enough() {
    use crate::model::SPP_UUID;
    let elite_5 = model_by_name("Jabra Elite 5").unwrap();
    let elite_8 = model_by_name("Jabra Elite 8 Active").unwrap();
    let service = super::super::models::service;
    assert_eq!(service(elite_5, &[SPP_UUID, GAIA_UUID]), Some(GAIA_UUID));
    assert_eq!(service(elite_5, &[SPP_UUID]), Some(SPP_UUID));
    assert_eq!(service(elite_5, &[]), None);
    assert_eq!(service(elite_8, &[SPP_UUID, GAIA_UUID]), Some(SPP_UUID));
    assert_eq!(service(elite_8, &[GAIA_UUID]), None);
}

// provenance: derived-doc, PairFree 67877f47 docs/jabra/PROTOCOL.md L155-L159 and L224-L226, and JabraGaiaSessionTest.kt L100-L117: the first and
// the last band, seven bytes a band (hertz, width times 4096, filter, gain in sixtieths), and "Bass boost" of 6 dB as 00d8 ff8a.
#[test]
fn the_equalizer_byte_for_byte() {
    use super::super::messages::EqPreset;
    let bass = Request::SetGains(six(), six().preset(EqPreset::BassBoost));
    for (request, bytes) in [
        (Request::HighestGains, "ff 03 00 00 00 67 0e 02"),
        (Request::Equalizer, "ff 03 00 02 00 1d 0a 05 00 04"),
        (
            bass,
            "ff 03 00 0c 00 1d 0a 06 00 04 00 d8 ff 8a 00 00 00 00 00 00",
        ),
    ] {
        assert_eq!(encode(request), Ok(hex(bytes)), "{request:?}");
    }
    let mut bands = vec![0, 4];
    for (hertz, gain) in [
        (60_u16, 216_i16),
        (250, -118),
        (1000, 0),
        (4000, 0),
        (8000, 0),
    ] {
        bands.extend(hertz.to_be_bytes());
        bands.extend([0x10, 0x00, 13]);
        bands.extend(gain.to_be_bytes());
    }
    assert_eq!(
        reply(Request::Equalizer, &bands),
        Answer::Value(Value::Gains(six().hertz(), [216, -118, 0, 0, 0]))
    );
    assert_eq!(
        reply(Request::HighestGains, &[0, 4, 6, 6, 5, 6, 7]),
        Answer::Value(Value::HighestGains([6, 6, 5, 6, 7]))
    );
    assert_eq!(reply(bass, &[]), Answer::Acknowledged);
    // The same number of Jabra's own vendor is something else.
    let own = frame(MUSIC, REPLY, 5, &bands);
    assert_eq!(answer(Request::Equalizer, &own), Answer::Unrelated);
}

// Rules H1 and the owner's: never beyond what the earbuds say.
#[test]
fn no_gain_beyond_the_reported_limit_is_built() {
    let uneven = Bands::new(six().hertz(), [6, 5, 4, 3, 12]).unwrap();
    for (band, limit) in uneven.limits().into_iter().enumerate() {
        for (gain, fits) in [
            (limit, true),
            (-limit, true),
            (limit + 1, false),
            (-limit - 1, false),
            (i16::MAX, false),
            (i16::MIN, false),
        ] {
            let mut gains = [0; 5];
            gains[band] = gain;
            let built = encode(Request::SetGains(uneven, gains));
            assert_eq!(built.is_ok(), fits, "{band} {gain}");
        }
    }
}

#[test]
fn another_number_of_bands_is_an_equalizer_we_do_not_know() {
    let other = Answer::Value(Value::OtherCurve);
    for payload in [
        &[0, 9, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6][..],
        &[1, 5, 6, 6, 6, 6, 6],
        &[0, 4, 6],
    ] {
        assert_eq!(reply(Request::HighestGains, payload), other, "{payload:?}");
    }
    for payload in [&[0, 2][..], &[0, 4, 1, 2, 3], &[0, 4]] {
        assert_eq!(reply(Request::Equalizer, payload), other, "{payload:?}");
    }
    for request in [Request::HighestGains, Request::Equalizer] {
        assert_eq!(reply(request, &[]), Answer::Value(Value::Malformed(0)));
    }
}
