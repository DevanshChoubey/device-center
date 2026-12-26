use super::*;
use crate::headsets::models::{MODELS, find};

fn bytes(product: u16, ask: Ask, number: u8) -> Result<Vec<u8>, Refusal> {
    encode(find(0x1532, product).unwrap(), ask, number).map(|f| f.bytes().to_vec())
}

// Typed from `docs/research/headsets/sources.md`, "Razer Barracuda" (derived-upstream: `TarikTopalovic/razer-barracuda-2.4-linux`
// cc57a8c, `FINDINGS.txt` L49-L83) and "Razer BlackShark V2 Pro (2023)" (openrazer pull request 2862, 846cc49).
#[test]
fn the_frames_are_those_of_the_sources() {
    for (product, ask, start) in [
        (
            0x053C,
            Ask::Remote(true),
            "01 80 07 50 41 0e 08 02 e1 01 00",
        ),
        (
            0x053C,
            Ask::Remote(false),
            "01 80 07 50 41 0e 08 02 e1 00 00",
        ),
        (
            0x053C,
            Ask::Read(BATTERY),
            "01 80 08 50 41 08 08 03 21 00 00 00",
        ),
        (
            0x053A,
            Ask::Read(CHARGING),
            "01 80 08 50 41 08 08 03 2a 00 00 00",
        ),
        (0x0552, Ask::Link, "01 80 06 50 41 0e 08 01 e3 00"),
        (
            0x0552,
            Ask::Write(SLEEP, 15),
            "01 80 09 50 41 08 08 04 ac 00 01 0f 00",
        ),
        (
            0x0555,
            Ask::Remote(true),
            "02 80 07 00 00 50 41 0e 00 02 e1 01 00",
        ),
        (
            0x0555,
            Ask::Write(SIDETONE, 10),
            "02 80 09 00 00 50 41 08 00 04 99 00 01 0a 00",
        ),
    ] {
        let all = bytes(product, ask, 8).unwrap();
        assert_eq!(all.len(), 64);
        let said: Vec<String> = all.iter().map(|b| format!("{b:02x}")).collect();
        assert!(said.join(" ").starts_with(start), "{ask:?}: {said:?}");
    }
}

// The checksum by its definition (CRC-16/XMODEM: "123456789" gives 31C3), and over the whole report.
#[test]
fn a_checked_report_has_its_checksum() {
    assert_eq!(crc(b"123456789"), 0x31C3);
    let mut all = bytes(0x0550, Ask::Read(BATTERY), 1).unwrap();
    let said = u16::from_le_bytes([all[3], all[4]]);
    all[3] = 0;
    all[4] = 0;
    assert_ne!(said, 0);
    assert_eq!(crc(&all), said);
}

#[test]
fn a_receiver_gets_only_what_its_model_takes() {
    for (product, ask) in [
        (0x0552, Ask::Read(SIDETONE)),
        (0x0552, Ask::Write(PRESET, 1)),
        (0x0552, Ask::Write(SLEEP, 10)),
        (0x0552, Ask::Write(BATTERY, 1)),
        (0x053C, Ask::Link),
        (0x053C, Ask::Read(SLEEP)),
        (0x053C, Ask::Write(SIDETONE, 1)),
        (0x053A, Ask::Read(PRESET)),
        (0x0584, Ask::Write(SIDETONE, 16)),
        (0x0584, Ask::Read(SIDETONE_ON)),
        (0x0555, Ask::Read(FAMILY)),
        (0x0555, Ask::Write(FAMILY, 2)),
        (0x0555, Ask::Write(FAMILY_ASKED, 1)),
        (0x0555, Ask::Write(PRESET, 0xFA)),
        (0x1014, Ask::Remote(true)),
        (0x1014, Ask::Remote(false)),
        (0x1014, Ask::Read(BATTERY)),
        (0x0555, Ask::Write(SIDETONE, 11)),
        (0x0565, Ask::Remote(true)),
    ] {
        assert!(bytes(product, ask, 1).is_err(), "{product:04x} {ask:?}");
    }
}

#[test]
fn what_is_never_sent_is_refused_on_every_receiver() {
    for list in LISTS {
        for n in NEVER_SENT
            .iter()
            .filter(|n| n.only.is_none_or(|p| list.products.contains(&p)))
        {
            for number in [n.number.unwrap_or(0x0D), n.number.unwrap_or(0xE1) | WRITE] {
                let mut all = build(list.pack, LINK, Ask::Remote(true), 1).unwrap();
                let at = list.pack.start();
                all[at + 2] = n.group;
                all[at + 5] = number;
                if list.pack == Pack::Checked {
                    all[3] = 0;
                    all[4] = 0;
                    let [low, high] = crc(&all).to_le_bytes();
                    all[3] = low;
                    all[4] = high;
                }
                assert_eq!(check(list, &all), Err(Refusal::NeverSent(n.why)));
            }
        }
        // A bare command: restart, chip registers, memory.
        for outer in [0x41, 0x42, 0x43, 0x44, 0xC2, 0xD1, 0xD2] {
            let mut all = build(list.pack, LINK, Ask::Remote(true), 1).unwrap();
            all[1] = outer;
            assert!(check(list, &all).is_err());
        }
    }
}

#[test]
fn every_number_rests_on_a_source_and_every_model_has_a_list() {
    for list in LISTS {
        assert!(
            list.remote
                .is_none_or(|b| b.lacks(u16::from(REMOTE)).is_none())
        );
        assert!(
            list.link
                .is_none_or(|(id, b)| b.lacks(u16::from(id)).is_none())
        );
        for s in list.sent {
            assert_eq!(s.basis.lacks(u16::from(s.id)), None, "{}", s.name);
        }
    }
    let ours = |m: &&Model| matches!(m.family, Family::RazerRemote | Family::RazerTells);
    for m in MODELS.iter().filter(ours) {
        for product in m.products {
            assert!(
                LISTS.iter().any(|l| l.products.contains(product)),
                "{}",
                m.name
            );
        }
        assert_eq!(list(m).unwrap().pack.report(), m.report, "{}", m.name);
    }
}

// `02 80 LL CC CC`, then `50 41 0E SEQ 01 E6` (derived-upstream: `Sapd/HeadsetControl` 580e62d,
// `razer_blackshark_v2_pro_ps.hpp`).
#[test]
fn a_v2_pro_for_playstation_is_only_asked_for_its_link() {
    let all = bytes(0x1014, Ask::Link, 5).unwrap();
    assert_eq!(all[..3], [2, 0x80, 6]);
    assert_eq!(all[5..12], [0x50, 0x41, 0x0E, 5, 1, 0xE6, 0]);
    let list = LISTS.iter().find(|l| l.products == [0x1014]).unwrap();
    let on = build(list.pack, STATE, Ask::Remote(true), 1).unwrap();
    assert!(matches!(check(list, &on), Err(Refusal::NeverSent(_))));
}
