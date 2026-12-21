//! Which Bluetooth adapter a device is on. A computer can have several (a built-in one and a USB
//! dongle), the built-in one is often switched off, and a device is paired on one of them only:
//! looking at `hci0` alone shows "Bluetooth is off" or no device at all.
//!
//! derived-upstream: timschneeb/GalaxyBudsClient issue 238 (Arch Linux, a dongle beside a built-in
//! adapter: "No paired devices found", as the earbuds were on the other adapter; read 2026-12-21).

use std::collections::BTreeMap;

use bluer::{Adapter, Address, Device, Error, ErrorKind, Session};

use super::{Stage, map_bluer_error};
use crate::{PairedDevice, TransportError};

/// Every adapter, ordered by name, so `hci0` comes first.
async fn all(session: &Session) -> bluer::Result<Vec<Adapter>> {
    let mut names = session.adapter_names().await?;
    names.sort();
    names.iter().map(|name| session.adapter(name)).collect()
}

/// The adapter to scan and pair on: the first that is switched on, or the first of all when none
/// is, so the caller sees that it is off. `NotFound` without an adapter.
pub(crate) async fn preferred(session: &Session) -> bluer::Result<Adapter> {
    let adapters = all(session).await?;
    for adapter in &adapters {
        if adapter.is_powered().await.unwrap_or(false) {
            return Ok(adapter.clone());
        }
    }
    adapters.into_iter().next().ok_or(Error {
        kind: ErrorKind::NotFound,
        message: String::new(),
    })
}

/// The adapters that are switched on, at least one.
pub(super) async fn powered(session: &Session) -> Result<Vec<Adapter>, TransportError> {
    let adapter_err = |e: Error| map_bluer_error(&e, Stage::Adapter);
    let mut on = Vec::new();
    let mut failure = TransportError::AdapterMissing;
    for adapter in all(session).await.map_err(adapter_err)? {
        match adapter.is_powered().await {
            Ok(true) => on.push(adapter),
            Ok(false) => failure = TransportError::AdapterOff,
            Err(e) => {
                // One that went away meanwhile says nothing about the others.
                let error = adapter_err(e);
                if error != TransportError::AdapterMissing {
                    failure = error;
                }
            }
        }
    }
    if on.is_empty() { Err(failure) } else { Ok(on) }
}

/// The devices paired as `address`, one per adapter that has it, the connected one first.
pub(super) async fn paired_as(
    session: &Session,
    address: Address,
) -> Result<Vec<Device>, TransportError> {
    let dev_err = |e: Error| map_bluer_error(&e, Stage::Device);
    let mut found = Vec::new();
    for adapter in powered(session).await? {
        let device = adapter.device(address).map_err(dev_err)?;
        let connected = async {
            Ok(device
                .is_paired()
                .await?
                .then_some(device.is_connected().await?))
        };
        match connected.await.map_err(dev_err) {
            Ok(Some(true)) => found.insert(0, device),
            Ok(Some(false)) => found.push(device),
            // This adapter does not know it.
            Ok(None) | Err(TransportError::NotPaired) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(found)
}

/// Adds one adapter's device to the listing: a device paired on two adapters is listed once, as
/// the one that is connected.
pub(super) fn add(list: &mut BTreeMap<[u8; 6], PairedDevice>, device: PairedDevice) {
    let known = list.get(&device.addr.0);
    if known.is_none_or(|known| device.connected && !known.connected) {
        list.insert(device.addr.0, device);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BtAddr;

    fn device(last: u8, name: &str, connected: bool) -> PairedDevice {
        PairedDevice {
            addr: BtAddr([2, 0, 0, 0, 0, last]),
            name: Some(name.to_owned()),
            modalias: None,
            uuids: Vec::new(),
            connected,
            identity_known: false,
        }
    }

    #[test]
    fn a_device_on_two_adapters_is_listed_once_as_the_connected_one() {
        // Behaviour defined here: a device id is made from the address, so two entries for one
        // address would fight over one device.
        let mut list = BTreeMap::new();
        add(&mut list, device(1, "built-in", false));
        add(&mut list, device(2, "other", false));
        add(&mut list, device(1, "dongle", true));
        add(&mut list, device(1, "third", false));
        let seen: Vec<_> = list
            .values()
            .map(|d| (d.name.as_deref(), d.connected))
            .collect();
        assert_eq!(seen, vec![(Some("dongle"), true), (Some("other"), false)]);
    }
}
