//! Razer's wireless mice.

use std::time::Duration;

use crate::input::{Family, Kind, Model, Plug};

use super::{REPORT, VENDOR};

/// A mouse on its receiver or cable. `transaction` and `wait_ms` differ by model.
const fn mouse(
    product: u16,
    name: &'static str,
    plug: Plug,
    transaction: u8,
    wait_ms: u64,
) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "Razer",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Razer,
        interface: 0,
        usage: (0x0001, 0x0002),
        feature_len: REPORT,
        variant: transaction,
        wait: Duration::from_millis(wait_ms),
    }
}

/// Every known one, by cable and by receiver.
pub static MODELS: &[Model] = &[
    mouse(0x00AA, "Basilisk V3 Pro", Plug::Cable, 0x1F, 31),
    mouse(0x00AB, "Basilisk V3 Pro", Plug::Receiver, 0x1F, 31),
];
