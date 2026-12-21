//! Whether BlueZ itself holds a device's Fast Pair message stream.
//!
//! derived-doc: bluez `fc302ab` profiles/fastpair/fastpair.c: with `Experimental` on, BlueZ 5.88
//! connects the stream on its own and publishes what it reads as component batteries of the
//! device, with the source below. `ConnectProfile` for the service then succeeds with no
//! connection for us, which alone does not say who holds it.

use bluer::Device;

use super::audio::{Objects, objects};

/// `FASTPAIR_BATTERY_SOURCE`.
const SOURCE: &str = "Fast Pair Message Stream";

/// Whether BlueZ lists a battery of `device` that it reads from the message stream. `false` also
/// when it cannot be asked.
pub(super) async fn by_bluez(device: &Device) -> bool {
    let path = super::audio::path(device);
    tokio::task::spawn_blocking(move || objects().is_ok_and(|all| any_battery(&all, &path)))
        .await
        .unwrap_or(false)
}

fn any_battery(all: &Objects, path: &str) -> bool {
    all.values().any(|interfaces| {
        interfaces.get("org.bluez.Battery1").is_some_and(|battery| {
            let source = dbus::arg::prop_cast::<String>(battery, "Source");
            let owner = dbus::arg::prop_cast::<dbus::Path<'static>>(battery, "Device");
            source.is_some_and(|s| s == SOURCE) && owner.is_some_and(|o| **o == *path)
        })
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use dbus::arg::{PropMap, RefArg, Variant};

    use super::*;

    fn battery(source: &str, owner: Option<&str>) -> Objects {
        let mut properties = PropMap::new();
        let text: Box<dyn RefArg> = Box::new(source.to_owned());
        properties.insert("Source".to_owned(), Variant(text));
        if let Some(owner) = owner {
            let owner: Box<dyn RefArg> = Box::new(dbus::Path::from(owner.to_owned()));
            properties.insert("Device".to_owned(), Variant(owner));
        }
        HashMap::from([(
            dbus::Path::from("/any"),
            HashMap::from([("org.bluez.Battery1".to_owned(), properties)]),
        )])
    }

    #[test]
    fn only_a_message_stream_battery_of_the_same_device_counts() {
        // provenance: derived-doc, bluez fc302ab doc/org.bluez.Battery.rst (`Device` is the path of
        // the parent device, object paths are opaque) and profiles/fastpair/fastpair.c (the source).
        let (one, two) = (
            "/org/bluez/hci0/dev_02_00_00_00_00_01",
            "/org/bluez/hci0/dev_02_00_00_00_00_02",
        );
        assert!(any_battery(&battery(SOURCE, Some(one)), one));
        assert!(!any_battery(&battery(SOURCE, Some(two)), one));
        assert!(!any_battery(&battery("HFP 1.7", Some(one)), one));
        assert!(!any_battery(&battery(SOURCE, None), one));
    }
}
