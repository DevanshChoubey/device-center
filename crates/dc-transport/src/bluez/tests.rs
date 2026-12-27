use bluer::{Error, ErrorKind, InternalErrorKind};

use super::*;
use crate::TransportEvent;

fn err(kind: ErrorKind, message: &str) -> Error {
    Error {
        kind,
        message: message.to_owned(),
    }
}

#[test]
fn modalias_string_falls_back_to_plain_formatting() {
    // Behaviour defined by the S1 brief: an unknown source, or a value over 0xFFFF, keeps the
    // plain `{source}:v{vendor:04X}p{product:04X}d{device:04X}` formatting.
    assert_eq!(
        modalias_string("bluetooth", 0x1_0000, 1, 2),
        "bluetooth:v10000p0001d0002"
    );
    assert_eq!(
        modalias_string("other", 0xA, 0xB, 0xC),
        "other:v000Ap000Bd000C"
    );
}

#[test]
fn modalias_format_matches_bluez() {
    // derived-upstream: BudsLink cfg/WH-1000XM4.js `modaliasPrefix: 'v054Cp0D58'`, matched by
    // substring against BlueZ's Modalias in sonyDevice.js (c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5);
    // the `source:vXXXXpXXXXdXXXX` layout (4 hex digits each) is what bluer 0.17.4 src/lib.rs
    // `impl FromStr for Modalias` parses. d0C00 is a test input, not a real version.
    assert_eq!(
        modalias_string("bluetooth", 0x054C, 0x0D58, 0x0C00),
        "bluetooth:v054Cp0D58d0C00"
    );
    assert_eq!(modalias_string("usb", 0x1, 0x2, 0x3), "usb:v0001p0002d0003");
}

#[test]
fn busy_profile_maps_to_typed_error() {
    // derived-upstream: profileManager.js `_registerProfile`
    // (c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5) treats org.bluez.Error.NotPermitted and
    // AlreadyExists from RegisterProfile as "profile held by another app".
    for kind in [ErrorKind::NotPermitted, ErrorKind::AlreadyExists] {
        assert_eq!(
            map_bluer_error(&err(kind.clone(), ""), Stage::Register),
            TransportError::ProfileBusy,
            "{kind:?}"
        );
    }
    // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/doc/org.bluez.Device.rst
    // (read 2026-11-29) lists InProgress and NotAvailable for ConnectProfile; src/device.c
    // `device_connect_profiles` returns InProgress with ERR_BREDR_CONN_BUSY. Reading all three
    // (and AlreadyConnected) as "profile held elsewhere" is our own specified mapping, not an
    // upstream or documented value: upstream profileManager.js (c7d169b) retries any
    // ConnectProfile failure on a 700 ms timer and names no error kinds.
    for kind in [
        ErrorKind::InProgress,
        ErrorKind::AlreadyConnected,
        ErrorKind::NotAvailable,
    ] {
        assert_eq!(
            map_bluer_error(&err(kind.clone(), ""), Stage::Connect),
            TransportError::ProfileBusy,
            "{kind:?}"
        );
    }
    // "br-connection-busy" is BlueZ's Failed message while another link is being set up
    // (derived-upstream: profileManager.js `acquireFd` comment, same commit).
    assert_eq!(
        map_bluer_error(
            &err(ErrorKind::Failed, "br-connection-busy"),
            Stage::Connect
        ),
        TransportError::ProfileBusy
    );
}

#[test]
fn busy_kinds_are_not_busy_outside_their_stage() {
    // Behaviour defined here (stage-aware mapping): AlreadyExists is only a profile conflict at
    // RegisterProfile, InProgress only at ConnectProfile.
    assert!(matches!(
        map_bluer_error(&err(ErrorKind::AlreadyExists, "x"), Stage::Device),
        TransportError::Os(_)
    ));
    assert!(matches!(
        map_bluer_error(&err(ErrorKind::InProgress, "x"), Stage::Register),
        TransportError::Os(_)
    ));
}

#[test]
fn other_kinds_map_to_typed_errors() {
    // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/src/device.c (read
    // 2026-11-29): `device_connect_profiles` returns NotReady with
    // ERR_BREDR_CONN_ADAPTER_NOT_POWERED when the adapter is off. NotConnected: BlueZ's
    // org.bluez.Error.NotConnected, which bluer 0.17.4 `From<dbus::Error>` keeps as
    // Internal(DBus(name)). The Os text is bluer's `Error` Display ("{kind}: {message}").
    assert_eq!(
        // bluer has no NotConnected kind; it carries unknown BlueZ names as Internal(DBus).
        map_bluer_error(
            &err(
                ErrorKind::Internal(InternalErrorKind::DBus(
                    "org.bluez.Error.NotConnected".to_owned()
                )),
                ""
            ),
            Stage::Connect
        ),
        TransportError::NotConnected
    );
    assert_eq!(
        map_bluer_error(&err(ErrorKind::NotReady, ""), Stage::Connect),
        TransportError::AdapterOff
    );
    assert_eq!(
        map_bluer_error(
            &err(ErrorKind::Failed, "Input/output error"),
            Stage::Connect
        ),
        TransportError::Os("Bluetooth operation failed: Input/output error".to_owned())
    );
}

