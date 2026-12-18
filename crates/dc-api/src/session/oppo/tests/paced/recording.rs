//! A recording replays true: the frames of a session, masked as `dcx record` masks them, played
//! back to the same session. Lockstep replay compares every byte the session writes, so an answer
//! the masking changed on one side only, or a request it made unanswerable, is a mismatch.
//!
//! The replay runs on the clock of the recording: a time answer (`0x8500`) carries the seconds at
//! which it was given, so a replay on another clock writes another time.

use dc_protocol::oppo::scrub::OppoScrubber;
use dc_protocol::sony::scrub::ScrubRules;

use super::*;

/// `lines` masked, each direction with its own scrubber, as a fixture text.
fn recorded(lines: &[WireLine]) -> String {
    let rules = || ScrubRules {
        address: [0x02, 0x00, 0x00, 0x00, 0x00, 0x07],
        names: vec![b"Desk Laptop".to_vec()],
    };
    let mut scrubbers = [OppoScrubber::new(rules()), OppoScrubber::new(rules())];
    let mut text = String::from(
        "# provenance: derived-private\n# address: 02:00:00:00:00:01\n# name: Studio Cans\n",
    );
    for (t, dir, bytes) in lines {
        let masked = scrubbers[usize::from(*dir)].push(bytes);
        assert_eq!(masked.unmasked, 0);
        let word = if *dir == 0 { "out" } else { "in" };
        let _ = writeln!(text, "{t} {word} {}", hex_of(&masked.bytes));
    }
    text
}

/// No address or name of the exchange is in `text`.
fn holds_nothing_personal(text: &str, personal: &[&[u8]]) {
    for p in personal {
        assert!(!text.contains(&hex_of(p)), "{p:02x?} in\n{text}");
    }
}

