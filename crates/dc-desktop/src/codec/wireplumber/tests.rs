//! Expected values: observed, the owner's captures of a WH-1000XM4 (device 135, address masked
//! to 02:00:00:00:00:02) beside a second headset on AAC (device 134), PipeWire 1.6.2, Ubuntu
//! 26.04.1, 2026-12-06 (`tests/fixtures/pw_dump_codec_*_observed.json`, provenance in each).

use serde_json::{Value, json};

use super::*;

const TOP: &str = include_str!("../../../tests/fixtures/pw_dump_codec_top_observed.json");
const SBC_XQ: &str = include_str!("../../../tests/fixtures/pw_dump_codec_sbc_xq_observed.json");
const CALL: &str = include_str!("../../../tests/fixtures/pw_dump_codec_call_observed.json");
const OFF: &str = include_str!("../../../tests/fixtures/pw_dump_codec_off_observed.json");
/// Only the XM4 connected: its masked address is 02:00:00:00:00:01 here.
const AAC: &str = include_str!("../../../tests/fixtures/pw_dump_codec_aac_observed.json");
const XM4: [u8; 6] = [0x02, 0, 0, 0, 0, 0x02];
const OTHER: [u8; 6] = [0x02, 0, 0, 0, 0, 0x01];
const XM4_CARD: u64 = 135;

fn ids() -> DeviceIds {
    DeviceIds::new(|a| {
        let mut bytes = [0u8; 16];
        for (out, b) in bytes.iter_mut().zip(a) {
            *out = b;
        }
        DeviceId::from_bytes(bytes)
    })
}

fn xm4() -> DeviceId {
    ids().of(XM4)
}

fn dump(file: &str) -> Vec<Value> {
    let file: Value = serde_json::from_str(file).unwrap();
    serde_json::from_value(file["dump"].clone()).unwrap()
}

fn object(dump: &mut [Value], id: u64) -> &mut Value {
    dump.iter_mut().find(|o| o["id"] == json!(id)).unwrap()
}

fn cards(dump: &[Value]) -> Vec<Card> {
    parse(&serde_json::to_string(dump).unwrap(), &ids()).unwrap()
}

fn read(file: &str) -> CodecReading {
    reading(&cards(&dump(file)))
}

fn named(codecs: &[Codec]) -> Vec<Offer> {
    codecs.iter().cloned().map(Offer::Named).collect()
}

// observed: top capture. The XM4 on the bare `a2dp-sink` (priority 134) plays LDAC; it offers
// `a2dp-sink-aac` (133), `-sbc` (132) and `-sbc_xq` (131), in that order of priority.
#[test]
fn the_top_codec_in_use_is_named_and_listed_first() {
    let r = read(TOP);
    assert_eq!(
        r.headsets[&xm4()],
        HeadsetCodec {
            link: Link::Music(Codec::Ldac),
            offered: named(&[Codec::Ldac, Codec::Aac, Codec::Sbc, Codec::SbcXq]),
        }
    );
    assert!(r.is_on(xm4(), &Offer::Named(Codec::Ldac)));
    assert!(r.is_on(xm4(), &Offer::Best));
    // The other headset: AAC is its first choice, on its bare profile.
    assert_eq!(
        r.headsets[&ids().of(OTHER)],
        HeadsetCodec {
            link: Link::Music(Codec::Aac),
            offered: named(&[Codec::Aac, Codec::Sbc, Codec::SbcXq]),
        }
    );
}

// observed: sbc_xq capture. While SBC XQ plays, the bare profile's codec (LDAC) is not named.
#[test]
fn while_another_codec_plays_the_top_one_is_best_available() {
    let r = read(SBC_XQ);
    let h = &r.headsets[&xm4()];
    assert_eq!(h.link, Link::Music(Codec::SbcXq));
    assert_eq!(
        h.offered,
        [
            Offer::Best,
            Offer::Named(Codec::Aac),
            Offer::Named(Codec::Sbc),
            Offer::Named(Codec::SbcXq)
        ]
    );
    assert!(!r.is_on(xm4(), &Offer::Best));
    assert!(r.is_on(xm4(), &Offer::Named(Codec::SbcXq)));
}

