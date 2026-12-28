//! Reads a HID report descriptor: which collections an interface has, and which output reports it
//! takes. Written from the USB "Device Class Definition for HID 1.11", section 6.2.2.
//!
//! The access code opens an interface only if its descriptor has the usage page and the output
//! report that [`super::models`] lists for it.

/// A top-level collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Collection {
    /// Its usage page.
    pub page: u16,
    /// Its usage.
    pub usage: u16,
}

/// An output or feature report the interface takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputReport {
    /// Its id; 0 when the interface numbers no reports.
    pub id: u8,
    /// Its length in bits, without the id.
    bits: u32,
}

impl OutputReport {
    /// Its length in bytes, without the id.
    #[must_use]
    pub fn len(&self) -> usize {
        usize::try_from(self.bits.div_ceil(8)).unwrap_or(usize::MAX)
    }

    /// Whether it carries nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }
}

/// What a report descriptor says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Descriptor {
    /// The top-level collections, in order.
    pub collections: Vec<Collection>,
    /// The output reports, in the order they first appear.
    pub outputs: Vec<OutputReport>,
    /// The feature reports, in the order they first appear.
    pub features: Vec<OutputReport>,
    /// The input reports, in the order they first appear.
    pub inputs: Vec<OutputReport>,
    /// Whether any collection or report in it is for what is typed or moved ([`is_typed`]).
    typed: bool,
    /// Each usage page that has something in a report, in, out or feature, with the id of that report. The page of the collection
    /// around it counts, too.
    pages: Vec<(u8, u16)>,
}

impl Descriptor {
    /// Whether anything in it, in a collection of any depth or in a report, is for what is typed or moved ([`is_typed`]).
    #[must_use]
    pub fn has_typed(&self) -> bool {
        self.typed
    }

    /// Whether everything in the reports `id`, in, out and feature, is on pages from `first` on, and there is such a report.
    #[must_use]
    pub fn has_only_pages_from(&self, id: u8, first: u16) -> bool {
        let mut pages = self.pages.iter().filter(|p| p.0 == id).peekable();
        pages.peek().is_some() && pages.all(|p| p.1 >= first)
    }
}

/// Whether a usage from `first` to `last` on this page is a key, a button, a movement, or a control of the system or of what plays: something that a
/// person types or moves.
///
/// derived-doc: USB-IF, HID Usage Tables 1.5 (<https://usb.org/document-library/hid-usage-tables-15>): pages 01 (Generic Desktop), 07 (Keyboard/Keypad),
/// 09 (Button), 0C (Consumer), 0D (Digitizers), and FFFF ranges are not used.
#[must_use]
pub fn is_typed(page: u16, first: u16, last: u16) -> bool {
    // Pointer, mouse, joystick, gamepad, keyboard, keypad and the like; axes, wheels and pads; power, sleep and other system keys.
    const DESKTOP: [(u16, u16); 3] = [(0x01, 0x0F), (0x30, 0x4B), (0x80, 0xCF)];
    match page {
        0x01 => DESKTOP
            .iter()
            .any(|(from, to)| first <= *to && last >= *from),
        0x07 | 0x09 | 0x0C | 0x0D => true,
        _ => false,
    }
}

/// Linux refuses a longer descriptor (`HID_MAX_DESCRIPTOR_SIZE`).
const MAX_DESCRIPTOR: usize = 4096;
/// The longest report we would ever build: a Wooting keyboard has one of 2046 bytes.
const MAX_REPORT_BITS: u32 = 8 * 4096;

#[derive(Clone, Copy, Default)]
struct Globals {
    page: u16,
    size: u32,
    count: u32,
    id: u8,
}

/// The usages since the last main item: the page of each, if it names one, and its number. Each is one usage, or the first or last of several.
#[derive(Default)]
struct Usages(Vec<(Option<u16>, u16)>);

