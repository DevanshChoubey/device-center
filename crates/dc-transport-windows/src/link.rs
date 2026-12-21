//! The RFCOMM pump and its supervisor, generic over [`LinkIo`] so they build and test on every
//! OS. The WinRT `StreamSocket` implements [`LinkIo`] in `sys`.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::raw::{LINK_CAPACITY, RawLink};
use crate::stream::{EndReason, Half, LinkEnd, read_end_reason, teardown};

/// How long closing the channel may take before nobody waits for it any more.
const CLOSE_LIMIT: Duration = Duration::from_secs(1);
/// What a close that did not end in time reports: `HRESULT_FROM_WIN32(ERROR_TIMEOUT)`.
const CLOSE_TIMED_OUT: u32 = 0x8007_05B4;

/// The byte I/O of one open link: the one seam between the pump and the OS.
///
/// Dropping the future of `read` or `write` must cancel the operation (the host aborts a blocked
/// reader that way).
pub trait LinkIo: Send + Sync + 'static {
    /// One partial read: the bytes (an empty read is end of stream), or the failing HRESULT.
    fn read(&self) -> impl Future<Output = Result<Vec<u8>, u32>> + Send;

    /// Writes `chunk` and waits until the OS has taken it. Never retried.
    ///
    /// # Errors
    /// The [`EndReason`] that ends the link: the step that failed, or a short write.
    fn write(&self, chunk: &[u8]) -> impl Future<Output = Result<(), EndReason>> + Send;

    /// Closes the channel now; the error is the HRESULT of a failed close. Closing twice is fine.
    ///
    /// # Errors
    /// The HRESULT of a failed close.
    fn close(&self) -> Result<(), u32>;
}

/// How a link ended, as the supervisor logs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkClosed {
    /// Why the first task ended; `None` when the host side went away as a whole or the task was
    /// aborted before it reported.
    pub reason: Option<EndReason>,
    /// The HRESULT of a failed close.
    pub close: Result<(), u32>,
}

/// Starts the reader, the writer and the supervisor on `handle` and returns the host's channels.
/// Every end of the link closes `io`. The supervisor's [`JoinHandle`] resolves when it is done.
pub fn start<I: LinkIo>(handle: &Handle, io: Arc<I>) -> (RawLink, JoinHandle<LinkClosed>) {
    let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
    let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
    let watch = to_host.clone();
    let reader = handle.spawn(read_loop(Arc::clone(&io), to_host));
    let writer = handle.spawn(write_loop(Arc::clone(&io), from_host));
    let supervisor = handle.spawn(async move {
        let closed = supervise(io, reader, writer, watch).await;
        let reason = closed.reason.map_or_else(
            || "host closed or task aborted".to_owned(),
            |r| r.to_string(),
        );
        let close = closed.close.map_or_else(
            |code| format!("failed ({code:#010x})"),
            |()| "ok".to_owned(),
        );
        tracing::debug!(%reason, %close, "rfcomm link closed");
        closed
    });
    (RawLink { rx, tx }, supervisor)
}

/// Waits for the first end of the link, then aborts what is still alive and closes `io`.
async fn supervise<I: LinkIo>(
    io: Arc<I>,
    mut reader: JoinHandle<EndReason>,
    mut writer: JoinHandle<EndReason>,
    watch: mpsc::Sender<Vec<u8>>,
) -> LinkClosed {
    let (end, reason) = tokio::select! {
        r = &mut reader => (LinkEnd::Reader, r.ok()),
        r = &mut writer => (LinkEnd::Writer, r.ok()),
        () = watch.closed() => (LinkEnd::HostClosed, None),
    };
    let plan = teardown(end);
    for half in plan.abort {
        // The ended half is never in the list, so its handle is never awaited twice. Waiting for
        // the aborted task makes "cancelled, then closed" an order, not a race.
        match half {
            Half::Reader => {
                reader.abort();
                let _cancelled = (&mut reader).await;
            }
            Half::Writer => {
                writer.abort();
                let _cancelled = (&mut writer).await;
            }
        }
    }
    // An aborted reader has cancelled its own read. The channel is always closed, whatever the end.
    // On a thread of its own: a close that blocks must not hold a worker of the runtime.
    let closing = tokio::task::spawn_blocking(move || io.close());
    let close = match tokio::time::timeout(CLOSE_LIMIT, closing).await {
        Ok(Ok(closed)) => closed,
        Ok(Err(_)) | Err(_) => Err(CLOSE_TIMED_OUT),
    };
    drop(watch);
    LinkClosed { reason, close }
}

