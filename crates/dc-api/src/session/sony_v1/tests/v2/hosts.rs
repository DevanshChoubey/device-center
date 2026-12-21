//! Which paired-host list a v2 device is asked for: the T2 support list decides.

use super::*;

// provenance: derived-upstream, mos9527 `HeadphonesV2.cpp` L130-157 (T2 0x30 asks `36 00`),
// `ProtocolV2T2.hpp` L1651-1660 and L4808-4821 (`37 00` has no class-of-device bytes), 6d6296a. Its
// device-support page has 0x30 in the T2 list of a real WF-C700N, which has multipoint. Values are
// synthetic; frames computed by hand from the upstream framing algorithm.
const T2_CLASSIC: &str = "80 in 3e 0e 01 00 00 00 05 07 00 01 30 00 4c 3c";
const GET_CLASSIC: &str = "230 out 3e 0e 00 00 00 00 02 36 00 46 3c";
const RET_CLASSIC: &str = "260 in 3e 0e 00 00 00 00 1b 37 00 01 30 32 3a 30 30 3a 30 30 3a 41 41 3a 30 30 3a 30 31 01 04 44 65 73 6b 01 75 3c";

#[tokio::test(start_paused = true)]
async fn a_device_that_lists_classic_pairing_is_asked_for_the_classic_list() {
    let text = [
        (
            "80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c",
            T2_CLASSIC,
        ),
        ("230 out 3e 0e 00 00 00 00 02 36 02 48 3c", GET_CLASSIC),
        ("260 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c", RET_CLASSIC),
    ]
    .iter()
    .fold(streams::WF_UNLISTED.to_owned(), |text, (from, to)| {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text.replace(from, to)
    });
    let mut h = start_v2(&text, wf(), None).await;
    let s = hosts_done(&mut h).await;
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: vec![PairedHost {
                name: "Desk".to_owned(),
                connected: true,
                playing: true,
            }],
            freshness: snapshot_at(260),
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
