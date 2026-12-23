//! What a device says it is: its product id, which is the one it has on its own cable.

use super::Kind;

/// The name and kind of the device with this product id; `None` for one that is not listed.
/// Sources per id: `docs/input-id-audit.md`.
#[must_use]
pub fn product(id: u16) -> Option<(&'static str, Kind)> {
    Some(match id {
        0x1B4C => ("Corsair Ironclaw RGB Wireless", Kind::Mouse),
        0x1B5E => ("Corsair Harpoon RGB Wireless", Kind::Mouse),
        0x1B6E => ("Corsair K57 RGB Wireless", Kind::Keyboard),
        0x1B7E => ("Corsair Dark Core RGB Pro SE", Kind::Mouse),
        0x1B80 => ("Corsair Dark Core RGB Pro", Kind::Mouse),
        0x1BB5 => ("Corsair M65 RGB Ultra Wireless", Kind::Mouse),
        0x2B22 => ("Corsair Scimitar Elite Wireless SE", Kind::Mouse),
        _ => return None,
    })
}
