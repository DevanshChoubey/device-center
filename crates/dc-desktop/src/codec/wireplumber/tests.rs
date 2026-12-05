use serde_json::{Value, json};

use super::*;

const A2DP: &str = include_str!("../../../tests/fixtures/pw_dump_a2dp_observed.json");
const HEADSET: [u8; 6] = [0x02, 0, 0, 0, 0, 0x01];
const CARD: u64 = 134;
const SINK: u64 = 126;

fn ids() -> DeviceIds {
    DeviceIds::new(|a| {
        let mut bytes = [0u8; 16];
        for (out, b) in bytes.iter_mut().zip(a) {
            *out = b;
        }
        DeviceId::from_bytes(bytes)
    })
}

fn headset() -> DeviceId {
    ids().of(HEADSET)
}

fn object(dump: &mut [Value], id: u64) -> &mut Value {
    dump.iter_mut().find(|o| o["id"] == json!(id)).unwrap()
}

/// The observed microphone dump (PipeWire 1.6.2, 2026-12-05; the headset on `a2dp-sink`, AAC),
/// with what that capture trimmed put back:
/// - observed: the `EnumProfile` names (the microphone tests' note: `off`, `a2dp-sink-sbc`,
///   `a2dp-sink-sbc_xq`, `a2dp-sink`, `headset-head-unit-cvsd`, `headset-head-unit`) and the
///   active profile's index 131076;
/// - derived-doc (bluez5-device.c, docs/codec-capture.md), pending the capture: the other
///   indices, and `api.bluez5.codec` `aac` on the headset's `Audio/Sink` node.
fn dump() -> Vec<Value> {
    let file: Value = serde_json::from_str(A2DP).unwrap();
    let mut d: Vec<Value> = serde_json::from_value(file["dump"].clone()).unwrap();
    object(&mut d, CARD)["info"]["params"]["EnumProfile"] = json!([
        { "index": 0, "name": "off" },
        { "index": 131073, "name": "a2dp-sink-sbc" },
        { "index": 131074, "name": "a2dp-sink-sbc_xq" },
        { "index": 131076, "name": "a2dp-sink" },
        { "index": 65537, "name": "headset-head-unit-cvsd" },
        { "index": 65538, "name": "headset-head-unit" },
    ]);
    object(&mut d, SINK)["info"]["props"]["api.bluez5.codec"] = json!("aac");
    d
}

fn cards(dump: &[Value]) -> Vec<Card> {
    parse(&serde_json::to_string(dump).unwrap(), &ids()).unwrap()
}

fn read(dump: &[Value]) -> CodecReading {
    reading(&cards(dump))
}

/// The headset on the profile `name` (index `index`), its node on `codec`.
fn on(d: &mut [Value], name: &str, index: i64, codec: &str) {
    object(d, CARD)["info"]["params"]["Profile"] = json!([{ "index": index, "name": name }]);
    object(d, SINK)["info"]["props"]["api.bluez5.codec"] = json!(codec);
}

#[test]
fn the_top_codec_in_use_is_named_and_listed_first() {
    let r = read(&dump());
    assert_eq!(
        r.headsets[&headset()],
        HeadsetCodec {
            link: Link::Music(Codec::Aac),
            offered: vec![
                Offer::Named(Codec::Aac),
                Offer::Named(Codec::SbcXq),
                Offer::Named(Codec::Sbc)
            ],
        }
    );
    assert!(r.is_on(headset(), &Offer::Named(Codec::Aac)));
    assert!(r.is_on(headset(), &Offer::Best));
}

#[test]
fn while_another_codec_plays_the_top_one_is_best_available() {
    let mut d = dump();
    on(&mut d, "a2dp-sink-sbc_xq", 131074, "sbc_xq");
    let r = read(&d);
    let h = &r.headsets[&headset()];
    assert_eq!(h.link, Link::Music(Codec::SbcXq));
    assert_eq!(
        h.offered,
        vec![
            Offer::Best,
            Offer::Named(Codec::SbcXq),
            Offer::Named(Codec::Sbc)
        ]
    );
    assert!(!r.is_on(headset(), &Offer::Best));
    assert!(!r.is_on(headset(), &Offer::Named(Codec::Aac)));
}

#[test]
fn a_call_profile_reads_the_call_codec() {
    let mut d = dump();
    on(&mut d, "headset-head-unit", 65538, "msbc");
    let h = &read(&d).headsets[&headset()];
    assert_eq!(h.link, Link::Call(Codec::Msbc));
}

#[test]
fn the_off_profile_reads_off() {
    let mut d = dump();
    on(&mut d, "off", 0, "aac");
    assert_eq!(read(&d).headsets[&headset()].link, Link::Off);
}

#[test]
fn a_headset_without_a_codec_on_its_node_is_left_out() {
    let mut d = dump();
    object(&mut d, SINK)["info"]["props"]
        .as_object_mut()
        .unwrap()
        .remove("api.bluez5.codec");
    assert!(read(&d).headsets.is_empty());
}

#[test]
fn an_unknown_profile_kind_is_left_out_not_guessed() {
    let mut d = dump();
    on(&mut d, "bap-sink", 196609, "lc3");
    assert!(read(&d).headsets.is_empty());
}

#[test]
fn an_internal_node_counts_only_when_there_is_no_sink() {
    let mut d = dump();
    object(&mut d, 144)["info"]["props"]["api.bluez5.codec"] = json!("sbc");
    assert_eq!(read(&d).headsets[&headset()].link, Link::Music(Codec::Aac));
    object(&mut d, SINK)["info"]["props"]
        .as_object_mut()
        .unwrap()
        .remove("api.bluez5.codec");
    assert_eq!(read(&d).headsets[&headset()].link, Link::Music(Codec::Sbc));
}

#[test]
fn a_switch_targets_the_profile_of_the_codec() {
    let c = cards(&dump());
    assert_eq!(
        target(&c, headset(), &Offer::Named(Codec::Sbc)),
        Ok((CARD, 131073))
    );
    assert_eq!(target(&c, headset(), &Offer::Best), Ok((CARD, 131076)));
    // The bare profile, by the name the node gives it while it plays.
    assert_eq!(
        target(&c, headset(), &Offer::Named(Codec::Aac)),
        Ok((CARD, 131076))
    );
}

#[test]
fn a_switch_is_refused_during_a_call() {
    let mut d = dump();
    on(&mut d, "headset-head-unit", 65538, "msbc");
    let got = target(&cards(&d), headset(), &Offer::Named(Codec::Sbc));
    assert_eq!(
        got,
        Err(DesktopError::Refused(
            "a call is using the headset".to_owned()
        ))
    );
}

#[test]
fn a_switch_to_a_codec_not_offered_is_refused() {
    let got = target(&cards(&dump()), headset(), &Offer::Named(Codec::Ldac));
    assert!(matches!(got, Err(DesktopError::Refused(_))), "{got:?}");
}

#[test]
fn a_switch_for_a_headset_not_listed_is_refused() {
    let other = ids().of([0x02, 0, 0, 0, 0, 0x02]);
    let got = target(&cards(&dump()), other, &Offer::Best);
    assert!(matches!(got, Err(DesktopError::Refused(_))), "{got:?}");
}

#[test]
fn an_answer_that_is_not_json_is_refused() {
    assert!(matches!(
        parse("not json", &ids()),
        Err(DesktopError::Refused(_))
    ));
}