// observed: AAC capture (only the XM4 connected). The device's Profile is `a2dp-sink-aac`
// while the node's `api.bluez5.profile` still says `a2dp-sink`: the link is read from the
// device's profile and the codec from the node.
#[test]
fn aac_reads_from_the_device_profile_and_the_node_codec() {
    let r = read(AAC);
    let alone = ids().of(OTHER);
    assert_eq!(r.headsets.len(), 1);
    let h = &r.headsets[&alone];
    assert_eq!(h.link, Link::Music(Codec::Aac));
    assert_eq!(
        h.offered,
        [
            Offer::Best,
            Offer::Named(Codec::Aac),
            Offer::Named(Codec::Sbc),
            Offer::Named(Codec::SbcXq)
        ]
    );
    let c = cards(&dump(AAC));
    assert_eq!(target(&c, alone, &Offer::Best), Ok((XM4_CARD, 131_080)));
    assert!(r.is_on(alone, &Offer::Named(Codec::Aac)));
}

// observed: call capture. `headset-head-unit`, mSBC on the internal sink and source nodes.
#[test]
fn a_call_profile_reads_the_call_codec() {
    assert_eq!(read(CALL).headsets[&xm4()].link, Link::Call(Codec::Msbc));
}

// observed: off capture. Profile `off`, no codec node, still connected.
#[test]
fn the_off_profile_reads_off() {
    let r = read(OFF);
    assert_eq!(r.headsets[&xm4()].link, Link::Off);
    assert_eq!(r.headsets[&xm4()].offered.first(), Some(&Offer::Best));
}

#[test]
fn a_headset_without_a_codec_on_its_node_is_left_out() {
    let mut d = dump(TOP);
    d.retain(|o| o["id"] != json!(117));
    assert!(!reading(&cards(&d)).headsets.contains_key(&xm4()));
}

#[test]
fn an_unknown_profile_kind_is_left_out_not_guessed() {
    let mut d = dump(TOP);
    object(&mut d, XM4_CARD)["info"]["params"]["Profile"][0]["name"] = json!("bap-sink");
    assert!(!reading(&cards(&d)).headsets.contains_key(&xm4()));
}

#[test]
fn a_switch_targets_the_profile_of_the_codec() {
    let c = cards(&dump(SBC_XQ));
    assert_eq!(
        target(&c, xm4(), &Offer::Named(Codec::Aac)),
        Ok((XM4_CARD, 131_076))
    );
    assert_eq!(target(&c, xm4(), &Offer::Best), Ok((XM4_CARD, 131_080)));
    // The bare profile, by the name the node gives it while it plays.
    let top = cards(&dump(TOP));
    assert_eq!(
        target(&top, xm4(), &Offer::Named(Codec::Ldac)),
        Ok((XM4_CARD, 131_080))
    );
    // Not named while another codec plays: only "Best available" reaches it.
    assert!(matches!(
        target(&c, xm4(), &Offer::Named(Codec::Ldac)),
        Err(DesktopError::Refused(_))
    ));
}

#[test]
fn a_switch_from_off_targets_the_music_profile() {
    let c = cards(&dump(OFF));
    assert_eq!(
        target(&c, xm4(), &Offer::Named(Codec::Sbc)),
        Ok((XM4_CARD, 131_073))
    );
}

#[test]
fn a_switch_is_refused_during_a_call() {
    let got = target(&cards(&dump(CALL)), xm4(), &Offer::Named(Codec::Sbc));
    assert_eq!(
        got,
        Err(DesktopError::Refused(
            "a call is using the headset".to_owned()
        ))
    );
}

#[test]
fn a_switch_for_a_headset_not_listed_is_refused() {
    let other = ids().of([0x02, 0, 0, 0, 0, 0x09]);
    let got = target(&cards(&dump(TOP)), other, &Offer::Best);
    assert!(matches!(got, Err(DesktopError::Refused(_))), "{got:?}");
}

#[test]
fn an_answer_that_is_not_json_is_refused() {
    assert!(matches!(
        parse("not json", &ids()),
        Err(DesktopError::Refused(_))
    ));
}
