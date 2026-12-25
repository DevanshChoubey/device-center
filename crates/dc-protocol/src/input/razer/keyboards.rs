//! Razer's wireless keyboards, by their cable or their receiver.
//!
//! The ids, interfaces and waits, and which of them a real keyboard has answered: `docs/input-id-audit.md`.

use std::time::Duration;

use crate::input::{Channel, Family, Kind, Model, Plug};

use super::{REPORT, VENDOR};

/// Which interface and top-level usage carry the report. It is not the same one on every keyboard.
#[derive(Debug, Clone, Copy)]
enum At {
    /// Interface 2, the one that is also a mouse.
    Mouse,
    /// Interface 3, the one with the media keys.
    Consumer,
}

/// A keyboard on its receiver or cable.
const fn keyboard(
    product: u16,
    name: &'static str,
    plug: Plug,
    transaction: u8,
    wait_ms: u64,
    at: At,
) -> Model {
    let (interface, usage) = match at {
        At::Mouse => (2, (0x0001, 0x0002)),
        At::Consumer => (3, (0x000C, 0x0001)),
    };
    Model {
        vendor: VENDOR,
        product,
        maker: "Razer",
        name,
        kind: Kind::Keyboard,
        plug,
        family: Family::Razer,
        interface,
        usage,
        channel: Channel::Feature(REPORT),
        variant: transaction,
        charging: true,
        wait: Duration::from_millis(wait_ms),
    }
}

const V3_PRO: &str = "BlackWidow V3 Pro";
const V3_MINI: &str = "BlackWidow V3 Mini HyperSpeed";
const V4_MINI: &str = "BlackWidow V4 Mini HyperSpeed";
const V4_LOW: &str = "BlackWidow V4 Low-profile HyperSpeed";
const V4_LOW_TKL: &str = "BlackWidow V4 Low-profile Tenkeyless HyperSpeed";
const V4_TKL: &str = "BlackWidow V4 Tenkeyless HyperSpeed";
const DS_PRO: &str = "DeathStalker V2 Pro";
const DS_PRO_TKL: &str = "DeathStalker V2 Pro Tenkeyless";

/// Every known one, by cable and by receiver.
#[rustfmt::skip]
pub static MODELS: &[Model] = &[
    keyboard(0x025A, V3_PRO, Plug::Cable, 0x3F, 1, At::Mouse),
    keyboard(0x025C, V3_PRO, Plug::Receiver, 0x9F, 5, At::Mouse),
    keyboard(0x0258, V3_MINI, Plug::Cable, 0x1F, 1, At::Consumer),
    keyboard(0x0271, V3_MINI, Plug::Receiver, 0x9F, 5, At::Consumer),
    keyboard(0x0292, DS_PRO, Plug::Cable, 0x1F, 1, At::Consumer),
    keyboard(0x0290, DS_PRO, Plug::Receiver, 0x9F, 5, At::Mouse),
    keyboard(0x0298, DS_PRO_TKL, Plug::Cable, 0x1F, 1, At::Consumer),
    keyboard(0x0296, DS_PRO_TKL, Plug::Receiver, 0x9F, 5, At::Mouse),
    keyboard(0x02D7, V4_TKL, Plug::Cable, 0x1F, 1, At::Consumer),
    keyboard(0x02D5, V4_TKL, Plug::Receiver, 0x9F, 5, At::Mouse),
    keyboard(0x02D4, V4_LOW_TKL, Plug::Cable, 0x1F, 1, At::Consumer),
    keyboard(0x02D2, V4_LOW_TKL, Plug::Receiver, 0x9F, 5, At::Mouse),
    keyboard(0x02C9, V4_LOW, Plug::Receiver, 0x9F, 5, At::Mouse),
    keyboard(0x02BA, V4_MINI, Plug::Receiver, 0x9F, 5, At::Consumer),
    // The interface of these three is stated by two sources, the usage only of keyboards like them. If it is another
    // one, they are not found, and nothing is sent.
    keyboard(0x02CC, V4_LOW, Plug::Cable, 0x1F, 1, At::Consumer),
    keyboard(0x02B9, V4_MINI, Plug::Cable, 0x1F, 1, At::Consumer),
    keyboard(0x02CD, "Joro", Plug::Cable, 0x1F, 1, At::Consumer),
];

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn every_entry_is_a_razer_keyboard_that_can_be_asked() {
        assert_eq!(MODELS.len(), 17);
        for model in MODELS {
            assert_eq!(model.kind, Kind::Keyboard, "{:04X}", model.product);
            assert_eq!(model.family, Family::Razer);
            assert_ne!(model.name, "");
            assert!(
                [0x1F, 0x3F, 0x9F].contains(&model.variant),
                "{}",
                model.name
            );
            assert!(model.wait.as_millis() >= 1, "{}", model.name);
        }
    }

    #[test]
    fn the_cable_and_the_receiver_of_one_keyboard_share_a_name() {
        let mut plugs: BTreeMap<&str, Vec<Plug>> = BTreeMap::new();
        for model in MODELS {
            plugs.entry(model.name).or_default().push(model.plug);
        }
        for (name, plugs) in &plugs {
            let cables = plugs.iter().filter(|p| **p == Plug::Cable).count();
            assert!(cables <= 1 && plugs.len() - cables <= 1, "{name}");
        }
        for (cable, receiver) in [
            (0x025A, 0x025C),
            (0x02CC, 0x02C9),
            (0x02B9, 0x02BA),
            (0x0258, 0x0271),
            (0x0292, 0x0290),
            (0x0298, 0x0296),
            (0x02D4, 0x02D2),
            (0x02D7, 0x02D5),
        ] {
            let name = |id| MODELS.iter().find(|m| m.product == id).map(|m| m.name);
            assert!(name(cable).is_some());
            assert_eq!(name(cable), name(receiver), "{cable:04X}");
        }
    }
}
