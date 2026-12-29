use super::super::super::models::{MODELS, find};
use super::super::{Request, encode as request};
use super::*;

const G522: u16 = 0x0B18;
const G325: u16 = 0x0B21;
const PRO_X_3: u16 = 0x0B45;

const fn at(id: u16, index: u8) -> Feature {
    Feature {
        id,
        index,
        version: 2,
    }
}

fn bytes(product: u16, ask: Ask, feature: impl Into<Option<Feature>>) -> Result<Vec<u8>, Refusal> {
    let model = find(0x046D, product).unwrap();
    encode(model, ask, feature.into()).map(|f| f.bytes().to_vec())
}

fn hex(text: &str) -> Vec<u8> {
    let bytes = text.split_whitespace();
    bytes.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

/// derived-upstream: what G HUB sent to a real G522 for its preset "Default": `HeadsetControl` 17fc34f, `tests/test_protocols.cpp` L2561.
const FLAT: &str = "00 14 16 00 78 00 32 16 00 78 00 7d 16 00 78 00 fa 16 00 78 01 f4 16 00 78 03 e8 16 00 78 09 c4 16 00 78 13 88 16 00 \
                    78 27 10 16 00 78 4e 20 16 00 78";
/// The same for "Detailed" of a PRO X 3: L2578.
const DETAILED: &str = "00 14 03 00 00 00 32 13 00 32 02 26 40 00 dc 02 ee 0c 00 0a 09 92 40 00 b4 09 c4 30 00 f0 0c 1c 60 00 28 13 88 16 00 \
                        32 16 da 60 00 14 27 10 10 00 f0";

fn bands(text: &str) -> Bands {
    Bands::read(&[&[0][..], &hex(text)].concat()).unwrap()
}

// derived-upstream: the frames of `HeadsetControl` 17fc34f `tests/test_protocols.cpp`, with our software id (D, not 1): L1841, L1845 and
// L1863 (PRO X 3, equal to what G HUB sent), L2001, L2422 and L2442 (G325).
#[test]
fn the_frames_are_those_of_the_makers_app() {
    let voice = at(super::super::FEATURE_VOICE, 0x0D);
    let level = |microphone| Ask::SetSidetone {
        microphone,
        level: 4,
    };
    assert_eq!(
        bytes(PRO_X_3, level(1), voice).unwrap(),
        hex("50 23 0b 00 03 1d 00 06 00 0d 1d 01 ff 04")
    );
    assert_eq!(
        bytes(PRO_X_3, Ask::Sidetone, voice).unwrap(),
        hex("50 23 08 00 03 1d 00 03 00 0d 0d")
    );
    assert_eq!(
        bytes(G325, level(0), at(super::super::FEATURE_VOICE, 8)).unwrap(),
        hex("50 23 0b 00 03 1d 00 06 00 08 1d 00 ff 04")
    );
    assert_eq!(
        bytes(PRO_X_3, Ask::SetGain(8), at(GAIN, 0x18)).unwrap(),
        hex("50 23 09 00 03 1d 00 04 00 18 2d 08")
    );
    assert_eq!(
        bytes(PRO_X_3, Ask::SetGain(-12), at(GAIN, 0x18))
            .unwrap()
            .last(),
        Some(&0xF4)
    );
    let timer = at(super::super::FEATURE_TIMER, 0x11);
    assert_eq!(
        bytes(PRO_X_3, Ask::SetTimes(Times::Three([15, 0, 0])), timer).unwrap(),
        hex("50 23 0b 00 03 1d 00 06 00 11 1d 0f 00 00")
    );
    assert_eq!(
        bytes(G325, Ask::SetTimes(Times::One(15)), timer).unwrap(),
        hex("50 23 09 00 03 1d 00 04 00 11 1d 0f")
    );
    let whole = [
        hex("50 23 3d 00 03 1d 00 38 00 0f 2d 00 00 00"),
        hex(DETAILED),
    ];
    assert_eq!(
        bytes(PRO_X_3, Ask::SetBands(bands(DETAILED)), at(EQUALIZER, 0x0F)).unwrap(),
        whole.concat()
    );
    assert_eq!(
        bytes(G522, Ask::Bands, at(EQUALIZER, 0x0F)).unwrap(),
        hex("50 23 0a 00 03 1d 00 05 00 0f 1d 00 00")
    );
    assert_eq!(
        bytes(G325, Ask::Find(NOISE), None).unwrap(),
        hex("50 23 0a 00 03 1d 00 05 00 00 0d 06 02")
    );
    assert_eq!(
        bytes(G325, Ask::SetNoise(true), at(NOISE, 0x0D)).unwrap(),
        hex("50 23 09 00 03 1d 00 04 00 0d 1d 01")
    );
}

// observed: the answers of a real PRO X 3 and a real G325, the same file L1843, L2386, L2395, L2400, L1991 and L2434.
#[test]
fn what_real_ones_say_is_read() {
    assert_eq!(sidetone(&[1, 1, 0x39, 4]), Some((1, 4)));
    assert_eq!(sidetone(&[1, 0, 0, 0]), Some((0, 0)));
    assert_eq!(sidetone(&[1, 0, 0x64, 9]), Some((0, 9)));
    // Two microphones; the layout of a PRO X 2.
    assert_eq!(sidetone(&[2, 1, 0, 4]), None);
    assert_eq!(sidetone(&[1, 1, 4]), None);
    let times = Times::read(&[15, 0, 0]).unwrap();
    assert_eq!((times, times.minutes()), (Times::Three([15, 0, 0]), 15));
    assert_eq!(Times::read(&[30]), Some(Times::One(30)));
    // Its lights keep their times.
    assert_eq!(
        Times::read(&[5, 1, 2]).unwrap().with(30),
        Times::Three([30, 1, 2])
    );
    // One project says that two bytes have the timer in the second.
    assert_eq!(Times::read(&[0, 5]), None);
    assert_eq!(Times::read(&[]), None);
}

// derived-upstream: Solaar e7304c4 `advanced_para_eq.py` L24-L42, from what G HUB and a real G522 said: the layout, -6 to 6 dB in 241 steps.
#[test]
fn one_band_changes_and_nothing_else() {
    assert!(is_known_range(&[0, 0, 0xFA, 6, 0, 0xF1, 0, 0, 0, 5, 11]));
    assert!(!is_known_range(&[0, 0, 0xF4, 12, 0, 0xF1, 0]));
    assert!(!is_known_range(&[0, 0, 0xFA, 6, 0, 0x79, 0]));
    let flat = bands(FLAT);
    assert_eq!(
        (flat.gain(5), flat.hertz(5), flat.hertz(9)),
        (Some(120), Some(1000), Some(20_000))
    );
    assert_eq!((flat.gain(10), flat.hertz(10)), (None, None));
    // +3 dB at 1 kHz as G HUB sent it: `HeadsetControl` 17fc34f, `tests/test_protocols.cpp` L2622.
    let louder = flat.with(5, 180).unwrap();
    assert_eq!(louder.0[25..30], [0x03, 0xE8, 0x16, 0x00, 0xB4]);
    assert_eq!(louder.with(5, 120), Some(flat));
    assert_eq!(flat.with(5, 241), None);
    assert_eq!(flat.with(10, 120), None);
    // Bytes after the bands are nobody's; fewer bands, another direction and a gain above the range are another layout.
    let raw = [&[0][..], &hex(FLAT)].concat();
    assert_eq!(Bands::read(&[&raw[..], &[0; 3]].concat()), Some(flat));
    assert_eq!(Bands::read(&raw[..46]), None);
    let mut other = raw.clone();
    other[0] = 1;
    assert_eq!(Bands::read(&other), None);
    let mut other = raw.clone();
    other[5] = 241;
    assert_eq!(Bands::read(&other), None);
    let mut other = raw;
    (other[46], other[47]) = (0, 0);
    assert_eq!(Bands::read(&other), None);
}

#[test]
fn nothing_else_is_sent() {
    let refused =
        |product, ask, feature: Option<Feature>| bytes(product, ask, feature).unwrap_err();
    let not_here = Refusal::NotOnModel(super::super::NO_QUESTION);
    // The volume limiter, the voice prompts, the lights, the mute, the noise gate, the firmware.
    for id in [
        0x060D, 0x060B, 0x0621, 0x0601, 0x0902, 0x0900, 0x010A, 0x0104,
    ] {
        assert_eq!(
            refused(G325, Ask::Find(id), None),
            Refusal::NotListed(u32::from(id) << 8)
        );
    }
    let voice = super::super::FEATURE_VOICE;
    let level = |microphone, level| Ask::SetSidetone { microphone, level };
    for wrong in [level(1, 10), level(2, 4), level(0xFF, 0)] {
        assert_eq!(
            refused(G522, wrong, Some(at(voice, 5))),
            Refusal::Value(0x0006_0401)
        );
    }
    let first = Feature {
        version: 1,
        ..at(voice, 5)
    };
    assert_eq!(refused(G522, level(1, 4), Some(first)), not_here);
    assert_eq!(refused(G522, level(1, 4), Some(at(NOISE, 5))), not_here);
    assert_eq!(refused(G522, level(1, 4), None), not_here);
    let timer = at(super::super::FEATURE_TIMER, 5);
    let too_long = Ask::SetTimes(Times::Three([91, 0, 0]));
    assert_eq!(
        refused(G522, too_long, Some(timer)),
        Refusal::Value(0x0001_0801)
    );
    // Their own ranges.
    assert_eq!(
        refused(G522, Ask::SetGain(13), Some(at(GAIN, 5))),
        Refusal::Value(0x0006_1102)
    );
    assert!(bytes(PRO_X_3, Ask::SetGain(15), at(GAIN, 5)).is_ok());
    assert_ne!(
        refused(PRO_X_3, Ask::SetGain(16), Some(at(GAIN, 5))),
        not_here
    );
    assert_eq!(
        refused(G325, Ask::SetGain(0), Some(at(GAIN, 5))),
        Refusal::Value(0x0006_1102)
    );
    assert_eq!(
        refused(G522, Ask::SetNoise(true), Some(at(NOISE, 5))),
        Refusal::Value(0x0006_0201)
    );
    // A PRO X 2 and the battery of an A20 X.
    for product in [0x0AF7, 0x0B35] {
        assert_eq!(
            refused(product, Ask::Sidetone, Some(at(voice, 5))),
            not_here
        );
    }
    // The other way in has only the battery.
    let g522 = find(0x046D, G522).unwrap();
    let battery = at(super::super::FEATURE_BATTERY, 2);
    assert_eq!(
        request(g522, Request::Status, Some(battery))
            .unwrap()
            .bytes(),
        hex("50 23 08 00 03 1d 00 03 00 02 0d")
    );
    assert_eq!(
        request(g522, Request::Connection, None).unwrap().bytes(),
        hex("50 23 03 00 03 0d")
    );
    assert_eq!(
        request(g522, Request::SetSidetone(4), Some(at(voice, 5))),
        Err(Refusal::NotListed(0x0006_0401))
    );
    assert!(request(g522, Request::FindFeature(voice), None).is_err());
}

#[test]
fn every_command_names_its_sources() {
    for sent in SENT {
        assert_eq!(sent.basis.lacks(sent.feature), None, "{}", sent.name);
    }
    let changes = |s: &&Sent| s.name.starts_with("set") || s.name.contains(", set");
    for sent in SENT.iter().filter(changes) {
        assert!(matches!(sent.basis, Basis::Separate(_)), "{}", sent.name);
    }
    for m in MODELS.iter().filter(|m| m.family == Family::CenturionLater) {
        assert_eq!((m.report, m.usage), (0x50, (0xFFA0, 1)), "{}", m.name);
        assert!(m.not_tried().is_none() || m.sidetone.is_change());
    }
}
