//! macOS: what the system's own `GameController` framework tells.

use dc_protocol::controllers::from_mac;
use dc_transport_macos::{RawController, controllers};

use super::{NoList, Pad, Pads};

/// The controllers of a Mac.
#[derive(Debug, Clone, Copy, Default)]
pub struct MacPads;

impl Pads for MacPads {
    fn read(&mut self) -> Result<Vec<Pad>, NoList> {
        Ok(controllers().into_iter().map(pad).collect())
    }
}

fn pad(raw: RawController) -> Pad {
    // The framework gives neither a serial number nor an address: two of one model are told apart by their order.
    let identity = format!(
        "mac {} {} {}",
        raw.category,
        raw.name.as_deref().unwrap_or(""),
        raw.nth
    );
    Pad {
        identity,
        address: None,
        name: raw.name.or(Some(raw.category)),
        told: from_mac(raw.thousandths, raw.state),
        may_be_off: false,
    }
}
