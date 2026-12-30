//! What a device must look like, and what may go to it, on every system that shows its report descriptor.

use dc_protocol::headsets::descriptor::Descriptor;
use dc_protocol::input::{Channel, Family, Model, keys_not_known, mchose_he, sends_keys_too};

use super::{Interface, Layout};

/// From here on a usage page is the maker's own.
const OWN_PAGES: u16 = 0xFF00;

/// Validate both screen reports and require vendor collections alone. Never accept the more permissive
/// match that lets a mixed keyboard interface appear in a diagnostic list.
pub(super) fn check_screen(
    model: &Model,
    descriptor: Option<&[u8]>,
) -> Result<(), super::HidError> {
    let Some(d) = descriptor.and_then(dc_protocol::headsets::descriptor::parse) else {
        return Err(super::HidError::NotTheListedInterface);
    };
    if !only_the_makers(&d) || !has_listed(model, &d) {
        return Err(super::HidError::NotTheListedInterface);
    }
    Ok(())
}

/// Whether the descriptor has the listed collection and the listed reports, and nothing beside them where that matters.
fn has_the_report(model: &Model, d: &Descriptor) -> bool {
    has_listed(model, d) && (only_the_makers(d) || !must_be_alone(model))
}

/// Whether the descriptor has the listed collection, and the listed reports.
fn has_listed(model: &Model, d: &Descriptor) -> bool {
    d.collections
        .iter()
        .any(|c| (c.page, c.usage) == model.usage)
        && match model.channel {
            Channel::Feature(len) => has_feature(d, len),
            Channel::Numbered(reports) => reports.iter().all(|r| has_numbered(d, r.0, r.1)),
            Channel::Both { feature, output } => {
                has_feature(d, feature) && has_output(d, 0, output)
            }
            Channel::Interrupt { reports, .. } => reports.iter().all(|r| has_output(d, r.0, r.1)),
            Channel::Commands {
                feature, reports, ..
            } => {
                (feature == 0 || has_numbered(d, 1, feature.saturating_sub(1)))
                    && reports.iter().all(|r| has_output(d, r.0, r.1))
            }
            Channel::Fetched { report, .. } => has_output(d, report.0, report.1),
        }
}

/// Whether `model` is opened only when nothing but the maker's collections is on its interface. Feature reports are asked
/// for one by one, so what is typed does not come with them; of an MCHOSE mouse no source shows every interface.
fn must_be_alone(model: &Model) -> bool {
    match model.channel {
        Channel::Feature(_) => matches!(model.family, Family::Mchose | Family::Lamzu),
        // The movement of the mouse comes through that interface of a Model O 3, and its keys through another one.
        Channel::Numbered(_) => model.family != Family::Glorious,
        Channel::Both { .. }
        | Channel::Interrupt { .. }
        | Channel::Commands { .. }
        | Channel::Fetched { .. } => true,
    }
}

/// What the interface `number` with this descriptor says of itself.
pub(super) fn layout(number: u8, d: &Descriptor) -> Layout {
    Layout {
        number,
        collections: d.collections.iter().map(|c| (c.page, c.usage)).collect(),
    }
}

/// Whether the descriptor of an interface is that of `model`: with the listed reports, and nothing that is typed beside
/// them. One that sends keys, too, or of which that is not known, is found also with them, so that a report can say so
/// ([`sends_keys_too`]); it is not opened then ([`keys_come_along`]).
pub(super) fn is_the_listed_one(model: &Model, d: &Descriptor) -> bool {
    // The settings of these are on no page of a maker's: everything in the descriptor is looked at.
    if model.family == Family::MchoseHe {
        return mchose_he::is_its_interface(d);
    }
    has_the_report(model, d) || (sends_keys_too(model) && has_listed(model, d))
}

/// Whether `interface` must not be opened by this program, because keys come with its settings. Where that is not known,
/// its descriptor says it.
#[cfg(any(test, target_os = "linux", target_os = "macos"))]
pub(super) fn keys_come_along(interface: &Interface) -> bool {
    let layout = interface.layout.as_ref();
    let alone = layout.is_some_and(|l| {
        !l.collections.is_empty() && l.collections.iter().all(|c| c.0 >= OWN_PAGES)
    });
    sends_keys_too(interface.model) && !(keys_not_known(interface.model) && alone)
}