fn pushes() -> Vec<(u64, Vec<u8>)> {
    let mut diagnostic = vec![0xF4];
    diagnostic.extend(br#"{"cmd":"log \"Min\"","mac":"AA:BB:CC:DD:EE:FF"}"#);
    let mut connected = vec![0xF2, 0x01, 0x21, 0x00, 0x00, 0x00, 0x00, 0x02];
    connected.extend(b"Pocket Phone");
    let mut hosts = vec![0x06];
    hosts.extend(&HOSTS_LIST[1..]);
    vec![
        (5, raw(0x0500, 0x20, &[0xAC, 0x01, 0x00, 0x00])),
        (8000, raw(0x050C, 0x21, &[0x01])),
        (8100, raw(0x051C, 0x22, &[])),
        (8200, raw(0x051D, 0x23, &[0x02])),
        (8300, raw(0x0204, 0x24, &connected)),
        (8400, raw(0x0204, 0x25, &diagnostic)),
        (8500, raw(0x0204, 0x26, &[0xF4, b'M', b'i', b'n'])),
        (8600, raw(0x0204, 0x27, &hosts)),
        (8700, raw(0x0601, 0x28, &[0x09])),
        (9000, raw(0x0500, 0x29, &[])),
        (9100, raw(0x0204, 0xFF, &[0x01, 0x01, 0x01, 0x2A])),
    ]
}

const PERSONAL: [&[u8]; 5] = [
    b"Desk Laptop",
    b"Pocket Phone",
    b"Min",
    b"AA:BB:CC",
    &[0x21, 0x00, 0x00, 0x00, 0x00, 0x02],
];

// Both kinds of session, with every request of the earbuds and the paced init's batch (and the same
// without it): the masked recording has every answer, holds nothing personal, and replays with no
// mismatch to the values the earbuds gave.
#[tokio::test(start_paused = true)]
async fn a_paced_recording_with_every_answer_replays_true() {
    for bitmap in [&BITMAP_BATCH, &BITMAP_ALONE] {
        let mut buds = Buds::nord4(bitmap);
        buds.pushes = pushes();
        let live = paced(buds, NORD4, None);
        live.at(10_000).await;
        let earlier = live.snapshot();
        let lines = live.wire.lock().unwrap().clone();
        let answers = |command: u16| {
            live.all_writes()
                .iter()
                .filter(|w| w.command == command)
                .count()
        };
        assert_eq!(
            [0x8500, 0x850C, 0x851C, 0x851D, 0x8204, 0x8601].map(answers),
            [2, 1, 1, 1, 3, 1]
        );
        let text = recorded(&lines);
        holds_nothing_personal(&text, &PERSONAL);
        // the model the first link named, so the replay is paced too
        let h = start_after(earlier.clone(), &text, None).await;
        h.at(10_000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
        let s = h.state.borrow().clone();
        assert!(matches!(s.link, LinkState::Connected { .. }));
        assert_eq!(s.firmware, earlier.firmware);
        assert_eq!(
            part_battery(&s, Part::Left),
            part_battery(&earlier, Part::Left)
        );
        let (o, before) = (s.oppo.as_ref().unwrap(), earlier.oppo.as_ref().unwrap());
        assert_eq!(o.noise_control, before.noise_control);
        assert_eq!(o.gestures, before.gestures);
        assert_eq!(o.hearing_profile, before.hearing_profile);
        let Reading::Value { value: hosts, .. } = &o.hosts else {
            panic!("{:?}", o.hosts);
        };
        assert_eq!(hosts[0].name, "***********");
    }
}

#[tokio::test(start_paused = true)]
async fn a_lockstep_recording_with_every_answer_replays_true() {
    let mut buds = Buds::nord4(&BITMAP_BATCH);
    buds.pushes = pushes();
    let live = paced(buds, "Studio Cans", None);
    live.at(10_000).await;
    assert!(live.requests().iter().all(|w| w.command != 0x012F));
    let lines = live.wire.lock().unwrap().clone();
    let text = recorded(&lines);
    holds_nothing_personal(&text, &PERSONAL);
    let h = start(&text, None).await;
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    let s = h.state.borrow().clone();
    assert_eq!(s.model, Some("Nord Buds 4"));
    // the last push came through: every answer before it had gone out
    assert_eq!(
        part_battery(&s, Part::Left),
        &value(battery(42, false), live_at(9100))
    );
}

// The dual connection push (code `06`) is decoded and not answered; the connected devices push
// (`F2`) is answered and changes no reading. Both are `0x0204`, on either session.
#[tokio::test(start_paused = true)]
async fn of_the_0204_pushes_06_is_decoded_and_f2_answered() {
    for name in [NORD4, "Studio Cans"] {
        let mut buds = Buds::nord4(&BITMAP_BATCH);
        let mut push = vec![0x06, 0x01];
        // one device: 02:00:00:00:00:22 reversed, len 3 + 5, state 02, flags 00, "Phone"
        push.extend([0x22, 0x00, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x05]);
        push.extend(b"Phone");
        buds.pushes = vec![
            (8000, raw(0x0204, 0x31, &push)),
            (9000, raw(0x0204, 0x32, &[0xF2, 0x01, 0x02])),
        ];
        let h = paced(buds, name, None);
        h.at(8500).await;
        let s = h.snapshot();
        let Reading::Value {
            value: hosts,
            freshness,
        } = &s.oppo.as_ref().unwrap().hosts
        else {
            panic!("{name}: {s:?}");
        };
        assert_eq!((hosts.len(), hosts[0].name.as_str()), (1, "Phone"));
        assert_eq!(*freshness, live_at(8000));
        h.at(9500).await;
        assert_eq!(h.snapshot(), s, "{name}");
        let answers: Vec<Written> = h
            .all_writes()
            .into_iter()
            .filter(|w| w.command & 0x8000 != 0)
            .collect();
        assert_eq!(answers, [w(9000, 0x8204, 0x32, &[0x00, 0xF2])], "{name}");
    }
}
