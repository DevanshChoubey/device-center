//! Pure decisions of the RFCOMM open: the open answer, the SDP lookup and the writer's next step.

use crate::error::{MacError, from_ioreturn};
use std::time::Duration;

/// How long `open` waits for the device's service record before it answers `ServiceNotFound`.
/// Behaviour defined here; the docs give no figure.
pub const SDP_TIMEOUT: Duration = Duration::from_secs(5);
/// How often `open` looks at the cached service records while an SDP query runs. The query is
/// started without a target, so macOS makes no callback (derived-doc:
/// `IOBluetoothDevice performSDPQuery:`, objc2-io-bluetooth 0.3.2 `IOBluetoothDevice.rs`, read
/// 2026-12-01); the records are looked at again on this tick. Behaviour defined here.
pub const SDP_POLL: Duration = Duration::from_millis(250);

/// What `rfcommChannelOpenComplete:status:` or `rfcommChannelClosed:` means for a pending `open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenStep {
    /// The channel is open.
    Opened,
    /// The open failed with this error.
    Failed(MacError),
    /// The channel closed before it finished opening; `open` reports `NotConnected`.
    Closed,
}

/// Maps the `status` of `rfcommChannelOpenComplete:status:`.
///
/// The status may carry a Bluetooth HCI error rather than an `IOReturn`; a value
/// [`from_ioreturn`] does not name stays raw in [`MacError::IoReturn`] (review m7).
#[must_use]
pub fn open_complete(status: i32) -> OpenStep {
    match from_ioreturn(status) {
        None => OpenStep::Opened,
        Some(error) => OpenStep::Failed(error),
    }
}

/// The next step of the service-record lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdpLookup {
    /// The record is cached; this is its RFCOMM channel ID.
    Found(u8),
    /// Run one `performSDPQuery`.
    QueryOnce,
    /// A query ran: look again on the next tick.
    Wait,
    /// A query ran and the deadline passed: `ServiceNotFound`.
    NotFound,
}

/// Decides the next lookup step (review I8): found is found; otherwise query once, then wait for
/// the records to appear until the deadline.
#[must_use]
pub fn sdp_next(found: Option<u8>, queried: bool, deadline_passed: bool) -> SdpLookup {
    match (found, queried, deadline_passed) {
        (Some(id), _, _) => SdpLookup::Found(id),
        (None, false, _) => SdpLookup::QueryOnce,
        (None, true, false) => SdpLookup::Wait,
        (None, true, true) => SdpLookup::NotFound,
    }
}

/// What the writer task does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriterStep {
    /// Keep serving writes.
    Continue,
    /// A half of the link was dropped: close the channel, then end.
    CloseChannel,
    /// The channel already ended (the device closed it, or an overflow did): end without a close.
    End,
}

/// Decides the writer's next step (review I13, re-review N2). An ended channel wins over a
/// dropped half, so no close is sent for a channel the thread already closes.
#[must_use]
pub fn writer_next(tx_closed: bool, host_dropped_rx: bool, channel_ended: bool) -> WriterStep {
    if channel_ended {
        WriterStep::End
    } else if tx_closed || host_dropped_rx {
        WriterStep::CloseChannel
    } else {
        WriterStep::Continue
    }
}
/// What to do with a delegate once its channel is released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelegateFate {
    /// The detach was confirmed: keep the delegate alive until a later run-loop turn, then free it.
    Retire,
    /// The detach failed, so the channel may still message the delegate: never free it.
    Leak,
}

/// Decides a delegate's fate from the result of `setDelegate:` (review C1, controller ruling: a
/// deliberate leak is safe, a use-after-free is not).
#[must_use]
pub fn delegate_fate(detached: bool) -> DelegateFate {
    if detached {
        DelegateFate::Retire
    } else {
        DelegateFate::Leak
    }
}

/// What to do after `openRFCOMMChannelAsync` returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenStart {
    /// The open started and a channel came back: register it, the delegate answers later.
    Register,
    /// The open failed or gave no channel. The channel object (if any) may still hold our
    /// unretained delegate, so the delegate is never freed; the error is returned.
    LeakDelegate,
}

/// Decides what follows `openRFCOMMChannelAsync` from whether its status was success and whether
/// a channel object came back (audit 2026-12-07: a failed status with a channel object freed the
/// delegate at once, a possible use-after-free; review C1 rule: a deliberate leak is safe).
#[must_use]
pub fn open_start(status_ok: bool, channel: bool) -> OpenStart {
    if status_ok && channel {
        OpenStart::Register
    } else {
        OpenStart::LeakDelegate
    }
}

/// Whether a failure to *start* an SDP query ends the open. Only a failure a later read of the
/// cache cannot outlive does: the radio, the permission or the device is gone. Anything else (a
/// query already running, say the identification query in `notify.rs`) leaves the cache to be
/// polled until the deadline (audit 2026-12-07; the Galaxy Buds Client reads the cache whatever the
/// query start returned).
#[must_use]
pub fn query_start_failure_ends_open(error: MacError) -> bool {
    match error {
        MacError::AdapterMissing
        | MacError::AdapterOff
        | MacError::NotPaired
        | MacError::NotConnected
        | MacError::PermissionDenied
        | MacError::AuthorizationUnknown(_)
        | MacError::PowerState(_)
        | MacError::Stopped => true,
        MacError::ServiceNotFound
        | MacError::ProfileBusy
        | MacError::Timeout
        | MacError::Unpair
        | MacError::IoReturn(_) => false,
    }
}