/// Whether the descriptor has the maker's collection of `model` with its reports, whatever else is beside it. For a
/// device that is not opened by it.
#[cfg(target_os = "linux")]
pub(super) fn has_the_makers_collection(model: &Model, d: &Descriptor) -> bool {
    let there = d
        .collections
        .iter()
        .any(|c| (c.page, c.usage) == model.usage && c.page >= OWN_PAGES);
    let Channel::Interrupt { reports, .. } = model.channel else {
        return false;
    };
    there && reports.iter().all(|r| has_output(d, r.0, r.1))
}

fn only_the_makers(d: &Descriptor) -> bool {
    d.collections.iter().all(|c| c.page >= OWN_PAGES)
}

fn has_feature(d: &Descriptor, length: usize) -> bool {
    d.features.iter().any(|f| f.id == 0 && f.len() == length)
}

fn has_numbered(d: &Descriptor, number: u8, length: usize) -> bool {
    d.features
        .iter()
        .any(|f| (f.id, f.len()) == (number, length))
}

fn has_output(d: &Descriptor, number: u8, length: usize) -> bool {
    d.outputs
        .iter()
        .any(|o| (o.id, o.len()) == (number, length))
}

/// An input report as [`Channel::Interrupt`] has it. The systems leave the number out when there is none, and an
/// answer that did not come is empty.
pub(super) fn answer_with_number(reports: &[(u8, usize)], report: Option<Vec<u8>>) -> Vec<u8> {
    let Some(mut report) = report else {
        return Vec::new();
    };
    if reports.iter().all(|r| r.0 == 0) {
        report.insert(0, 0);
    }
    report
}

#[cfg(test)]
mod tests {
    use dc_protocol::headsets::descriptor;

    use super::*;

    /// The configuration interface of an Apex 3 TKL. derived-upstream: gorkemgun/apex-3-tkl `2246f1c3`,
    /// `apex3_tkl/device.py` 20-23.
    const APEX: [u8; 37] = [
        0x06, 0xC0, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x06, 0xC1, 0xFF, 0x15, 0x00, 0x26, 0xFF, 0x00,
        0x75, 0x08, 0x09, 0xF0, 0x95, 0x40, 0x81, 0x02, 0x09, 0xF1, 0x95, 0x40, 0x91, 0x02, 0x09,
        0xF2, 0x96, 0x00, 0x01, 0xB1, 0x02, 0xC0,
    ];

    #[test]
    fn a_device_with_two_kinds_needs_both_and_nothing_that_is_typed() {
        let model = dc_protocol::input::find(0x1038, 0x1622).unwrap();
        let fits = |bytes: &[u8]| has_the_report(model, &descriptor::parse(bytes).unwrap());
        assert!(fits(&APEX));
        let mut other = APEX;
        // Another length of the feature report, then of the output report.
        other[32] = 2;
        assert!(!fits(&other));
        other = APEX;
        other[26] = 0x20;
        assert!(!fits(&other));
        // A keyboard collection on the same interface.
        let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
        assert!(!fits(&[&APEX[..], &keys].concat()));
    }

    // Synthetic vendor collection with the report counts in Ven0m0/steelseriesgg-rs 15572915,
    // src/devices/hid_reports.rs L1615-L1742, and milescoviello/apex-oled 192b519a README.md L21-L57.
    #[test]
    fn screen_needs_both_reports_without_changing_the_key_channel() {
        for (id, count) in [(0x1628, 644u16), (0x1640, 642)] {
            let model = dc_protocol::input::find(0x1038, id).unwrap();
            let screen = dc_protocol::input::unread::screen_model(model).unwrap();
            let mut reports = APEX;
            reports[32..34].copy_from_slice(&count.to_le_bytes());
            assert!(check_screen(screen, Some(&reports)).is_ok());
            assert!(check_screen(screen, None).is_err());
            let typed = [&reports[..], &KEYS].concat();
            assert!(check_screen(screen, Some(&typed)).is_err());
            for at in [1, 4, 26, 32] {
                let mut wrong = reports;
                wrong[at] ^= 1;
                assert!(check_screen(screen, Some(&wrong)).is_err());
            }
            reports[if id == 0x1628 { 26 } else { 32 }] ^= 1;
            assert!(is_the_listed_one(
                model,
                &descriptor::parse(&reports).unwrap()
            ));
        }
    }

