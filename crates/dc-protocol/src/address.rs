//! How a Bluetooth LE advert says which paired device it belongs to.

use crate::model::Uuid128;

/// Where a maker's advert has the address that the device is paired under. Nothing else (a name, a part of an address) makes
/// an advert the paired device's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressClaim {
    /// The manufacturer data of this company begins with it.
    Starts(u16),
    /// QCY: the data of company `521C`, at least 20 bytes, has it mixed at 11 to 16, or the other earbud's at 18 to 23.
    ///
    /// derived-upstream: PairFree 67877f47, `docs/qcy/PROTOCOL.md` section 2 (`Devicebind.refreshInfoFromAVData` of QCY
    /// 4.0.7); hamidriaz1998/qcy bf2ffa8 `protocol.go` and Samakz777/qcy-pc 90c67ed read the same from their own earbuds.
    Qcy,
    /// TOZO: the data is the address, the product's number and the letters `WR` or `WOER`. The first two bytes of the
    /// address stand where the company's number should be. Its charging case is told apart by the byte after `WR`.
    ///
    /// derived-upstream: PairFree 67877f47, `docs/tozo/PROTOCOL.md` section 2 (`BleScanner.parseTozo` of TOZO 5.5.2);
    /// vvr3ddy/tozo-eq 4908681 `docs/PROTOCOL.md` section 1 has the same from an Open `EarRing`.
    Tozo,
}

const QCY_COMPANY: u16 = 0x521C;
const QCY_LEAST: usize = 20;
/// The batch that TOZO's charging cases have. A case adverts like its earbuds and has the same two characteristics.
const TOZO_CASE_FIRST: u8 = 0x09;
const TOZO_CASE_LAST: u8 = 0x0C;

impl AddressClaim {
    /// Whether manufacturer data `data` of `company` names `classic`, the address as it is written.
    #[must_use]
    pub fn names(self, company: u16, data: &[u8], classic: [u8; 6]) -> bool {
        match self {
            Self::Starts(ours) => company == ours && data.get(..6) == Some(&classic[..]),
            Self::Qcy => {
                let [one, two, three, four, five, six] = classic;
                let mixed = [two, one, three, six, five, four];
                let at = |from: usize| data.get(from..from.saturating_add(6)) == Some(&mixed[..]);
                company == QCY_COMPANY && data.len() >= QCY_LEAST && (at(11) || at(18))
            }
            Self::Tozo => {
                let [first, second, rest @ ..] = classic;
                let mark = data.get(5..).unwrap_or(&[]);
                company == u16::from_le_bytes([first, second])
                    && data.get(..4) == Some(&rest[..])
                    && (mark.starts_with(b"WR") || mark.starts_with(b"WOER"))
                    && !matches!(mark, [b'W', b'R', TOZO_CASE_FIRST..=TOZO_CASE_LAST, ..])
            }
        }
    }
}

/// A characteristic beside the two of a Bluetooth LE link, for makers that keep a value on one of its own.
///
/// The link has one stream each way. What this characteristic tells goes into it as `tag`, the length and the value. `tag` with
/// length 0 asks for the value; with a length it writes what follows. The tag must not begin a message of the link itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aside {
    /// The characteristic.
    pub uuid: Uuid128,
    /// The byte before what it tells.
    pub tag: u8,
}

/// What is asked of an [`Aside`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsideAsk<'a> {
    /// Its value.
    Read,
    /// To take this value.
    Write(&'a [u8]),
}

/// Where a chunk that is to be sent goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route<'a> {
    /// To this characteristic of its own. A device that does not have it gets nothing.
    Aside(Aside, AsideAsk<'a>),
    /// To the link's own characteristic.
    Link,
    /// Nowhere: it begins like one for an [`Aside`], and its length does not fit.
    Nowhere,
}

/// Where `chunk` goes on a link whose model can have `asides`, whether the device has them or not.
#[must_use]
pub fn route<'a>(asides: &[Aside], chunk: &'a [u8]) -> Route<'a> {
    let tag = chunk.first();
    match asides.iter().find(|a| Some(&a.tag) == tag) {
        None => Route::Link,
        Some(aside) => aside
            .asked(chunk)
            .map_or(Route::Nowhere, |ask| Route::Aside(*aside, ask)),
    }
}

impl Aside {
    /// What the link carries when this characteristic tells `value`; `None` for a value that is too long.
    #[must_use]
    pub fn told(&self, value: &[u8]) -> Option<Vec<u8>> {
        let mut chunk = vec![self.tag, u8::try_from(value.len()).ok()?];
        chunk.extend(value);
        Some(chunk)
    }