impl Usages {
    /// Takes in an item. At a main item: whether what it has is typed or moved. A page that came after a usage counts for it, too (6.2.2.8).
    fn take(&mut self, item: u8, value: u32, page: u16) -> bool {
        match item {
            0x08 | 0x18 | 0x28 => {
                let number = u16::try_from(value & 0xFFFF).unwrap_or(0);
                self.0.push((page_of(value), number));
                false
            }
            0x80 | 0x90 | 0xA0 | 0xB0 => {
                // Between the first and the last of several can be any.
                let lowest = self.0.iter().map(|u| u.1).min().unwrap_or(0);
                let typed =
                    |(own, last): (Option<u16>, u16)| is_typed(own.unwrap_or(page), lowest, last);
                let any = self.0.drain(..).any(typed);
                any || is_typed(page, 0, 0)
            }
            _ => false,
        }
    }
}

/// Reads `bytes`. `None` for a descriptor that is cut short, too long or not balanced: such an
/// interface is never opened.
#[must_use]
pub fn parse(bytes: &[u8]) -> Option<Descriptor> {
    if bytes.is_empty() || bytes.len() > MAX_DESCRIPTOR {
        return None;
    }
    let mut out = Descriptor::default();
    let mut g = Globals::default();
    let mut pushed: Vec<Globals> = Vec::new();
    let mut usage: Option<u32> = None;
    // The pages that usages name themselves, since the last main item.
    let mut named: Vec<u16> = Vec::new();
    let mut usages = Usages::default();
    let mut depth = 0u32;
    let mut rest = bytes;
    while let Some((&prefix, after)) = rest.split_first() {
        // A long item: size and tag bytes follow. None is defined, so it is skipped.
        if prefix == 0xFE {
            let (&size, _) = after.split_first()?;
            rest = after.get(usize::from(size).checked_add(2)?..)?;
            continue;
        }
        let size = match prefix & 3 {
            3 => 4,
            n => usize::from(n),
        };
        let data = after.get(..size)?;
        rest = after.get(size..)?;
        let value = data
            .iter()
            .rev()
            .fold(0u32, |v, b| (v << 8) | u32::from(*b));
        // Tag and type, without the size. A usage, or the first or last of several, may have a page of its own.
        if let (0x08 | 0x18 | 0x28, Some(own)) = (prefix & 0xFC, page_of(value)) {
            named.push(own);
        }
        out.typed |= usages.take(prefix & 0xFC, value, g.page);
        // An input, output or feature report: the page of its usages, their own ones, and that of the collection.
        if let 0x80 | 0x90 | 0xB0 = prefix & 0xFC {
            let around = out.collections.last().map_or(0, |c| c.page);
            for page in [g.page, around].into_iter().chain(named.drain(..)) {
                if !out.pages.contains(&(g.id, page)) {
                    out.pages.push((g.id, page));
                }
            }
        }
        match prefix & 0xFC {
            0x04 => g.page = u16::try_from(value).ok()?,
            0x74 => g.size = value,
            0x94 => g.count = value,
            0x84 => g.id = u8::try_from(value).ok()?,
            0xA4 => {
                if pushed.len() >= 16 {
                    return None;
                }
                pushed.push(g);
            }
            0xB4 => g = pushed.pop()?,
            0x08 if usage.is_none() => usage = Some(value),
            0xA0 => {
                if depth == 0 {
                    out.collections.push(collection(g.page, usage));
                }
                depth = depth.checked_add(1)?;
                usage = None;
                named.clear();
            }
            0xC0 => {
                depth = depth.checked_sub(1)?;
                usage = None;
                named.clear();
            }
            tag @ (0x80 | 0x90 | 0xB0) => {
                add_report(&mut out, tag, g)?;
                usage = None;
            }
            _ => {}
        }
    }
    (depth == 0).then_some(out)
}

/// A 32-bit usage carries its own page in the high half.
fn page_of(usage: u32) -> Option<u16> {
    u16::try_from(usage >> 16).ok().filter(|p| *p != 0)
}