    /// Two collections as `aipno/mchose-linux` `6711102e` `docs/PROTOCOL.md` 1 has them of a K7 Ultra: FF0B, which is for the
    /// firmware, and FF01 with the feature reports 11 (20 bytes) and 12 (64).
    const K7: [u8; 43] = [
        0x06, 0x0B, 0xFF, 0x0A, 0x04, 0x01, 0xA1, 0x01, 0x85, 0x2A, 0x75, 0x08, 0x95, 0x3C, 0x09,
        0x01, 0xB1, 0x02, 0xC0, 0x06, 0x01, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x11, 0x95, 0x14,
        0x09, 0x02, 0xB1, 0x02, 0x85, 0x12, 0x95, 0x40, 0x09, 0x03, 0xB1, 0x02, 0xC0,
    ];
    const KEYS: [u8; 7] = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];

    #[test]
    fn an_mchose_mouse_is_not_opened_where_keys_come_along() {
        let fits = |ids: (u16, u16), bytes: &[u8]| {
            let model = dc_protocol::input::find(ids.0, ids.1).unwrap();
            has_the_report(model, &descriptor::parse(bytes).unwrap())
        };
        let k7 = &K7[..];
        assert!(fits((0x3837, 0x1001), k7));
        assert!(!fits((0x3837, 0x1001), &[k7, &KEYS].concat()));
        // Another length of the short report, and the collection of a G3 or a V3 mouse under this id.
        let mut other = K7;
        other[29] = 0x15;
        assert!(!fits((0x3837, 0x1001), &other));
        // `Wangpinglan/mchose-linux` `5f5ad5fa` `PROTOCOL.md` 224: the interface of a 4K receiver of an A5.
        let a5 = [
            0x06, 0xFF, 0xFF, 0x09, 0x00, 0xA1, 0x01, 0x09, 0x00, 0x15, 0x00, 0x25, 0x01, 0x75,
            0x08, 0x95, 0x40, 0xB1, 0x02, 0xC0,
        ];
        assert!(!fits((0x3837, 0x1001), &a5));
        assert!(fits((0x2023, 0xF015), &a5));
        assert!(!fits((0x2023, 0xF015), &[&a5[..], &KEYS].concat()));
        // Input and output reports of 64 bytes, without a number: a G3 V2; with 4D and 63: a V3 mouse.
        let g3 = |usage: u8| {
            [
                0x06, 0x01, 0xFF, 0x09, usage, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x40, 0x09, 0x02,
                0x81, 0x02, 0x09, 0x03, 0x91, 0x02, 0xC0,
            ]
        };
        assert!(fits((0x3837, 0x418C), &g3(0x10)));
        assert!(!fits((0x3837, 0x418C), &g3(1)));
        assert!(!fits((0x3837, 0x418C), &[&g3(0x10)[..], &KEYS].concat()));
        let v3 = [
            0x06, 0x01, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x4D, 0x75, 0x08, 0x95, 0x3F, 0x09,
            0x02, 0x81, 0x02, 0x09, 0x03, 0x91, 0x02, 0xC0,
        ];
        assert!(fits((0x3837, 0x1018), &v3));
        assert!(!fits((0x3837, 0x1018), &[&v3[..], &KEYS].concat()));
        assert!(!fits((0x3837, 0x1018), &g3(1)));
    }

    #[test]
    fn an_answer_starts_with_its_number_and_silence_is_empty() {
        assert_eq!(answer_with_number(&[(0, 2)], Some(vec![8, 9])), [0, 8, 9]);
        assert_eq!(answer_with_number(&[(5, 1)], Some(vec![5, 9])), [5, 9]);
        assert_eq!(answer_with_number(&[(0, 2)], None), Vec::<u8>::new());
    }
}
