//! Tests for the Pixel Buds scrubber.
//!
//! The frames are built here from the packet fields of `googleBudsProtocol.js:116-166`
//! (c7d169b) with this crate's own encoders, whose output was checked against vectors from an
//! independent script in `rpc.rs` and `hdlc.rs`; what these tests pin is the scrubber's policy
//! (derived-doc: the plan's Task 9 policy). The serial numbers, names and addresses are fictional.

use super::super::hdlc::{Channel, Decoder, assemble};
use super::super::messages::{SettingId, SettingValue, decode_firmware, decode_setting};
use super::super::proto::{fields, find_bytes, put_bytes, put_varint};
use super::super::rpc::{self, MAESTRO_SERVICE, Method, PacketType, RpcPacket, Status};
use super::*;

const OWN: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x07];

fn rules() -> ScrubRules {
    ScrubRules {
        address: OWN,
        names: vec![b"Pocket Buds".to_vec()],
    }
}

fn scrubber() -> PixelScrubber {
    PixelScrubber::new(rules())
}

fn channel() -> Channel {
    Channel::new(18).unwrap()
}

fn packet(method: Method, payload: Vec<u8>) -> RpcPacket {
    RpcPacket {
        kind: PacketType::Response,
        channel: 18,
        service: MAESTRO_SERVICE,
        method,
        payload,
        status: Status::Ok,
        call_id: 3,
    }
}

fn frame_of(packet: &RpcPacket) -> Vec<u8> {
    assemble(channel(), &rpc::assemble(packet))
}

/// A message holding one string at field 1.
fn text_message(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, text);
    out
}

