use super::*;
use crate::headsets::models::find;

fn bytes(ask: Ask, counter: u8) -> Vec<u8> {
    let model = find(0x1532, 0x057D).unwrap();
    encode(model, ask, counter).unwrap().bytes().to_vec()
}

// Razer Synapse's own questions (derived-upstream: `evyrx/blackshark-linux` a5bb564, `captures/synapse_restart.pcap`).
#[test]
fn the_questions_are_those_of_synapse() {
    let battery = bytes(Ask::Battery, 3);
    assert_eq!(battery[..11], [7, 0, 3, 0, 0, 0, 2, 7, 0x80, 0, 0]);
    assert_eq!(battery[62..], [0x85, 0]);
    assert_eq!(battery.len(), 64);
    let charging = bytes(Ask::Charging, 2);
    assert_eq!((charging[8], charging[62]), (0x84, 0x81));
}

// The same project, `PROTOCOL.md` L95-L131.
#[test]
fn the_changes_have_the_values_of_the_sources() {
    let values = |ask| {
        let b = bytes(ask, 0);
        b[6..9 + usize::from(b[6])].to_vec()
    };
    assert_eq!(values(Ask::SetSidetone(9)), [3, 0x18, 3, 0, 3, 9]);
    assert_eq!(values(Ask::SetSleep(60)), [2, 7, 3, 0x0E, 0x10]);
    assert_eq!(values(Ask::SetPowerSaving(true)), [2, 7, 8, 0, 1]);
    assert_eq!(values(Ask::SetNoiseFilter(false)), [2, 0x18, 0x0F, 0, 0]);
    // L68-L93 there: bit 7 is minus.
    let gains_in = [1, -1, -3, -6, 6, 0, 0, 0, 0, 2];
    let sent = values(Ask::SetBands(gains_in));
    assert_eq!(
        sent,
        [12, 0x18, 1, 0, 1, 1, 0x81, 0x83, 0x86, 6, 0, 0, 0, 0, 2]
    );
    assert_eq!(gains(&sent[3..]), Some(gains_in));
    assert_eq!(gains(&[0, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    assert_eq!(gains(&sent[3..14]), None);
}

#[test]
fn nothing_else_makes_a_frame() {
    let model = find(0x1532, 0x057D).unwrap();
    let loud = Ask::SetBands([0, 0, 0, 0, 7, 0, 0, 0, 0, 0]);
    for ask in [
        Ask::SetSidetone(16),
        Ask::SetSleep(0),
        Ask::SetSleep(15),
        loud,
    ] {
        assert!(encode(model, ask, 0).is_err(), "{ask:?}");
    }
    assert!(encode(find(0x1532, 0x0565).unwrap(), Ask::Battery, 0).is_err());
    // The presets, whose names differ between the sources; the bands with the values of a switch; another report; a wrong sum; bytes behind the values.
    let good = bytes(Ask::SetNoiseFilter(true), 0);
    for (at, value) in [
        (8, 0x00),
        (8, 0x01),
        (7, 0x00),
        (0, 2),
        (10, 2),
        (30, 1),
        (6, 1),
    ] {
        let mut bad = good.clone();
        bad[at] = value;
        assert!(check(&bad).is_err(), "{at} {value}");
        bad[62] = total(&bad);
        assert!(check(&bad).is_err(), "{at} {value}");
    }
}

#[test]
fn every_command_rests_on_a_source() {
    for s in SENT {
        assert_eq!(s.basis.lacks(id(s.command)), None, "{}", s.name);
    }
}