    /// What `chunk`, which is to be sent, asks of this characteristic; `None` when it is not for it.
    #[must_use]
    pub fn asked<'a>(&self, chunk: &'a [u8]) -> Option<AsideAsk<'a>> {
        let [tag, len, value @ ..] = chunk else {
            return None;
        };
        if *tag != self.tag || usize::from(*len) != value.len() {
            return None;
        }
        Some(match value {
            [] => AsideAsk::Read,
            value => AsideAsk::Write(value),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAIRED: [u8; 6] = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
    const OTHER: [u8; 6] = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x00];

    // observed by others: Samakz777/qcy-pc 90c67ed, tests/test_protocol.py, `test_real_advert_from_ht05`: the advert of a real
    // HT05, in which its author put these made-up addresses.
    #[test]
    fn a_real_qcy_advert_names_its_earbuds() {
        let data = [
            0x4D, 0x41, 0x13, 0x00, 0x6E, 0x41, 0x44, 0x00, 0x4F, 0xE2, 0xEF, 0xBB, 0xAA, 0xCC,
            0xFF, 0xEE, 0xDD, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let qcy = AddressClaim::Qcy;
        assert!(qcy.names(0x521C, &data, PAIRED));
        assert!(!qcy.names(0x521C, &data, OTHER));
        assert!(!qcy.names(0x004C, &data, PAIRED), "another company");
        assert!(!qcy.names(0x521C, &data[..19], PAIRED), "too short");
        // the second earbud's, from the layout
        let mut second = [0; 24];
        second[18..].copy_from_slice(&data[11..17]);
        assert!(qcy.names(0x521C, &second, PAIRED));
        assert!(!qcy.names(0x521C, &[0; 24], PAIRED));
    }

    // derived-upstream: vvr3ddy/tozo-eq 4908681, docs/PROTOCOL.md section 1: `FF <mac:6> <id:1> "WR" [<batch:1>]` or
    // `… "WOER"`; `B3` is the Open EarRing. The address is made up.
    #[test]
    fn a_tozo_advert_begins_with_the_address_where_the_company_should_be() {
        let tozo = AddressClaim::Tozo;
        let company = 0xBBAA;
        let with = |end: &[u8]| [&PAIRED[2..], &[0xB3], end].concat();
        assert!(tozo.names(company, &with(b"WR\x0E"), PAIRED));
        assert!(tozo.names(company, &with(b"WOER"), PAIRED));
        assert!(!tozo.names(company, &with(b"WR"), OTHER));
        assert!(!tozo.names(0x07E0, &with(b"WR"), PAIRED));
        assert!(!tozo.names(company, &with(b"XX"), PAIRED));
        assert!(!tozo.names(company, &PAIRED[2..], PAIRED));
    }

    // derived-upstream: PairFree 67877f47, docs/tozo/PROTOCOL.md section 11 (`TozoBleDevice.getDeviceType`): the case adverts
    // like the earbuds, with a batch of 09 to 0C (the AeroSound6 Pro is `0D0E`, its case `0D09`), and has the same two
    // characteristics.
    #[test]
    fn a_tozo_charging_case_is_not_its_earbuds() {
        let advert = |batch| [&PAIRED[2..], &[0x0D], b"WR", &[batch]].concat();
        for batch in 0x09..=0x0C {
            assert!(!AddressClaim::Tozo.names(0xBBAA, &advert(batch), PAIRED));
        }
        for batch in [0x00, 0x0D, 0x0E] {
            assert!(AddressClaim::Tozo.names(0xBBAA, &advert(batch), PAIRED));
        }
    }

    #[test]
    fn data_that_starts_with_the_address_counts_for_its_company_only() {
        let edifier = AddressClaim::Starts(0x07E0);
        let data = [&PAIRED[..], &[0x64]].concat();
        assert!(edifier.names(0x07E0, &data, PAIRED));
        assert!(!edifier.names(0x07E1, &data, PAIRED));
        assert!(!edifier.names(0x07E0, &data, OTHER));
        assert!(!edifier.names(0x07E0, &data[..5], PAIRED));
    }

    // The layout is ours; no maker's.
    #[test]
    fn what_a_characteristic_of_its_own_tells_goes_through_the_link() {
        let battery = Aside {
            uuid: Uuid128([8; 16]),
            tag: 8,
        };
        assert_eq!(battery.told(&[95, 95, 0]), Some(vec![8, 3, 95, 95, 0]));
        assert_eq!(battery.told(&[0; 256]), None);
        assert_eq!(battery.asked(&[8, 0]), Some(AsideAsk::Read));
        assert_eq!(battery.asked(&[8, 2, 1, 7]), Some(AsideAsk::Write(&[1, 7])));
        for other in [&[0xFF, 3, 0xFE, 1, 9][..], &[8, 2, 1], &[8], &[], &[9, 0]] {
            assert_eq!(battery.asked(other), None, "{other:?}");
        }
    }

    // Which of them the device really has does not matter here: what is meant for one must never reach the link's own
    // characteristic, where the same bytes would be another message.
    #[test]
    fn a_chunk_for_a_characteristic_of_its_own_goes_there_or_nowhere() {
        let aside = |tag| Aside {
            uuid: Uuid128([tag; 16]),
            tag,
        };
        let asides = [aside(7), aside(8), aside(0x0D)];
        assert_eq!(
            route(&asides, &[8, 0]),
            Route::Aside(asides[1], AsideAsk::Read)
        );
        assert_eq!(
            route(&asides, &[0x0D, 2, 1, 7]),
            Route::Aside(asides[2], AsideAsk::Write(&[1, 7]))
        );
        for wrong in [
            &[8][..],
            &[8, 1],
            &[0x0D, 2, 1],
            &[0x0D, 2, 1, 7, 9],
            &[7, 0, 0],
        ] {
            assert_eq!(route(&asides, wrong), Route::Nowhere, "{wrong:?}");
        }
        for item in [&[0xFF, 3, 0xFE, 1, 9][..], &[0xFF, 8], &[]] {
            assert_eq!(route(&asides, item), Route::Link, "{item:?}");
        }
        for plain in [&[8, 0][..], &[7], &[0x0D, 2, 1, 7], &[0x0D, 9]] {
            assert_eq!(route(&[], plain), Route::Link, "{plain:?}");
        }
    }
}