/// What one frame decodes to, through the real decoder (so the CRC is checked).
fn unframe(bytes: &[u8]) -> RpcPacket {
    let mut decoder = Decoder::new();
    let frames = decoder.push(bytes);
    assert_eq!(frames.len(), 1, "one frame in {bytes:02x?}");
    let frame = frames.into_iter().next().unwrap().unwrap();
    rpc::decode(&frame.data).unwrap()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn scrub_all(bytes: &[u8]) -> Scrubbed {
    let mut s = scrubber();
    let mut out = s.push(bytes);
    let tail = s.finish();
    out.bytes.extend(tail.bytes);
    out.masked = out.masked.saturating_add(tail.masked);
    out.unmasked = out.unmasked.saturating_add(tail.unmasked);
    out
}

// derived-doc: plan Task 9 policy: a software info keeps only the version inside each string.
#[test]
fn software_info_keeps_only_versions() {
    let mut payload = Vec::new();
    put_bytes(&mut payload, 1, &text_message(b"1.2.300"));
    put_bytes(&mut payload, 2, &text_message(b"SN-ABC123XYZ"));
    put_bytes(
        &mut payload,
        3,
        &text_message(b"build 1.2.300 SN-ABC123XYZ"),
    );
    let wire = frame_of(&packet(Method::GetSoftwareInfo, payload));
    let out = scrub_all(&wire);
    assert!(!contains(&out.bytes, b"ABC123XYZ"));
    assert!(!contains(&out.bytes, b"build"));
    assert_eq!(out.masked, 1);
    assert_eq!(out.unmasked, 0);
    // the CRC is valid, the lengths are kept and the firmware still reads
    let got = unframe(&out.bytes);
    assert_eq!(got.payload.len(), packet_len(&wire));
    assert_eq!(
        decode_firmware(&got.payload).unwrap(),
        ["1.2.300", "1.2.300"]
    );
    let strings: Vec<Vec<u8>> = fields(&got.payload)
        .unwrap()
        .iter()
        .filter_map(|f| match f.value {
            super::super::proto::WireValue::Bytes(b) => {
                find_bytes(&fields(b).unwrap(), 1).map(<[u8]>::to_vec)
            }
            super::super::proto::WireValue::Varint(_)
            | super::super::proto::WireValue::Fixed32(_) => None,
        })
        .collect();
    assert_eq!(strings[1], b"************");
    // every byte outside the version, spaces included
    assert_eq!(strings[2], b"******1.2.300*************");
    assert_eq!(strings[0], b"1.2.300");
}

// observed (layout): captures/pro2_budslink.txt: the software info of a Pixel Buds Pro 2 has the versions
// one level deeper, and a field 5 that is the same 64 bits on every connection of one device. The value
// here is made up.
#[test]
fn the_identifier_in_software_info_is_zeroed() {
    let mut version = text_message(b"1234567890");
    put_bytes(&mut version, 2, b"release_4.467");
    let mut payload = Vec::new();
    put_bytes(&mut payload, 4, &text_message(&version));
    payload.push(0x29);
    payload.extend_from_slice(b"DEVICEID");
    let out = scrub_all(&frame_of(&packet(Method::GetSoftwareInfo, payload)));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    let got = unframe(&out.bytes).payload;
    assert!(got.ends_with(&[0x29, 0, 0, 0, 0, 0, 0, 0, 0]), "{got:x?}");
    assert_eq!(decode_firmware(&got).unwrap(), ["4.467"]);
}

fn packet_len(wire: &[u8]) -> usize {
    unframe(wire).payload.len()
}

// derived-doc: plan Task 9 policy: runtime info keeps field 6 and zeroes the rest.
#[test]
fn unknown_runtime_fields_are_zeroed() {
    let mut battery = Vec::new();
    put_varint(&mut battery, 1, 72);
    let mut payload = Vec::new();
    put_bytes(&mut payload, 6, &battery);
    put_bytes(&mut payload, 7, b"Pocket Buds");
    put_varint(&mut payload, 8, 123_456);
    let wire = frame_of(&packet(Method::SubscribeRuntimeInfo, payload.clone()));
    let out = scrub_all(&wire);
    assert_eq!(out.masked, 1);
    assert!(!contains(&out.bytes, b"Pocket Buds"));
    let got = unframe(&out.bytes);
    assert_eq!(got.payload.len(), payload.len());
    let all = fields(&got.payload).unwrap();
    assert_eq!(find_bytes(&all, 6), Some(battery.as_slice()));
    assert_eq!(find_bytes(&all, 7), Some([0u8; 11].as_slice()));
    assert_eq!(super::super::proto::find_varint(&all, 8), Some(0));
}

// derived-doc: plan Task 9 policy: an unknown method's payload is zeroed, and addresses in a
// payload that passes are masked in both byte orders.
#[test]
fn address_in_both_orders_is_masked() {
    let mut forward = OWN.to_vec();
    let mut reversed = OWN.to_vec();
    reversed.reverse();
    // an unknown method: zeroed
    let mut unknown = forward.clone();
    unknown.extend_from_slice(&reversed);
    let wire = frame_of(&packet(Method::Unknown(0x1234_5678), unknown.clone()));
    let out = scrub_all(&wire);
    assert!(!contains(&out.bytes, &forward) && !contains(&out.bytes, &reversed));
    assert_eq!(unframe(&out.bytes).payload, vec![0u8; unknown.len()]);
    // a known field that passes: the equalizer bytes carry both orders
    forward.extend_from_slice(&reversed);
    let mut setting = Vec::new();
    put_bytes(&mut setting, 16, &forward);
    let mut payload = Vec::new();
    put_bytes(&mut payload, 4, &setting);
    let wire = frame_of(&packet(Method::ReadSetting, payload));
    let out = scrub_all(&wire);
    assert_eq!(out.masked, 1);
    assert!(!contains(&out.bytes, &OWN));
    let mut back = OWN;
    back.reverse();
    assert!(!contains(&out.bytes, &back));
    assert_eq!(out.unmasked, 0);
    unframe(&out.bytes);
}

// derived-doc: plan Task 9 policy: any field of a setting message we do not decode is zeroed.
#[test]
fn unknown_setting_fields_are_zeroed() {
    let mut setting = Vec::new();
    put_varint(&mut setting, 13, 3);
    put_bytes(&mut setting, 99, b"serial-0042");
    let mut payload = Vec::new();
    put_bytes(&mut payload, 4, &setting);
    let wire = frame_of(&packet(Method::ReadSetting, payload));
    let out = scrub_all(&wire);
    assert_eq!(out.masked, 1);
    assert!(!contains(&out.bytes, b"serial-0042"));
    let got = unframe(&out.bytes);
    assert!(matches!(
        decode_setting(&got.payload, SettingId::CurrentAncState),
        Ok(Some(SettingValue::AncState(_)))
    ));
}

// derived-doc: plan Task 9 policy: a service that is not Maestro has its payload zeroed.
#[test]
fn other_service_payload_is_zeroed() {
    // The second is the service with the wearer's sound exposure (health data, rule D7), which the
    // Pixel Buds Pro 2 sends on this channel; its id is in the log captures/pro2_budslink.txt is from.
    for service in [0x1111_2222, 0x73d5_d805] {
        let mut p = packet(Method::ReadSetting, b"private".to_vec());
        p.service = service;
        let out = scrub_all(&frame_of(&p));
        assert!(!contains(&out.bytes, b"private"));
        assert_eq!(unframe(&out.bytes).payload, vec![0u8; 7]);
    }
}

fn fixture_frames() -> Vec<Vec<u8>> {
    include_str!("../../../../dc-api/tests/fixtures/pixel_buds_init_derived.txt")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.contains(':'))
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            parts.next()?;
            parts.next()?;
            parts
                .map(|b| u8::from_str_radix(b, 16).ok())
                .collect::<Option<Vec<u8>>>()
        })
        .collect()
}

