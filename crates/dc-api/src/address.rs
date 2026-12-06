//! A device's Bluetooth address, handed to a front end only when the user asks to see it (the
//! Connection page's "Address" group, design/mock/index.html `pageFConn`, gap G123 (c), approved
//! by the coordinator 2026-12-06).
//!
//! The address is personal data (rule D7). It is never in a [`DeviceSnapshot`](crate::DeviceSnapshot),
//! never serialised, and its [`fmt::Debug`] is masked, so a front end that keeps it in its page
//! state cannot print it by accident. Only [`BluetoothAddress::text`] gives the full form, for
//! the one place that draws it.

use std::fmt;

use dc_transport::BtAddr;

/// The address a device is paired under, as the system lists it.
///
/// `Debug` prints `**:**:**:**:**:**`; there is no `Display` and no serde, so the address reaches
/// text only through [`BluetoothAddress::text`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct BluetoothAddress(BtAddr);

impl BluetoothAddress {
    pub(crate) fn new(addr: BtAddr) -> Self {
        Self(addr)
    }

    /// The full `AA:BB:CC:DD:EE:FF` form, to draw on screen at the user's request. Never log it
    /// (rule D7).
    #[must_use]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

impl fmt::Debug for BluetoothAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BluetoothAddress(**:**:**:**:**:**)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: RFC 7042 section 2.1.2, the documentation address range 00:00:5E:00:53:xx
    // (https://www.rfc-editor.org/rfc/rfc7042, read 2026-12-06), as the mock draws it.
    #[test]
    fn text_is_the_full_address_and_debug_is_masked() {
        let a = BluetoothAddress::new(BtAddr([0x00, 0x00, 0x5E, 0x00, 0x53, 0x01]));
        assert_eq!(a.text(), "00:00:5E:00:53:01");
        let debug = format!("{a:?}");
        assert!(!debug.contains("5E"), "{debug}");
        assert!(!debug.contains("53:01"), "{debug}");
    }
}
