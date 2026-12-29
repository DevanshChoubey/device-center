use super::super::messages::Level;
use super::super::models::Feature;
use super::*;

fn of(name: &str) -> &'static SennheiserModel {
    model(name).unwrap()
}

fn hex(text: &str) -> Vec<u8> {
    let digits = text.as_bytes().chunks(2);
    digits
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// The body of what goes out, read back from the packet.
fn sent(name: &str, request: Request) -> Option<Vec<u8>> {
    let bytes = encode(of(name), request).ok()?;
    let mut bodies = Decoder::new().push(&bytes);
    assert_eq!(bodies.len(), 1);
    bodies.pop()
}

// provenance: derived-doc, PairFree 67877f47 NautilusTest.kt L31-L38: the maker's own check function gave these four packets.
#[test]
fn packets_byte_for_byte() {
    for (name, request, packet) in [
        (
            "MOMENTUM 3",
            Request::Pick(Pick::NoisePlace),
            "ebfe0100010000000400690017000900",
        ),
        // outdoors
        (
            "MOMENTUM 3",
            Request::SetPick(Pick::NoisePlace, 2),
            "ebfe01000100000006006100170008000300",
        ),
        (
            "PXC 550",
            Request::Switch(Switch::SmartPause),
            "ebfe01000100000008004e000800ef0001000200",
        ),
        (
            "MOMENTUM 3",
            Request::Battery,
            "ebfe0100010000000400a50012000300",
        ),
    ] {
        let mut want = vec![0x2A];
        want.extend(hex(packet));
        want.push(0x2A);
        assert_eq!(encode(of(name), request), Ok(want), "{request:?}");
    }
    assert_eq!(
        Uuid128::parse("1ddce62a-ecb1-4455-8153-0743c87aec9f"),
        Some(NAUTILUS_UUID)
    );
}

// The same L93-L100, L139-L140, L144-L164 and nautilus.json: numbers and values, typed out.
#[test]
fn changes_have_the_numbers_of_the_product_files() {
    let set = |pick, place| Request::SetPick(pick, place);
    for (name, request, body) in [
        ("MOMENTUM 3", set(Pick::NoisePlace, 3), "170008000400"),
        ("MOMENTUM 3", set(Pick::Language, 5), "070002000500"),
        (
            "MOMENTUM 3",
            Request::SetPrompts(Prompts::Voice),
            "0700010001",
        ),
        (
            "MOMENTUM 3",
            Request::SetPrompts(Prompts::Tones),
            "0700010002",
        ),
        (
            "MOMENTUM 3",
            Request::SetSwitch(Switch::SmartPause, false),
            "0800ef0001000000",
        ),
        ("PXC 550", set(Pick::NoiseMode, 1), "170003000100"),
        ("PXC 550", Request::Battery, "12000100"),
        ("PXC 550-II", set(Pick::Sound, 4), "0a0007000400"),
        ("PXC 550-II", set(Pick::CallEnhancement, 1), "0a0003000100"),
        ("PXC 550-II", Request::Pick(Pick::Boost), "0a00ff0008000400"),
        ("PXC 550-II", set(Pick::Boost, 3), "0a00ff00070004000300"),
        ("PXC 550-II", set(Pick::Distance, 1), "0a00ff00010004000100"),
        ("PXC 550-II", set(Pick::Reverb, 2), "0a00ff00030004000200"),
        ("PXC 550-II", set(Pick::Loudness, 1), "0a00ff00090004000100"),
    ] {
        assert_eq!(sent(name, request), Some(hex(body)), "{request:?}");
    }
}

// Rule H1, typed out: every command that can be built for them. The equalizer (0A 0D and 0E), the turning over of transparency (17 11), what
// it does with the music (17 0A), the strength (17 05), the middle of the switch (17 12) and the assistant (06 41) are not on it.
#[test]
fn nothing_else_can_be_built() {
    let mut all = vec![
        Request::Battery,
        Request::Switch(Switch::SmartPause),
        Request::SetSwitch(Switch::SmartPause, true),
        Request::Prompts,
        Request::SetPrompts(Prompts::Off),
        Request::Codec,
    ];
    for pick in Pick::ALL {
        all.push(Request::Pick(pick));
        all.extend((0..=u8::MAX).map(|place| Request::SetPick(pick, place)));
        let built = |place| encode(of("PXC 550"), Request::SetPick(pick, place)).is_ok();
        let places = (0..=u8::MAX).filter(|p| built(*p)).count();
        assert_eq!(places, usize::from(pick.places()), "{pick:?}");
    }
    let mut codes = Vec::new();
    for name in ["MOMENTUM 3", "PXC 550"] {
        for request in &all {
            if let Some(body) = sent(name, *request) {
                codes.extend(code_of(&body));
            }
        }
    }
    codes.sort_unstable();
    codes.dedup();
    let want = [
        0x0701, 0x0702, 0x0703, 0x0705, 0x0A03, 0x0A04, 0x0A07, 0x0A08, 0x0A10, 0x1201, 0x1203,
        0x1703, 0x1704, 0x1708, 0x1709, 0xEF01, 0xFF01, 0xFF02, 0xFF03, 0xFF04, 0xFF07, 0xFF08,
        0xFF09, 0xFF0A,
    ];
    assert_eq!(codes, want);
    assert_eq!(SENT.len(), want.len());
    for request in [
        Request::ModelId,
        Request::NoiseCancelling,
        Request::Switch(Switch::Transparency),
        Request::SetSwitch(Switch::Transparency, true),
        Request::SetBand { band: 0, gain: 0 },
    ] {
        assert!(encode(of("MOMENTUM 3"), request).is_err(), "{request:?}");
    }
    // And their own settings never go out to the newer headphones, or to the older ones.
    for request in [Request::Pick(Pick::Sound), Request::SetPick(Pick::Sound, 1)] {
        assert!(request.encode().is_err());
        assert!(super::super::older::encode(request).is_err());
    }
}

// The same nautilus.json: the answers.
#[test]
fn answers_are_read_as_the_newer_messages() {
    let read = |name: &str, asked, body: &str| answer(of(name), asked, &hex(body));
    let battery = |level| Some((Message::Battery(Origin::Answer, vec![level]), 0x0603));
    let asked = Some(Request::Battery);
    assert_eq!(
        read("MOMENTUM 3", asked, "120003005500"),
        battery(Level::Percent(85))
    );
    // 3.6 volts and the third of five steps
    assert_eq!(
        read("PXC 550", asked, "12000100100e0300"),
        battery(Level::Percent(60))
    );
    assert_eq!(
        read("PXC 550", asked, "12000100100e0900"),
        battery(Level::Invalid(180))
    );
    assert_eq!(
        read("MOMENTUM 3", asked, "12000300ff01"),
        battery(Level::NotReported)
    );
    let pick = |pick: Pick, place| Some((Message::Pick(pick, place), pick.question()));
    assert_eq!(
        read("MOMENTUM 3", None, "170009000400"),
        pick(Pick::NoisePlace, Ok(3))
    );
    assert_eq!(
        read("MOMENTUM 3", None, "170009000200"),
        pick(Pick::NoisePlace, Err(2))
    );
    assert_eq!(
        read("PXC 550-II", None, "0a00ff0008000200"),
        pick(Pick::Boost, Ok(2))
    );
    assert_eq!(
        read("PXC 550", None, "0a000800"),
        pick(Pick::Sound, Err(u16::MAX))
    );
    assert_eq!(
        read("PXC 550", None, "0700050001"),
        Some((Message::Prompts(Ok(Prompts::Voice)), 0x0802))
    );
    assert_eq!(
        read("MOMENTUM 3", None, "0a0010000a"),
        Some((Message::Codec(Origin::Answer, Ok(Codec::Aac)), 0x0800))
    );
    // Not one this app sends, and one of another model.
    assert_eq!(read("MOMENTUM 3", None, "1700100001"), None);
    assert_eq!(read("MOMENTUM 3", None, "0a0008000100"), None);
}

// The question and the change of smart pause have the same numbers: what was asked decides.
#[test]
fn smart_pause_is_read_by_what_was_asked() {
    let read = |asked| answer(of("PXC 550"), asked, &hex("0800ef00010001"));
    let on = Some((
        Message::Switch(Origin::Answer, Switch::SmartPause, Ok(true)),
        0x080D,
    ));
    assert_eq!(read(Some(Request::Switch(Switch::SmartPause))), on);
    assert_eq!(read(Some(Request::Battery)), on);
    assert_eq!(
        read(Some(Request::SetSwitch(Switch::SmartPause, true))),
        Some((Message::Acknowledged(0x080C), 0x080C))
    );
}

#[test]
fn packets_decode_split_anywhere_and_damaged_ones_do_not() {
    // Both bytes that are escaped: 2A as the first number of the value, 3F as the second.
    let body = [&SMART_PAUSE.bytes()[..], &[0x2A, 0x3F]].concat();
    let whole = packet(&body).unwrap();
    assert!(whole.windows(4).any(|w| w == [0x3F, 0x2F, 0x3F, 0x3F]));
    let twice = [&whole[..], &whole[..]].concat();
    for at in 0..twice.len() {
        let mut decoder = Decoder::new();
        let mut got = decoder.push(&twice[..at]);
        got.extend(decoder.push(&twice[at..]));
        assert_eq!(got, [body.clone(), body.clone()], "{at}");
    }
    for at in 1..whole.len() - 1 {
        let mut bad = whole.clone();
        bad[at] ^= 0x01;
        assert!(!Decoder::new().push(&bad).contains(&body), "{at}");
    }
    let mut long = vec![0x2A];
    long.resize(1000, 7);
    long.extend(&whole);
    assert_eq!(Decoder::new().push(&long), [body]);
}

#[test]
fn the_whole_name_decides() {
    assert_eq!(
        model("Momentum 3").map(|m| m.name),
        Some("Momentum 3 Wireless")
    );
    assert_eq!(model("PXC 550-II ").map(|m| m.name), Some("PXC 550-II"));
    assert_eq!(model("Momentum 3 of Alice"), None);
    assert_eq!(model("HD 450BT"), None);
    assert_eq!(super::super::older::model("PXC 550"), None);
    for m in SENNHEISER_MODELS.iter().filter(|m| m.is_nautilus()) {
        assert!(!matches!(
            super::super::models::model_id(m.id.as_bytes()),
            super::super::models::ModelId::Known(_)
        ));
        for feature in m.readable {
            if let Feature::Pick(pick) = feature {
                assert!(encode(m, Request::Pick(*pick)).is_ok());
            }
        }
    }
}