#[test]
fn os_errors_never_carry_an_address() {
    // Test data: locally administered address range (rule E8).
    let e = err(
        ErrorKind::Failed,
        "device /org/bluez/hci0/dev_02_00_00_00_00_01 at 02:00:00:00:00:01 failed",
    );
    let TransportError::Os(message) = map_bluer_error(&e, Stage::Connect) else {
        panic!("expected Os");
    };
    assert!(!message.contains("02_00_00_00_00_01"), "{message}");
    assert!(!message.contains("02:00:00:00:00:01"), "{message}");
    // The kind's Display can embed text too.
    let e = err(
        ErrorKind::InvalidAddress("02:00:00:00:00:01".to_owned()),
        "",
    );
    let TransportError::Os(message) = map_bluer_error(&e, Stage::Device) else {
        panic!("expected Os");
    };
    assert!(!message.contains("02:00:00:00:00:01"), "{message}");
}

#[test]
fn adapter_and_device_lookups_map_not_found() {
    // derived-upstream (bluer 0.17.4, the dependency): src/lib.rs `From<dbus::Error>` maps
    // org.freedesktop.DBus.Error.UnknownObject to NotFound; src/session.rs
    // `default_adapter` returns NotFound when there is no adapter; DoesNotExist is BlueZ's
    // org.bluez.Error.DoesNotExist ("Bluetooth device does not exist", src/lib.rs).
    assert_eq!(
        map_bluer_error(&err(ErrorKind::NotFound, ""), Stage::Adapter),
        TransportError::AdapterMissing
    );
    for kind in [ErrorKind::NotFound, ErrorKind::DoesNotExist] {
        assert_eq!(
            map_bluer_error(&err(kind, ""), Stage::Device),
            TransportError::NotPaired
        );
    }
}

// The names are those of [`bluez_scan::NOT_RUNNING`]. A service that does not answer may run all the same.
#[test]
fn a_service_that_does_not_run_is_told_apart_from_a_missing_adapter() {
    let named = |name: &str| {
        let kind = ErrorKind::Internal(InternalErrorKind::DBus(name.to_owned()));
        map_bluer_error(&err(kind, ""), Stage::Adapter)
    };
    for name in [
        "org.freedesktop.DBus.Error.ServiceUnknown",
        "org.freedesktop.systemd1.UnitMasked",
    ] {
        assert_eq!(named(name), TransportError::ServiceGone);
    }
    let silent = named("org.freedesktop.DBus.Error.NoReply");
    assert!(matches!(silent, TransportError::Os(_)), "{silent:?}");
}

const A: Address = Address([2, 0, 0, 0, 0, 1]);
const B: Address = Address([2, 0, 0, 0, 0, 2]);

fn prop(p: DeviceProperty) -> DeviceEvent {
    DeviceEvent::PropertyChanged(p)
}

#[test]
fn identity_rule_matches_the_windows_backend() {
    // Parity (carry n4): BlueZ and WinRT must agree on when a device's identity is known.
    // Each row is (connected, the OS answered a service read, records cached) with the
    // expected result. Windows facts: no records = 0 SDP records and 0 RFCOMM UUIDs; a
    // disconnected device reports `DeviceNotConnected`; an unanswered re-query timed out.
    // Behaviour defined here (rule A1, as the WinRT rule's own tests): "not identified yet"
    // is only ever "unread", never "no services".
    let rows = [
        (false, false, false, false),
        (false, false, true, true),
        (true, true, false, true),
        (true, false, false, false),
        (true, true, true, true),
        (true, false, true, true),
    ];
    for (connected, answered, cached, expected) in rows {
        let bluez = identity_known(connected, answered, usize::from(cached), false);
        let records = usize::from(cached);
        let windows = dc_transport_windows::identity_read(
            connected,
            !connected,
            connected && !answered && !cached,
            records,
            records,
        );
        assert_eq!(
            (bluez, windows),
            (expected, expected),
            "connected={connected} answered={answered} cached={cached}"
        );
    }
}

#[test]
fn a_cold_device_is_listed_as_not_identified() {
    let cold = BluezFacts {
        addr: BtAddr(A.0),
        name: None,
        modalias: None,
        uuids: Vec::new(),
        connected: false,
        services_resolved: false,
    };
    assert!(!paired_from_facts(cold).identity_known);
    let read = BluezFacts {
        addr: BtAddr(A.0),
        name: None,
        modalias: Some("bluetooth:v054Cp0D58d0C00".to_owned()),
        uuids: Vec::new(),
        connected: false,
        services_resolved: false,
    };
    assert!(paired_from_facts(read).identity_known);
}

#[test]
fn a_resolved_service_list_reports_a_change() {
    // The identity of a connected device becomes known when BlueZ resolves its services, so
    // the manager must list again then (otherwise "not identified yet" would never clear).
    let mut paired = BTreeMap::from([(A, true)]);
    assert_eq!(
        device_event(
            &mut paired,
            A,
            &prop(DeviceProperty::ServicesResolved(true))
        ),
        Some(TransportEvent::Changed(BtAddr(A.0)))
    );
}