// derived-upstream: the Task 7 fixture (frames laid out per googleBudsProtocol.js, c7d169b): the
// software info, the runtime push, the five reads and replies and the settings pushes all hold
// only what the policy passes.
#[test]
fn known_frames_pass_byte_for_byte() {
    let frames = fixture_frames();
    assert!(frames.len() >= 14, "{} frames", frames.len());
    for wire in &frames {
        let out = scrub_all(wire);
        assert_eq!(&out.bytes, wire);
        assert_eq!(out.masked, 0, "{wire:02x?}");
        assert_eq!(out.unmasked, 0, "{wire:02x?}");
    }
    // and all of them in one stream
    let all: Vec<u8> = frames.concat();
    let out = scrub_all(&all);
    assert_eq!(out.bytes, all);
    assert_eq!((out.masked, out.unmasked), (0, 0));
}

// derived-doc: googleBudsProtocol.js frame reader (:28-113, c7d169b): the flag and escape bytes
// are escaped, so a masked frame that holds them must be escaped again.
#[test]
fn escaped_bytes_survive_re_encoding() {
    let mut battery = Vec::new();
    put_varint(&mut battery, 1, 0x7e);
    put_varint(&mut battery, 2, 0x7d);
    let mut payload = Vec::new();
    put_bytes(&mut payload, 6, &battery);
    put_bytes(&mut payload, 7, b"Pocket Buds");
    let wire = frame_of(&packet(Method::SubscribeRuntimeInfo, payload));
    let out = scrub_all(&wire);
    assert_eq!(out.masked, 1);
    assert!(contains(&out.bytes, &[0x7d, 0x5e]));
    assert!(contains(&out.bytes, &[0x7d, 0x5d]));
    let got = unframe(&out.bytes);
    let all = fields(&got.payload).unwrap();
    assert_eq!(find_bytes(&all, 6), Some(battery.as_slice()));
}

// derived-doc: the plan's Task 9 test list: a frame split over chunks is held back and masked
// once it is complete.
#[test]
fn split_frame_is_masked_once_complete() {
    let mut payload = Vec::new();
    put_bytes(&mut payload, 7, b"Pocket Buds");
    let wire = frame_of(&packet(Method::SubscribeRuntimeInfo, payload));
    let whole = scrub_all(&wire);
    let mut s = scrubber();
    let mut bytes = Vec::new();
    let (mut masked, mut unmasked) = (0, 0);
    for byte in &wire {
        let out = s.push(&[*byte]);
        bytes.extend(out.bytes);
        masked = u32::saturating_add(masked, out.masked);
        unmasked = u32::saturating_add(unmasked, out.unmasked);
    }
    let tail = s.finish();
    bytes.extend(tail.bytes);
    assert_eq!(bytes, whole.bytes);
    assert_eq!((masked, unmasked), (1, 0));
    assert!(!contains(&bytes, b"Pocket Buds"));
}

// derived-doc: bytes outside a good frame pass through and are counted, as in the Sony and Galaxy
// scrubbers.
#[test]
fn bad_crc_frame_is_counted_unmasked() {
    let mut payload = Vec::new();
    put_bytes(&mut payload, 7, b"Pocket Buds");
    let mut wire = frame_of(&packet(Method::SubscribeRuntimeInfo, payload));
    let at = wire.len() - 3;
    wire[at] ^= 0x55;
    let out = scrub_all(&wire);
    assert_eq!(out.bytes, wire);
    assert_eq!(out.masked, 0);
    // one run, and the name found inside it
    assert_eq!(out.unmasked, 2);
}

// derived-doc: same: stray bytes before the first flag, and a partial frame at the end.
#[test]
fn stray_and_partial_bytes_are_counted() {
    let good = frame_of(&packet(Method::SubscribeRuntimeInfo, Vec::new()));
    let mut stream = vec![0x01, 0x02];
    stream.extend_from_slice(&good);
    stream.extend_from_slice(&good[..good.len() / 2]);
    let mut s = scrubber();
    let first = s.push(&stream);
    let last = s.finish();
    // the stray run, then the cut frame at the end
    assert_eq!(first.unmasked, 1);
    assert_eq!(last.unmasked, 1);
    let mut all = first.bytes;
    all.extend(last.bytes);
    assert_eq!(all, stream);
}

// derived-doc: a masked frame keeps the address it came with.
#[test]
fn masked_frame_keeps_its_address() {
    let other = Channel::new(26).unwrap();
    let mut payload = Vec::new();
    put_bytes(&mut payload, 7, b"Pocket Buds");
    let rpc_bytes = rpc::assemble(&packet(Method::SubscribeRuntimeInfo, payload));
    let wire = assemble(other, &rpc_bytes);
    let out = scrub_all(&wire);
    let mut decoder = Decoder::new();
    let frame = decoder.push(&out.bytes).remove(0).unwrap();
    assert_eq!(frame.address, other.address());
}
