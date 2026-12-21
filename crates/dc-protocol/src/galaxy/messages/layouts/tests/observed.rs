//! Frames logged from real earbuds by another project, where they settle what the sources dispute.
//
// provenance: observed: matthewbpt/headphone-bridge (MIT or Apache-2.0, Copyright (c) 2026 Matthew
// Tompsett), commit e0af0c874141ed715eb6491fb80c1ed91ccb2659, `crates/fixtures/galaxy-buds4-pro/`,
// Galaxy Buds4 Pro (SM-R640), Linux. Read 2026-12-21. The file is named per frame. Firmware R640XXU0AZD2,
// except capture-3.frames, which was logged by hmarquez-solutions/omarchy-buds (74fde21,
// `tests/fixtures/buds4pro-capture-3.log`) and says only status revision 4.

use super::*;

fn status(hex: &str) -> ExtendedStatus {
    let frame = decode_frame(Framing::Standard, &bytes(hex)).unwrap();
    assert_eq!(frame.id, 0x61);
    extended(model(GalaxyModelId::Buds4Pro), &frame.payload)
}

// capture-3.frames, 2026-09-13T13:26:47.207Z: the right earbud is in the case (wear 0x13), and the
// 0x60 pushes of the same log give charging 0x04 whenever it charges there. Byte 43 is 0x04.
#[test]
fn a_buds4_pro_in_its_case_is_charging() {
    let s = status(
        "fd410061040d6461010113640003ff220200670167010300049900020410010000001102000000000000000100000004000001000101000000ff010100000000000113abdd",
    );
    assert_eq!(
        s.wear,
        Present(Wear {
            left: WearState::Wearing,
            right: WearState::Case,
        })
    );
    assert_eq!(s.case, Present(100));
    assert_eq!(
        s.charging,
        Present(Charging {
            left: false,
            right: true,
            case: false,
        })
    );
}

// real-equalizer.frames, 2026-10-18: both worn. Byte 42, where BudsLink looks, is 1, which would be a
// charging case that the same message gives no level for.
#[test]
fn a_worn_buds4_pro_is_not_charging() {
    let s = status(
        "fd414061040d0d12010111000000ff230100670167010200049900030410000000001102000000000000000000000100000001000101000000ff0101000000010001472fdd",
    );
    assert_eq!(
        s.wear,
        Present(Wear {
            left: WearState::Wearing,
            right: WearState::Wearing,
        })
    );
    assert_eq!(
        s.charging,
        Present(Charging {
            left: false,
            right: false,
            case: false,
        })
    );
}

// real-nc-level-set.frames, 2026-10-12 (galaxy/captures/buds4_pro_anc_level.txt): each write is the
// frame that was sent, and its answer confirms the level it names and no other.
#[test]
fn the_buds4_pro_noise_cancelling_level_is_acknowledged() {
    let m = model(GalaxyModelId::Buds4Pro);
    let lines: Vec<(&str, Vec<u8>)> = include_str!("../../../captures/buds4_pro_anc_level.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let (dir, hex) = line.split_once(' ').unwrap().1.split_once(' ').unwrap();
            (dir, bytes(&hex.replace(' ', "")))
        })
        .collect();
    let levels = [4, 3, 2, 3, 4, 0, 4];
    assert_eq!(lines.len(), 2 * levels.len());
    for (level, pair) in levels.into_iter().zip(lines.chunks(2)) {
        assert_eq!((pair[0].0, pair[1].0), ("out", "in"));
        let request = Request::SetAncLevel(level);
        let sent = request.frame(m).unwrap();
        assert_eq!(encode(Framing::Standard, &sent).unwrap(), pair[0].1);
        let ack = decode_frame(Framing::Standard, &pair[1].1).unwrap();
        assert_eq!(ack.id, 0x42);
        let (named, value) = ack.payload.split_first().unwrap();
        assert!(request.acknowledged_by(m, *named, value), "level {level}");
        assert!(!Request::SetAncLevel(1).acknowledged_by(m, *named, value));
    }
}

// provenance: observed: galaxy/captures/buds2_ambient_level.txt (the same project, a real Galaxy Buds2,
// status revision 11, macOS, 2026-10-17). The status carries the level, and each answer confirms the
// level it names and no other.
#[test]
fn the_buds2_ambient_level_is_reported_and_acknowledged() {
    let m = model(GalaxyModelId::Buds2);
    let frames: Vec<Vec<u8>> = include_str!("../../../captures/buds2_ambient_level.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| bytes(&line.splitn(3, ' ').nth(2).unwrap().replace(' ', "")))
        .collect();
    let (attach, writes) = frames.split_first().unwrap();
    let attach = decode_frame(Framing::Standard, attach).unwrap();
    let s = extended(m, &attach.payload);
    assert_eq!(s.noise_control, Present(NoiseControl::Ambient));
    assert_eq!(s.ambient_level, Present(1));
    let levels = [2, 1, 0, 1, 2, 1];
    assert_eq!(writes.len(), 2 * levels.len());
    for (level, pair) in levels.into_iter().zip(writes.chunks(2)) {
        let request = Request::SetAmbientLevel(level);
        let sent = request.frame(m).unwrap();
        assert_eq!(encode(Framing::Standard, &sent).unwrap(), pair[0]);
        let ack = decode_frame(Framing::Standard, &pair[1]).unwrap();
        assert_eq!(ack.id, 0x42);
        let (named, value) = ack.payload.split_first().unwrap();
        for other in 0..=2 {
            assert_eq!(
                Request::SetAmbientLevel(other).acknowledged_by(m, *named, value),
                other == level
            );
        }
    }
}