#[test]
fn device_events_follow_paired_devices_only() {
    // Behaviour defined here (Transport::events contract): only paired devices produce events.
    let mut paired = BTreeMap::from([(A, true), (B, false)]);
    let a = BtAddr(A.0);
    assert_eq!(
        device_event(&mut paired, A, &prop(DeviceProperty::Connected(true))),
        Some(TransportEvent::Connected(a))
    );
    assert_eq!(
        device_event(&mut paired, A, &prop(DeviceProperty::Connected(false))),
        Some(TransportEvent::Disconnected(a))
    );
    assert_eq!(
        device_event(
            &mut paired,
            A,
            &prop(DeviceProperty::Name("Test Buds".to_owned()))
        ),
        Some(TransportEvent::Changed(a))
    );
    assert_eq!(
        device_event(&mut paired, A, &prop(DeviceProperty::Rssi(-40))),
        None
    );
    assert_eq!(
        device_event(&mut paired, B, &prop(DeviceProperty::Connected(true))),
        None
    );
    // B pairs: reported as a change, then followed.
    assert_eq!(
        device_event(&mut paired, B, &prop(DeviceProperty::Paired(true))),
        Some(TransportEvent::Changed(BtAddr(B.0)))
    );
    assert_eq!(
        device_event(&mut paired, B, &prop(DeviceProperty::Connected(true))),
        Some(TransportEvent::Connected(BtAddr(B.0)))
    );
    // A unpairs: reported once, then ignored.
    assert_eq!(
        device_event(&mut paired, A, &prop(DeviceProperty::Paired(false))),
        Some(TransportEvent::Changed(a))
    );
    assert_eq!(
        device_event(&mut paired, A, &prop(DeviceProperty::Connected(true))),
        None
    );
    // An unknown device is ignored.
    assert_eq!(
        device_event(
            &mut paired,
            Address([2, 0, 0, 0, 0, 3]),
            &prop(DeviceProperty::Connected(true))
        ),
        None
    );
}

#[test]
fn missing_connection_after_connect_ok_is_busy() {
    // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/src/profile.c (read
    // 2026-11-29): `ext_connect` sends NewConnection and `new_conn_reply` calls
    // `btd_service_connecting_complete` only once that call is answered, so a successful
    // ConnectProfile means some registration accepted the connection. If it was not ours,
    // another holder has the channel. No reply at all is a plain timeout.
    assert_eq!(
        no_stream_error(ConnectState::Succeeded),
        TransportError::ProfileBusy
    );
    assert_eq!(
        no_stream_error(ConnectState::Pending),
        TransportError::Timeout
    );
}

#[tokio::test]
async fn removed_device_stream_is_dropped() {
    // Behaviour defined here (events contract): a removed device's stream ends, so adding
    // it again never doubles its events.
    let mut followed = Followed::default();
    followed.track(A, true, futures_util::stream::pending());
    assert!(followed.untrack(A));
    assert!(!followed.untrack(A));
    let next = tokio::time::timeout(Duration::from_millis(100), followed.streams.next()).await;
    assert!(matches!(next, Ok(None)), "the removed stream must end");
    followed.track(
        A,
        true,
        futures_util::stream::iter([prop(DeviceProperty::Connected(true))]),
    );
    let mut seen = 0;
    while let Ok(Some(_)) =
        tokio::time::timeout(Duration::from_millis(100), followed.streams.next()).await
    {
        seen += 1;
    }
    assert_eq!(seen, 1);
}

#[test]
fn a_service_the_device_does_not_have_is_not_an_unknown_error() {
    // provenance: observed, Oppzippy/OpenSCQ30 issue 370 (R50i A3949, BlueZ 5.87, read
    // 2026-12-21): the name and message `ConnectProfile` answered with.
    let e = err(
        ErrorKind::Internal(InternalErrorKind::DBus(
            "org.bluez.Error.BREDR.ProfileUnavailable".to_owned(),
        )),
        "No more profiles to connect to",
    );
    assert_eq!(
        map_bluer_error(&e, Stage::Connect),
        TransportError::ServiceNotFound
    );
}

#[test]
fn a_connect_the_device_refused_is_named() {
    // provenance: derived-doc, see `is_refused`: bluez fc302ab src/error.h
    // ERR_BREDR_CONN_REFUSED, and glibc's strerror(ECONNREFUSED) in bluez 5.55.
    for message in ["br-connection-refused", "Connection refused"] {
        assert_eq!(
            map_bluer_error(&err(ErrorKind::Failed, message), Stage::Connect),
            TransportError::ConnectionRefused
        );
        assert!(matches!(
            map_bluer_error(&err(ErrorKind::Failed, message), Stage::Register),
            TransportError::Os(_)
        ));
    }
    // Other failures of the same kind keep their text.
    for message in [
        "br-connection-page-timeout",
        "br-connection-aborted-by-remote",
        "br-connection-unknown",
    ] {
        assert!(matches!(
            map_bluer_error(&err(ErrorKind::Failed, message), Stage::Connect),
            TransportError::Os(_)
        ));
    }
}
