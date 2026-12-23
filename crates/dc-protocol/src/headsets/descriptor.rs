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
}

/// Linux refuses a longer descriptor (`HID_MAX_DESCRIPTOR_SIZE`).
const MAX_DESCRIPTOR: usize = 4096;
/// The longest report we would ever build.
const MAX_REPORT_BITS: u32 = 8 * 1024;

#[derive(Clone, Copy, Default)]
struct Globals {
    page: u16,
    size: u32,
    count: u32,
    id: u8,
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
        // Tag and type, without the size.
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
            }
            0xC0 => {
                depth = depth.checked_sub(1)?;
                usage = None;
            }
            0x90 => {
                add_output(&mut out.outputs, g)?;
                usage = None;
            }
            0xB0 => {
                add_output(&mut out.features, g)?;
                usage = None;
            }
            // Input reports end the local items too.
            0x80 => usage = None,
            _ => {}
        }
    }
    (depth == 0).then_some(out)
}

/// A 32-bit usage carries its own page in the high half.
fn collection(page: u16, usage: Option<u32>) -> Collection {
    let usage = usage.unwrap_or(0);
    let own = u16::try_from(usage >> 16).unwrap_or(0);
    Collection {
        page: if own == 0 { page } else { own },
        usage: u16::try_from(usage & 0xFFFF).unwrap_or(0),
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