fn collection(page: u16, usage: Option<u32>) -> Collection {
    let usage = usage.unwrap_or(0);
    Collection {
        page: page_of(usage).unwrap_or(page),
        usage: u16::try_from(usage & 0xFFFF).unwrap_or(0),
    }
}

/// Adds what a main item puts into a report. Nothing is built from an input report, so its length closes nothing.
fn add_report(out: &mut Descriptor, tag: u8, g: Globals) -> Option<()> {
    match tag {
        0x80 => {
            let _ = add_output(&mut out.inputs, g);
            Some(())
        }
        0x90 => add_output(&mut out.outputs, g),
        _ => add_output(&mut out.features, g),
    }
}

fn add_output(outputs: &mut Vec<OutputReport>, g: Globals) -> Option<()> {
    let bits = g.size.checked_mul(g.count)?;
    let at = outputs.iter().position(|o| o.id == g.id);
    let index = at.unwrap_or(outputs.len());
    if at.is_none() {
        outputs.push(OutputReport { id: g.id, bits: 0 });
    }
    let report = outputs.get_mut(index)?;
    report.bits = report.bits.checked_add(bits)?;
    (report.bits <= MAX_REPORT_BITS).then_some(())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    // derived-doc: USB HID 1.11 (https://www.usb.org/document-library/device-class-definition-hid-111,
    // section 6.2.2, item tags). A made-up interface: consumer keys (input report 3), then a vendor
    // collection with output report 0x11 of 19 bytes and output report 0x10 of 6.
    const TWO: &[u8] = &[
        0x05, 0x0C, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x03, 0x19, 0x00, 0x2A, 0x3C, 0x02, 0x75, 0x10,
        0x95, 0x01, 0x81, 0x00, 0xC0, 0x06, 0x43, 0xFF, 0x0A, 0x02, 0x02, 0xA1, 0x01, 0x85, 0x11,
        0x75, 0x08, 0x95, 0x13, 0x09, 0x02, 0x81, 0x00, 0x09, 0x02, 0x91, 0x00, 0x85, 0x10, 0x95,
        0x06, 0x09, 0x01, 0x91, 0x00, 0xC0,
    ];

    #[test]
    fn finds_the_collections_and_the_output_reports() {
        let d = parse(TWO).unwrap();
        assert_eq!(
            d.collections,
            [
                Collection {
                    page: 0x0C,
                    usage: 1
                },
                Collection {
                    page: 0xFF43,
                    usage: 0x0202
                }
            ]
        );
        let lengths: Vec<_> = d.outputs.iter().map(|o| (o.id, o.len())).collect();
        assert_eq!(lengths, [(0x11, 19), (0x10, 6)]);
        assert!(!d.outputs[0].is_empty());
    }

    // derived-doc: as above, and HID Usage Tables 1.5 for the numbers. The one collection is 0001:0000, "undefined", with 64 bytes in and out.
    #[test]
    fn a_key_or_a_movement_is_seen_wherever_it_stands() {
        let around = |inside: &[u8]| {
            let head = [0x05, 0x01, 0x09, 0x00, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x40];
            let reports = [0x09, 0x00, 0x81, 0x02, 0x09, 0x00, 0x91, 0x02];
            parse(&[&head[..], inside, &reports, &[0xC0]].concat()).unwrap()
        };
        let plain = around(&[]);
        assert!(!plain.has_typed());
        assert_eq!((plain.inputs[0].id, plain.inputs[0].len()), (0, 64));
        assert!(!around(&[0x06, 0x00, 0xFF, 0x09, 0x02, 0x81, 0x02, 0x05, 0x01]).has_typed());
        for typed in [
            // A keyboard inside; keys, keys without a usage, media keys, buttons; an axis; from below to above a wheel; a page named by the usage.
            &[0x09, 0x06, 0xA1, 0x02, 0xC0][..],
            &[0x05, 0x07, 0x19, 0x00, 0x29, 0xFF, 0x81, 0x00, 0x05, 0x01],
            &[0x05, 0x07, 0x81, 0x00, 0x05, 0x01],
            &[0x05, 0x0C, 0x09, 0xE2, 0x81, 0x00, 0x05, 0x01],
            &[0x05, 0x09, 0x09, 0x01, 0x91, 0x00, 0x05, 0x01],
            &[0x09, 0x30, 0x81, 0x06],
            &[0x19, 0x20, 0x29, 0x7F, 0x81, 0x06],
            &[0x0B, 0x04, 0x00, 0x07, 0x00, 0x81, 0x06],
        ] {
            assert!(around(typed).has_typed(), "{typed:02X?}");
        }
        assert!(parse(TWO).unwrap().has_typed());
    }

    // derived-doc: as above. No report id item: the one report has id 0.
    #[test]
    fn an_interface_without_report_ids_has_output_report_0() {
        let d = parse(&[
            0x06, 0xC0, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x40, 0x09, 0x01, 0x91,
            0x02, 0xC0,
        ])
        .unwrap();
        assert_eq!(d.outputs.len(), 1);
        assert_eq!((d.outputs[0].id, d.outputs[0].len()), (0, 64));
    }

    // derived-doc: as above, "Usage Page" in 6.2.2.7 and "Usage" in 6.2.2.8.
    #[test]
    fn a_report_is_the_makers_only_when_everything_in_it_is() {
        let only = |bytes: &[u8], id| parse(bytes).unwrap().has_only_pages_from(id, 0xFF00);
        assert!(only(TWO, 0x11) && only(TWO, 0x10));
        assert!(!only(TWO, 3), "media keys");
        assert!(!only(TWO, 8), "no such report");
        // `06 05 ff 09 01 a1 01 85 08 … 81 00 c0`, with what stands in the place of the dots.
        let report_8 = |inside: &[u8]| {
            let start = [0x06, 0x05, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x08];
            [&start, inside, &[0x75, 0x08, 0x95, 0x3F, 0x81, 0x00, 0xC0]].concat()
        };
        assert!(only(&report_8(&[0x19, 0x00, 0x29, 0xFF]), 8));
        let keys: [&[u8]; 4] = [
            // The keyboard's page, and usages that name it or the media keys' themselves.
            &[0x05, 0x07, 0x19, 0x00, 0x29, 0xFF],
            &[0x0B, 0x04, 0x00, 0x07, 0x00],
            &[0x1B, 0x00, 0x00, 0x0C, 0x00, 0x2B, 0xFF, 0x00, 0x0C, 0x00],
            // A part of its own for them, before the maker's.
            &[
                0x05, 0x07, 0x75, 0x08, 0x95, 0x01, 0x81, 0x00, 0x06, 0x05, 0xFF,
            ],
        ];
        for inside in keys {
            assert!(!only(&report_8(inside), 8), "{inside:02x?}");
        }
        // The same number once more in a collection of keys, with usages that are the maker's.
        let twice = [
            &report_8(&[])[..],
            &[0x05, 1, 0x09, 6, 0xA1, 1, 0x06, 5, 0xFF, 0x81, 0, 0xC0],
        ]
        .concat();
        assert!(!only(&twice, 8));
    }

    #[test]
    fn a_broken_descriptor_is_refused() {
        assert_eq!(parse(&[]), None);
        // Cut inside the first collection, and inside the second.
        for cut in (5..20).chain(27..TWO.len()) {
            assert_eq!(parse(&TWO[..cut]), None, "{cut}");
        }
        assert_eq!(parse(&[0xC0]), None);
        assert_eq!(parse(&vec![0u8; MAX_DESCRIPTOR + 1]), None);
        // 0xFFFFFFFF fields of 0xFFFFFFFF bits.
        assert_eq!(
            parse(&[
                0x77, 0xFF, 0xFF, 0xFF, 0xFF, 0x97, 0xFF, 0xFF, 0xFF, 0xFF, 0x91, 0
            ]),
            None
        );
    }

    proptest! {
        #[test]
        fn never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _ = parse(&bytes);
        }
    }
}