/// The length to hand `writeSync:length:` for one packet on an L2CAP channel whose outgoing MTU
/// is `mtu`, or `None` when the packet cannot go out whole. An L2CAP write is one packet: it is
/// never split, so the protocol on top always sees the boundaries it wrote. An empty packet and an
/// MTU of 0 (not configured) are refused too.
#[must_use]
pub fn whole_packet(len: usize, mtu: u16) -> Option<u16> {
    u16::try_from(len).ok().filter(|n| *n > 0 && *n <= mtu)
}

/// The sweep: given `(channel id, host dropped its receiver)` per open channel, the ids to close.
/// It recovers a close that could not be queued (review I3, rule D4).
#[must_use]
pub fn channels_to_close(channels: &[(u64, bool)]) -> Vec<u64> {
    channels
        .iter()
        .filter(|(_, host_gone)| *host_gone)
        .map(|(id, _)| *id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::MacError;

    #[test]
    fn open_complete_statuses() {
        // derived-doc: IOBluetoothRFCOMMChannelDelegate rfcommChannelOpenComplete(_:status:),
        // https://developer.apple.com/documentation/iobluetooth/iobluetoothrfcommchanneldelegate (read 2026-11-30):
        // status kIOReturnSuccess means open; values per ioreturn_codes_map.
        assert_eq!(open_complete(0), OpenStep::Opened);
        assert_eq!(
            open_complete(0xE000_02D6u32.cast_signed()),
            OpenStep::Failed(MacError::Timeout)
        );
        // an HCI status (0x04 Page Timeout) is kept raw, not guessed
        assert_eq!(
            open_complete(0x04),
            OpenStep::Failed(MacError::IoReturn(0x04))
        );
    }

    #[test]
    fn a_failed_open_never_frees_its_delegate() {
        // Behaviour defined here (audit 2026-12-07, review C1).
        assert_eq!(open_start(true, true), OpenStart::Register);
        assert_eq!(open_start(false, true), OpenStart::LeakDelegate);
        assert_eq!(open_start(true, false), OpenStart::LeakDelegate);
        assert_eq!(open_start(false, false), OpenStart::LeakDelegate);
    }

    #[test]
    fn a_query_that_did_not_start_still_lets_the_cache_be_read() {
        // Behaviour defined here (audit 2026-12-07).
        assert!(!query_start_failure_ends_open(MacError::IoReturn(
            0xE000_02BC
        )));
        assert!(!query_start_failure_ends_open(MacError::Timeout));
        assert!(query_start_failure_ends_open(MacError::NotConnected));
        assert!(query_start_failure_ends_open(MacError::PermissionDenied));
        assert!(query_start_failure_ends_open(MacError::AdapterOff));
    }

    #[test]
    fn sdp_lookup_queries_once_then_waits_for_the_deadline() {
        // Behaviour defined here (review I8).
        assert_eq!(sdp_next(Some(9), false, false), SdpLookup::Found(9));
        assert_eq!(sdp_next(None, false, false), SdpLookup::QueryOnce);
        assert_eq!(sdp_next(None, true, false), SdpLookup::Wait);
        assert_eq!(sdp_next(None, true, true), SdpLookup::NotFound);
        assert_eq!(sdp_next(Some(9), true, true), SdpLookup::Found(9));
    }

    #[test]
    fn either_link_half_dropping_closes_the_channel() {
        // Rule D4 / review I13, re-review N2.
        use WriterStep::*;
        assert_eq!(writer_next(false, false, false), Continue);
        assert_eq!(writer_next(true, false, false), CloseChannel);
        assert_eq!(writer_next(false, true, false), CloseChannel);
        assert_eq!(writer_next(false, false, true), End);
        assert_eq!(writer_next(true, true, true), End);
    }

    #[test]
    fn an_l2cap_packet_goes_out_whole_or_not_at_all() {
        // derived-doc: IOBluetoothL2CAPChannel writeSync:length: "The length of the data may not
        // exceed the L2CAP channel's outgoing MTU" (objc2-io-bluetooth 0.3.2
        // `IOBluetoothL2CAPChannel.rs`, read 2026-12-30). Never split: dc-transport's `Link`.
        assert_eq!(whole_packet(11, 672), Some(11));
        assert_eq!(whole_packet(672, 672), Some(672));
        assert_eq!(whole_packet(673, 672), None);
        assert_eq!(whole_packet(0, 672), None);
        assert_eq!(whole_packet(1, 0), None);
        assert_eq!(whole_packet(70_000, u16::MAX), None);
    }

    #[test]
    fn a_delegate_is_freed_only_after_a_confirmed_detach() {
        // Review C1 (ruling): a leak is safe, a use-after-free is not.
        assert_eq!(delegate_fate(true), DelegateFate::Retire);
        assert_eq!(delegate_fate(false), DelegateFate::Leak);
    }

    #[test]
    fn the_sweep_closes_only_channels_whose_host_is_gone() {
        // Review I3: a close that could not be queued is recovered on the next run-loop turn.
        assert_eq!(channels_to_close(&[]), Vec::<u64>::new());
        assert_eq!(
            channels_to_close(&[(1, false), (2, true), (3, false), (4, true)]),
            vec![2, 4]
        );
    }
}
