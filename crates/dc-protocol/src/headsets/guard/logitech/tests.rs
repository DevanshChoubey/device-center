use super::super::super::models::{MODELS, find};
use super::*;

fn at(id: u16, index: u8) -> Feature {
    Feature {
        id,
        index,
        version: 3,
    }
}

fn bytes(product: u16, ask: Ask, feature: Option<Feature>) -> Result<Vec<u8>, Refusal> {
    let model = find(0x046D, product).unwrap();
    encode(model, ask, feature).map(|f| f.bytes().to_vec())
}

// observed: a real G933 and the maker's app: ashkitten/g933-utils cb79d38 `notes/notes.txt`, "[06 2x]" and "[06 3x]".
// derived-doc: Logitech's x8310_audioeq_v2.pdf, tables 1 to 9, and x8070_colorledeffect_v7.pdf, tables 1 to 7 and 22.
#[test]
fn the_reports_are_those_of_the_papers() {
    let fps = [0, 0, 1, 2, 4, 5, 4, 4, 2, 1];
    let raw = [0x11, 0xFF, 6, 0x3D, 2, 0, 0, 1, 2, 4, 5, 4, 4, 2, 1];
    let eq = Some(at(EQUALIZER, 6));
    assert_eq!(bytes(0x0A5B, Ask::SetGains(fps), eq).unwrap(), raw);
    assert_eq!(
        bytes(0x0A87, Ask::Frequencies(7), eq).unwrap(),
        [0x11, 0xFF, 6, 0x1D, 7]
    );
    assert_eq!(
        bytes(0x0A5B, Ask::Find(EQUALIZER), None).unwrap(),
        [0x11, 0xFF, 0, 0x0D, 0x83, 0x10]
    );
    let lights = Some(at(LIGHTS, 4));
    assert_eq!(
        bytes(0x0AB5, Ask::Shown(1), lights).unwrap(),
        [0x11, 0xFF, 4, 0xED, 1, 0]
    );
    let show = |show| bytes(0x0AB5, Ask::Show(1, show), lights).unwrap()[4..].to_vec();
    assert_eq!(
        show(Show::Colour(1, [255, 0, 9])),
        [1, 1, 255, 0, 9, 0, 0, 0, 0, 0, 0, 0, 1]
    );
    assert_eq!(
        show(Show::Cycle(3)),
        [1, 3, 0, 0, 0, 0, 0, 0x13, 0x88, 100, 0, 0, 1]
    );
    assert_eq!(show(Show::Dark(0)), [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
}

// observed: the same notes; a G733 (0AB5, firmware U1 37.00): csmarvz/g-lite c73c221 `docs/reports/g733-0ab5.txt` L26-L50.
#[test]
fn what_real_headsets_say_is_read() {
    assert!(is_known(&[0x0A, 0x0C, 1, 0, 0, 0]));
    assert!(!is_known(&[5, 0x0C, 1, 0, 0, 0]));
    assert_eq!(
        gains(&[0, 0, 1, 2, 4, 5, 4, 4, 2, 1, 0]),
        Some([0, 0, 1, 2, 4, 5, 4, 4, 2, 1])
    );
    assert_eq!(gains(&[13, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    assert_eq!(zones(&[2, 0, 1, 0, 3, 0]), Some(2));
    // One that cannot say what it shows.
    assert_eq!(zones(&[2, 0, 1, 0, 0, 0]), None);
    assert_eq!(place_of(&[0, 0, 2, 4, 0]), Some((Extra::LogoLight, 4)));
    assert_eq!(place_of(&[1, 0xFF, 1, 4, 0]), Some((Extra::SideLight, 4)));
    assert_eq!(place_of(&[1, 0, 5, 4, 0]), None);

    let mut zone = Zone {
        number: 1,
        ..Zone::default()
    };
    for effect in [
        [1, 0, 0, 0, 0, 0, 0, 0],
        [1, 1, 0, 1, 0, 0, 0, 0],
        [1, 2, 0, 0x0A, 0xC1, 0x15, 0, 4],
        [1, 3, 0, 3, 0xC0, 5, 0, 6],
        // Another zone's.
        [0, 7, 0, 1, 0, 0, 0, 0],
    ] {
        zone.note(&effect);
    }
    assert_eq!(zone.places, [Some(0), Some(1), Some(3)]);
    assert_eq!(
        zone.value(&[1, 3, 0, 0, 0, 0, 0, 0x13, 0x88, 0x64]),
        Some(CYCLE)
    );
    assert_eq!(zone.value(&[1, 0, 0, 0, 0]), Some(0));
    assert_eq!(zone.value(&[1, 1, 255, 0, 0]), Some(2));
    assert_eq!(zone.value(&[1, 1, 2, 0, 0]), Some(OTHER_COLOUR));
    assert_eq!(zone.value(&[1, 2, 0, 0, 0]), Some(OTHER_EFFECT));
    assert_eq!(zone.value(&[0, 1, 255, 0, 0]), None);
    let g733 = find(0x046D, 0x0AB5).unwrap();
    let offer = g733.extra(Extra::LogoLight).unwrap();
    for value in offer.all() {
        let show = zone.show(value).unwrap();
        let answer = match show {
            Show::Dark(place) | Show::Cycle(place) => vec![1, place, 0, 0, 0],
            Show::Colour(place, [r, g, b]) => vec![1, place, r, g, b],
        };
        assert_eq!(zone.value(&answer), Some(value));
    }
    assert_eq!(zone.show(OTHER_COLOUR), None);
    assert_eq!(offer.words(OTHER_COLOUR), "Another colour");
    assert_eq!(offer.words(OTHER_EFFECT), "Another effect");
}

#[test]
fn nothing_else_makes_a_report() {
    let eq = Some(at(EQUALIZER, 6));
    let lights = Some(at(LIGHTS, 4));
    for (product, ask, feature) in [
        // On these a changed equalizer is stored and not heard, or the maker's app has none in the headset.
        (0x0ABA, Ask::Find(EQUALIZER), None),
        (0x0AB5, Ask::Find(EQUALIZER), None),
        (0x0AC4, Ask::Find(EQUALIZER), None),
        (0x0AB5, Ask::Gains, eq),
        (0x0ABA, Ask::Find(LIGHTS), None),
        (0x0AF7, Ask::Find(LIGHTS), None),
        (0x0A5B, Ask::Find(0x1802), None),
        (0x0A5B, Ask::Gains, None),
        (0x0A5B, Ask::Gains, lights),
        (0x0A5B, Ask::SetGains([13; 10]), eq),
        (0x0A5B, Ask::Frequencies(3), eq),
        (0x0A5B, Ask::Shown(2), lights),
        (0x0A5B, Ask::Effect(0, 8), lights),
    ] {
        assert!(bytes(product, ask, feature).is_err(), "{product:X} {ask:?}");
    }
    for s in SENT {
        assert_eq!(s.basis.lacks(s.feature), None, "{}", s.name);
    }
    let with = |what| {
        let has = MODELS
            .iter()
            .filter(|m| m.family == Family::HidPp && m.extra(what).is_some());
        has.map(|m| m.name).collect::<Vec<_>>()
    };
    assert_eq!(with(Extra::Band(0)), ["G933", "G935"]);
    assert_eq!(with(Extra::LogoLight), ["G733", "G733", "G933", "G935"]);
}