/// Device to host, until EOF, a failed read or `rx` closing.
async fn read_loop<I: LinkIo>(io: Arc<I>, to_host: mpsc::Sender<Vec<u8>>) -> EndReason {
    loop {
        tokio::select! {
            () = to_host.closed() => return EndReason::HostDroppedRx,
            read = io.read() => {
                if let Some(reason) = read_end_reason(&read) {
                    return reason;
                }
                if let Ok(bytes) = read
                    && to_host.send(bytes).await.is_err()
                {
                    return EndReason::HostDroppedRx;
                }
            }
        }
    }
}

/// Host to device, until `tx` is dropped or a write fails. A failed write is never retried.
async fn write_loop<I: LinkIo>(io: Arc<I>, mut from_host: mpsc::Receiver<Vec<u8>>) -> EndReason {
    while let Some(chunk) = from_host.recv().await {
        if let Err(reason) = io.write(&chunk).await {
            return reason;
        }
    }
    EndReason::HostDroppedTx
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;
    use crate::stream::WriteStep;

    /// A scripted link: reads come from a queue the test feeds, writes are recorded.
    struct Fake {
        reads: tokio::sync::Mutex<mpsc::Receiver<Result<Vec<u8>, u32>>>,
        written: Mutex<Vec<Vec<u8>>>,
        fail_write: Option<EndReason>,
        read_started: tokio::sync::Notify,
        read_cancelled: AtomicBool,
        closes: AtomicUsize,
        /// How many reads were started.
        read_calls: AtomicUsize,
        /// Whether the blocked read had been cancelled when `close` ran.
        cancelled_at_close: AtomicBool,
    }

    /// Fails a test that hangs after a mutation or a regression, at once: the clock is paused,
    /// so the timeout fires as soon as every task is idle.
    async fn within<T>(future: impl Future<Output = T>) -> T {
        tokio::time::timeout(Duration::from_secs(30), future)
            .await
            .expect("the link test hung")
    }

    /// Sets the flag when the read future is dropped before it finished.
    struct CancelFlag<'a>(&'a AtomicBool, bool);
    impl Drop for CancelFlag<'_> {
        fn drop(&mut self) {
            if !self.1 {
                self.0.store(true, Ordering::SeqCst);
            }
        }
    }

    impl LinkIo for Fake {
        async fn read(&self) -> Result<Vec<u8>, u32> {
            self.read_calls.fetch_add(1, Ordering::SeqCst);
            let mut flag = CancelFlag(&self.read_cancelled, false);
            self.read_started.notify_one();
            let next = self.reads.lock().await.recv().await;
            flag.1 = true;
            // The script ending reads as a stream that never answers.
            match next {
                Some(r) => r,
                None => std::future::pending().await,
            }
        }

        async fn write(&self, chunk: &[u8]) -> Result<(), EndReason> {
            tokio::task::yield_now().await;
            if let Some(reason) = self.fail_write {
                return Err(reason);
            }
            if let Ok(mut w) = self.written.lock() {
                w.push(chunk.to_vec());
            }
            Ok(())
        }

        fn close(&self) -> Result<(), u32> {
            self.closes.fetch_add(1, Ordering::SeqCst);
            self.cancelled_at_close
                .store(self.read_cancelled.load(Ordering::SeqCst), Ordering::SeqCst);
            Ok(())
        }
    }

    fn fake(fail_write: Option<EndReason>) -> (Arc<Fake>, mpsc::Sender<Result<Vec<u8>, u32>>) {
        let (feed, reads) = mpsc::channel(8);
        let io = Arc::new(Fake {
            reads: tokio::sync::Mutex::new(reads),
            written: Mutex::new(Vec::new()),
            fail_write,
            read_started: tokio::sync::Notify::new(),
            read_cancelled: AtomicBool::new(false),
            closes: AtomicUsize::new(0),
            read_calls: AtomicUsize::new(0),
            cancelled_at_close: AtomicBool::new(false),
        });
        (io, feed)
    }

    const WRITE_FAIL: EndReason = EndReason::WriteFailed(WriteStep::StoreAsync, 0x8007_10DF);

    #[tokio::test(start_paused = true)]
    async fn a_writer_failure_ends_the_link_and_closes_once() {
        let (io, _feed) = fake(Some(WRITE_FAIL));
        let (mut link, supervisor) = start(&Handle::current(), Arc::clone(&io));
        link.tx.send(vec![1]).await.expect("link open");
        assert_eq!(within(link.rx.recv()).await, None);
        let closed = within(supervisor).await.expect("supervisor");
        assert_eq!(closed.reason, Some(WRITE_FAIL));
        assert_eq!(closed.close, Ok(()));
        assert_eq!(io.closes.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn the_host_dropping_tx_aborts_the_reader_and_closes() {
        let (io, _feed) = fake(None);
        let (link, supervisor) = start(&Handle::current(), Arc::clone(&io));
        let RawLink { rx: _rx, tx } = link;
        within(io.read_started.notified()).await;
        drop(tx);
        let closed = within(supervisor).await.expect("supervisor");
        assert_eq!(closed.reason, Some(EndReason::HostDroppedTx));
        assert_eq!(io.closes.load(Ordering::SeqCst), 1);
        // The reader was blocked in a read: aborting it drops that read.
        assert!(io.read_cancelled.load(Ordering::SeqCst));
    }

    #[tokio::test(start_paused = true)]
    async fn queued_writes_are_flushed_before_a_tx_drop_ends_the_writer() {
        let (io, _feed) = fake(None);
        let (link, supervisor) = start(&Handle::current(), Arc::clone(&io));
        let RawLink { rx: _rx, tx } = link;
        tx.send(vec![1]).await.expect("open");
        tx.send(vec![2, 3]).await.expect("open");
        drop(tx);
        let closed = within(supervisor).await.expect("supervisor");
        assert_eq!(closed.reason, Some(EndReason::HostDroppedTx));
        let written = io.written.lock().expect("lock").clone();
        assert_eq!(written, vec![vec![1], vec![2, 3]]);
    }

    #[tokio::test(start_paused = true)]
    async fn the_host_dropping_rx_cancels_a_blocked_read_and_closes() {
        let (io, _feed) = fake(None);
        let (link, supervisor) = start(&Handle::current(), Arc::clone(&io));
        let RawLink { rx, tx: _tx } = link;
        within(io.read_started.notified()).await;
        drop(rx);
        let closed = within(supervisor).await.expect("supervisor");
        // The reader and the supervisor both see `rx` close; either may report first.
        assert!(
            matches!(closed.reason, Some(EndReason::HostDroppedRx) | None),
            "{:?}",
            closed.reason
        );
        assert!(io.read_cancelled.load(Ordering::SeqCst));
        assert_eq!(io.closes.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn eof_ends_the_link_and_the_host_cannot_send() {
        let (io, feed) = fake(None);
        let (mut link, supervisor) = start(&Handle::current(), Arc::clone(&io));
        feed.send(Ok(vec![9])).await.expect("feed");
        feed.send(Ok(vec![])).await.expect("feed");
        assert_eq!(within(link.rx.recv()).await, Some(vec![9]));
        assert_eq!(within(link.rx.recv()).await, None);
        let closed = within(supervisor).await.expect("supervisor");
        assert_eq!(closed.reason, Some(EndReason::Eof));
        assert_eq!(io.closes.load(Ordering::SeqCst), 1);
        // The writer was aborted, so its receiver is gone and the host's send fails.
        assert!(link.tx.send(vec![1]).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_read_names_its_code() {
        let (io, feed) = fake(None);
        let (mut link, supervisor) = start(&Handle::current(), Arc::clone(&io));
        feed.send(Err(0x8007_274C)).await.expect("feed");
        assert_eq!(within(link.rx.recv()).await, None);
        let closed = within(supervisor).await.expect("supervisor");
        assert_eq!(closed.reason, Some(EndReason::ReadFailed(0x8007_274C)));
        assert_eq!(io.closes.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn the_reader_ends_by_itself_when_rx_closes() {
        // LinkIo review m3: the reader's own `to_host.closed()` arm, on its own (no supervisor
        // to race it): a read that is blocked forever must still end when the host drops `rx`.
        let (io, _feed) = fake(None);
        let (to_host, rx) = mpsc::channel(1);
        let reader = tokio::spawn(read_loop(Arc::clone(&io), to_host));
        within(io.read_started.notified()).await;
        drop(rx);
        assert_eq!(
            within(reader).await.expect("reader"),
            EndReason::HostDroppedRx
        );
        assert!(io.read_cancelled.load(Ordering::SeqCst));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_send_ends_the_reader_without_another_read() {
        // LinkIo review m3: the reader's failed-`send` return. The queue holds one chunk, the
        // second send waits for room, and `rx` drops while it waits: the only thing that can end
        // the reader is the failed send. If it kept going, its next iteration would be free to
        // start another read (the closed arm and a ready read race), so the scenario repeats.
        for round in 0..32 {
            let (io, feed) = fake(None);
            for byte in 1..=4u8 {
                feed.send(Ok(vec![byte])).await.expect("feed");
            }
            let (to_host, mut rx) = mpsc::channel(1);
            let reader = tokio::spawn(read_loop(Arc::clone(&io), to_host));
            // The first chunk fills the queue; the reader is now parked in the second `send`.
            while io.read_calls.load(Ordering::SeqCst) < 2 {
                tokio::task::yield_now().await;
            }
            tokio::task::yield_now().await;
            rx.close();
            drop(rx);
            assert_eq!(
                within(reader).await.expect("reader"),
                EndReason::HostDroppedRx,
                "round {round}"
            );
            assert_eq!(
                io.read_calls.load(Ordering::SeqCst),
                2,
                "round {round}: a read was started after the host was gone"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_supervisor_ends_by_itself_when_the_host_closes_rx() {
        // LinkIo review m3: the supervisor's `watch.closed()` arm, on its own: neither task ends,
        // so only the host closing `rx` can end the link. Both tasks are then aborted and the
        // channel is closed once.
        let (io, _feed) = fake(None);
        let (to_host, rx) = mpsc::channel::<Vec<u8>>(1);
        let reader = tokio::spawn(std::future::pending::<EndReason>());
        let writer = tokio::spawn(std::future::pending::<EndReason>());
        let (reader_abort, writer_abort) = (reader.abort_handle(), writer.abort_handle());
        let supervised = tokio::spawn({
            let io = Arc::clone(&io);
            async move { supervise(io, reader, writer, to_host).await }
        });
        tokio::task::yield_now().await;
        assert!(!supervised.is_finished());
        drop(rx);
        let closed = within(supervised).await.expect("supervisor");
        assert_eq!(closed.reason, None);
        assert_eq!(closed.close, Ok(()));
        assert_eq!(io.closes.load(Ordering::SeqCst), 1);
        assert!(reader_abort.is_finished() && writer_abort.is_finished());
    }

    #[tokio::test(start_paused = true)]
    async fn the_channel_is_closed_only_after_the_reader_is_cancelled() {
        // LinkIo review m3: close after abort. Whether `Close` itself ends a pending read is
        // `pending` until hardware step W-6, so the read is cancelled first, and the supervisor
        // waits for the cancellation before it closes. The fake records whether the blocked
        // read had been dropped when `close` ran.
        let (io, _feed) = fake(None);
        let (link, supervisor) = start(&Handle::current(), Arc::clone(&io));
        let RawLink { rx: _rx, tx } = link;
        within(io.read_started.notified()).await;
        drop(tx);
        let closed = within(supervisor).await.expect("supervisor");
        assert_eq!(closed.reason, Some(EndReason::HostDroppedTx));
        assert_eq!(io.closes.load(Ordering::SeqCst), 1);
        assert!(
            io.cancelled_at_close.load(Ordering::SeqCst),
            "close ran while the read was still pending"
        );
    }

    /// A link whose close blocks until the test lets it go.
    struct Wedged(Mutex<std::sync::mpsc::Receiver<()>>);

    impl LinkIo for Wedged {
        fn read(&self) -> impl Future<Output = Result<Vec<u8>, u32>> + Send {
            std::future::ready(Ok(Vec::new()))
        }

        fn write(&self, _chunk: &[u8]) -> impl Future<Output = Result<(), EndReason>> + Send {
            std::future::ready(Ok(()))
        }

        fn close(&self) -> Result<(), u32> {
            if let Ok(stuck) = self.0.lock() {
                let _ = stuck.recv_timeout(Duration::from_secs(20));
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_close_that_never_returns_holds_nothing_up() {
        // Behaviour defined here, as for BlueZ. Real time: a blocking thread stops the paused clock.
        let (release, stuck) = std::sync::mpsc::channel();
        let begun = std::time::Instant::now();
        let (_link, supervisor) = start(&Handle::current(), Arc::new(Wedged(Mutex::new(stuck))));
        let closed = supervisor.await.expect("supervisor");
        assert_eq!(closed.close, Err(CLOSE_TIMED_OUT));
        assert!(begun.elapsed() < Duration::from_secs(10));
        drop(release);
    }
}
