//! The inbound side of an RFCOMM link: delivery into a bounded channel, and write chunking.

use tokio::sync::{mpsc, oneshot};

/// Fires (or is dropped) when a [`LinkSink`] lets go of its sender.
pub type SinkEnded = oneshot::Receiver<()>;

/// What happened to a delivered frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// The frame is queued for the host.
    Delivered,
    /// The queue was full; the sink closed itself. The caller must close the OS channel.
    Overflow,
    /// The sink is already closed, or the host dropped its receiver.
    Closed,
}

/// Feeds bytes read from the device to the host's receiver.
#[derive(Debug)]
pub struct LinkSink {
    tx: Option<mpsc::Sender<Vec<u8>>>,
    ended: Option<oneshot::Sender<()>>,
}

impl LinkSink {
    /// Wraps `tx`; the returned receiver resolves once the sink drops its sender.
    pub fn new(tx: mpsc::Sender<Vec<u8>>) -> (Self, SinkEnded) {
        let (ended_tx, ended_rx) = oneshot::channel();
        (
            Self {
                tx: Some(tx),
                ended: Some(ended_tx),
            },
            ended_rx,
        )
    }

    /// Queues one frame whole. On overflow the sink drops its sender, so the host sees the frames
    /// already queued and then the end of the link, never a frame with bytes missing.
    pub fn deliver(&mut self, bytes: &[u8]) -> Delivery {
        let Some(tx) = &self.tx else {
            return Delivery::Closed;
        };
        match tx.try_send(bytes.to_vec()) {
            Ok(()) => Delivery::Delivered,
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.close();
                Delivery::Overflow
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                self.close();
                Delivery::Closed
            }
        }
    }

    /// Drops the sender; the host's receiver yields what is queued, then `None`.
    pub fn close(&mut self) {
        self.tx = None;
        if let Some(ended) = self.ended.take() {
            // The receiver may already be gone; that is the same as having seen the end.
            let _ = ended.send(());
        }
    }

    /// Whether the host dropped its receiver.
    pub fn host_closed(&self) -> bool {
        self.tx.as_ref().is_none_or(mpsc::Sender::is_closed)
    }
}

/// Splits `data` into writes of at most `mtu` bytes; an MTU of 0 counts as 1.
pub fn write_chunks(data: &[u8], mtu: u16) -> impl Iterator<Item = &[u8]> {
    data.chunks(usize::from(mtu.max(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn overflow_ends_the_receiver_after_the_queued_frame() {
        // Calls made item 6 / Review Focus 3: never a frame with bytes missing, and the host sees
        // the link end (then dc-api reconnects).
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let (mut sink, _ended) = LinkSink::new(tx);
        assert_eq!(sink.deliver(&[1]), Delivery::Delivered);
        assert_eq!(sink.deliver(&[2]), Delivery::Overflow);
        assert_eq!(sink.deliver(&[3]), Delivery::Closed);
        assert_eq!(rx.recv().await, Some(vec![1]));
        assert_eq!(rx.recv().await, None);
    }

    #[tokio::test]
    async fn close_ends_the_receiver() {
        // Review Focus 2: rfcommChannelClosed -> sink.close() -> Link::rx yields None.
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        let (mut sink, _ended) = LinkSink::new(tx);
        assert_eq!(sink.deliver(&[1]), Delivery::Delivered);
        sink.close();
        assert_eq!(rx.recv().await, Some(vec![1]));
        assert_eq!(rx.recv().await, None);
    }

    #[tokio::test]
    async fn close_and_overflow_fire_the_ended_signal() {
        // Re-review N2: the signal M4a's writer task waits on.
        let (tx, _rx) = tokio::sync::mpsc::channel(4);
        let (mut sink, ended) = LinkSink::new(tx);
        sink.close();
        assert!(ended.await.is_ok());
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        let (mut sink, ended) = LinkSink::new(tx);
        sink.deliver(&[1]);
        assert_eq!(sink.deliver(&[2]), Delivery::Overflow);
        assert!(ended.await.is_ok());
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        let (sink, ended) = LinkSink::new(tx);
        drop(sink);
        assert!(ended.await.is_err()); // dropped, not fired: still seen as ended
    }

    #[tokio::test]
    async fn host_drop_is_seen_without_inbound_data() {
        // Review I13: a silent device must not keep the channel open after the host drops rx.
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        let (mut sink, _ended) = LinkSink::new(tx);
        assert!(!sink.host_closed());
        drop(rx);
        assert!(sink.host_closed());
        assert_eq!(sink.deliver(&[1]), Delivery::Closed);
    }

    #[test]
    fn chunks_respect_mtu() {
        // Behaviour defined here: writes are split at the channel MTU that
        // IOBluetoothRFCOMMChannel getMTU reports
        // (https://developer.apple.com/documentation/iobluetooth/iobluetoothrfcommchannel/getmtu(),
        // read 2026-11-30). Whether a larger write would fail is not stated there; splitting is
        // safe either way.
        assert_eq!(
            write_chunks(&[1, 2, 3, 4, 5], 2).collect::<Vec<_>>(),
            vec![&[1, 2][..], &[3, 4], &[5]]
        );
        assert_eq!(write_chunks(&[1, 2], 0).count(), 2);
        assert_eq!(write_chunks(&[], 10).count(), 0);
    }
}
