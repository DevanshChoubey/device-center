//! Waiting for a device's audio before its control channel is opened.
//!
//! derived-upstream: librepods issue 799 (AirPods Pro 3, `BlueZ` 5.87, read 2026-12-21): an
//! accessory channel opened before the earbuds finished connecting left them connected without an
//! A2DP transport, so there was no sound until A2DP was connected by hand. The same project's
//! issue 795 names a different cause of missing sound, so this wait is not a cure for every case.

use std::collections::HashMap;
use std::time::Duration;

use bluer::{Device, Uuid};
use dbus::arg::PropMap;
use tokio::time::{Instant, sleep};

/// How long the audio may take. Our choice: after it the channel is opened anyway, because the
/// user may have turned the device's audio off, or it plays from another host.
const AUDIO_WAIT: Duration = Duration::from_secs(4);
/// How often `BlueZ` is asked.
const POLL: Duration = Duration::from_millis(300);
/// The limit of one question.
const CALL_LIMIT: Duration = Duration::from_secs(1);
/// The Audio Sink service (Bluetooth assigned number 0x110B).
const AUDIO_SINK: Uuid = Uuid::from_u128(0x0000_110B_0000_1000_8000_0080_5F9B_34FB);

/// BlueZ's objects, with their interfaces and properties.
pub(super) type Objects = HashMap<dbus::Path<'static>, HashMap<String, PropMap>>;

/// Returns once `device` has an audio transport, after [`AUDIO_WAIT`], or at once when it is not
/// an audio device or `BlueZ` cannot be asked.
pub(super) async fn settled(device: &Device) {
    let sink = device.uuids().await.ok().flatten();
    if !sink.is_some_and(|uuids| uuids.contains(&AUDIO_SINK)) {
        return;
    }
    let below = format!("{}/", path(device));
    wait(|| {
        let below = below.clone();
        async move {
            tokio::task::spawn_blocking(move || has_transport(&below).ok())
                .await
                .ok()
                .flatten()
        }
    })
    .await;
}

/// The device's object path.
pub(super) fn path(device: &Device) -> String {
    format!(
        "/org/bluez/{}/dev_{}",
        device.adapter_name(),
        device.address().to_string().replace(':', "_")
    )
}

/// Asks until the answer is yes, there is no answer (`None`), or [`AUDIO_WAIT`] is over.
async fn wait<F>(mut ask: impl FnMut() -> F)
where
    F: Future<Output = Option<bool>>,
{
    let start = Instant::now();
    while ask().await == Some(false) && start.elapsed() < AUDIO_WAIT {
        sleep(POLL).await;
    }
}

/// Everything `BlueZ` lists.
pub(super) fn objects() -> Result<Objects, dbus::Error> {
    let connection = dbus::blocking::Connection::new_system()?;
    let root = connection.with_proxy("org.bluez", "/", CALL_LIMIT);
    let (objects,): (Objects,) = root.method_call(
        "org.freedesktop.DBus.ObjectManager",
        "GetManagedObjects",
        (),
    )?;
    Ok(objects)
}

/// Whether `BlueZ` lists a media transport below the device's path.
fn has_transport(below: &str) -> Result<bool, dbus::Error> {
    Ok(objects()?
        .iter()
        .any(|(path, interfaces)| is_transport(below, path, interfaces.keys().map(String::as_str))))
}

fn is_transport<'a>(
    below: &str,
    path: &str,
    mut interfaces: impl Iterator<Item = &'a str>,
) -> bool {
    path.starts_with(below) && interfaces.any(|i| i == "org.bluez.MediaTransport1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transport_counts_only_below_its_own_device() {
        // derived-doc: https://github.com/bluez/bluez/blob/master/doc/org.bluez.MediaTransport.rst
        // (read 2026-12-21): the object path is `[variable prefix]/{hci0,...}/dev_XX/fdX`.
        let below = "/org/bluez/hci0/dev_02_00_00_00_00_01/";
        let media = [
            "org.freedesktop.DBus.Properties",
            "org.bluez.MediaTransport1",
        ];
        for (path, interfaces, expected) in [
            (
                "/org/bluez/hci0/dev_02_00_00_00_00_01/sep1/fd0",
                &media[..],
                true,
            ),
            (
                "/org/bluez/hci0/dev_02_00_00_00_00_01/fd0",
                &media[..],
                true,
            ),
            (
                "/org/bluez/hci0/dev_02_00_00_00_00_02/fd0",
                &media[..],
                false,
            ),
            (
                "/org/bluez/hci0/dev_02_00_00_00_00_01/sep1",
                &media[..1],
                false,
            ),
        ] {
            assert_eq!(
                is_transport(below, path, interfaces.iter().copied()),
                expected,
                "{path}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_wait_ends_with_the_audio_and_is_bounded() {
        // Behaviour defined here.
        let start = Instant::now();
        let mut asked = 0;
        wait(|| {
            asked += 1;
            let ready = asked == 3;
            async move { Some(ready) }
        })
        .await;
        assert_eq!(start.elapsed(), POLL * 2);

        let start = Instant::now();
        wait(|| async { None }).await;
        assert_eq!(start.elapsed(), Duration::ZERO);

        let start = Instant::now();
        wait(|| async { Some(false) }).await;
        assert!(start.elapsed() >= AUDIO_WAIT);
        assert!(start.elapsed() < AUDIO_WAIT + POLL);
    }
}
