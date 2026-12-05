use super::*;

fn device() -> DeviceId {
    DeviceId::from_bytes([1; 16])
}

fn music(now: Codec, offered: Vec<Offer>) -> CodecReading {
    CodecReading {
        headsets: BTreeMap::from([(
            device(),
            HeadsetCodec {
                link: Link::Music(now),
                offered,
            },
        )]),
    }
}

// derived-doc: PipeWire spa/include/spa/param/bluetooth/type-info.h (master b3afa63ba086, read
// 2026-12-06) names the codecs; the labels are how the mock writes them (LDAC, AAC, SBC, mSBC).
#[test]
fn codec_names_read_as_their_labels() {
    for (name, label) in [
        ("sbc", "SBC"),
        ("sbc_xq", "SBC XQ"),
        ("aac", "AAC"),
        ("ldac", "LDAC"),
        ("aptx", "aptX"),
        ("aptx_hd", "aptX HD"),
        ("msbc", "mSBC"),
        ("cvsd", "CVSD"),
        ("lc3", "LC3"),
    ] {
        assert_eq!(Codec::from_name(name).label(), label, "{name}");
    }
    assert_eq!(
        Codec::from_name("opus_05"),
        Codec::Other("opus_05".to_owned())
    );
    assert_eq!(Codec::from_name("opus_05").label(), "opus_05");
}

#[test]
fn best_is_on_only_when_the_first_offer_plays() {
    let first = music(
        Codec::Ldac,
        vec![Offer::Named(Codec::Ldac), Offer::Named(Codec::Aac)],
    );
    assert!(first.is_on(device(), &Offer::Best));
    assert!(first.is_on(device(), &Offer::Named(Codec::Ldac)));
    let other = music(Codec::Aac, vec![Offer::Best, Offer::Named(Codec::Aac)]);
    assert!(!other.is_on(device(), &Offer::Best));
    assert!(other.is_on(device(), &Offer::Named(Codec::Aac)));
}

#[test]
fn nothing_is_on_during_a_call_off_or_for_a_headset_not_listed() {
    let mut r = music(Codec::Aac, vec![Offer::Named(Codec::Aac)]);
    assert!(!r.is_on(DeviceId::from_bytes([2; 16]), &Offer::Named(Codec::Aac)));
    for link in [Link::Call(Codec::Msbc), Link::Off] {
        r.headsets.get_mut(&device()).unwrap().link = link;
        assert!(!r.is_on(device(), &Offer::Named(Codec::Aac)));
        assert!(!r.is_on(device(), &Offer::Best));
    }
}
