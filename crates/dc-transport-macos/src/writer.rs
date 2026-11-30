//! The per-link writer task, free of macOS types so its loop runs in Linux tests.

use crate::error::MacError;
use crate::open_state::{WriterStep, writer_next};
use crate::sink::SinkEnded;
use tokio::sync::mpsc;

/// A request the writer task makes of the run-loop thread.
#[derive(Debug, PartialEq, Eq)]
pub enum WriterJob {
    /// Write this host frame to the channel (the thread splits it at the MTU).
    Write(Vec<u8>),
    /// Close the channel.
    Close,
}

/// Serves one link's writes until either half of the link or the channel ends.
///
/// `job` is `Bridge::send` in the real path. It owns `to_host` (a clone of the sink's sender) and
/// `from_host`, and both drop when the loop ends: its next `tx.send` fails, so dc-api sees the
/// link end and reconnects. The host's `rx` ends once the channel's sink is closed too; if a
/// close job could not be queued, the run-loop thread's sweep closes the channel later
/// (review I3).
///
/// The loop is `biased` with the channel's end first, so a host frame queued as the device
/// closed the channel is never turned into a write (round-2 ruling R2-3).
///
/// # Errors
/// The error `job` returned. The writer then makes one `job(WriterJob::Close)` attempt, so a
/// failed write is not a silent dropped frame (A5).
pub async fn run_writer(
    mut from_host: mpsc::Receiver<Vec<u8>>,
    to_host: mpsc::Sender<Vec<u8>>,
    mut ended: SinkEnded,
    mut job: impl FnMut(WriterJob) -> Result<(), MacError>,
) -> Result<(), MacError> {
    loop {
        let step = tokio::select! {
            biased;
            // A fired or a dropped sender both mean the channel ended.
            _ = &mut ended => (writer_next(false, false, true), None),
            () = to_host.closed() => (writer_next(false, true, false), None),
            frame = from_host.recv() => match frame {
                Some(chunk) => (writer_next(false, false, false), Some(chunk)),
                None => (writer_next(true, false, false), None),
            },
        };
        match step {
            (WriterStep::End, _) => return Ok(()),
            (WriterStep::CloseChannel, _) => return job(WriterJob::Close),
            (WriterStep::Continue, Some(chunk)) => {
                if let Err(error) = job(WriterJob::Write(chunk)) {
                    // One close attempt; its own failure is logged, the write's error is returned.
                    let closed = job(WriterJob::Close);
                    tracing::debug!(result = ?closed, "close after a failed write");
                    return Err(error);
                }
            }
            (WriterStep::Continue, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::MacError;
    use crate::sink::LinkSink;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::time::timeout;

    #[tokio::test(start_paused = true)]
    async fn power_off_ends_rx_while_the_writer_runs() {
        // Re-review N2: the hazard the M2 sink tests cannot see. The writer holds a clone of the
        // sink's sender; the device closing the channel must still end the host's rx.
        let (to_host, mut rx) = tokio::sync::mpsc::channel(4);
        let (_tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4); // host keeps tx alive
        let (mut sink, ended) = LinkSink::new(to_host.clone());
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&jobs);
        let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
            seen.lock().unwrap().push(j);
            Ok(())
        }));
        sink.deliver(&[1]);
        sink.close(); // rfcommChannelClosed:
        assert_eq!(rx.recv().await, Some(vec![1]));
        assert_eq!(timeout(Duration::from_secs(1), rx.recv()).await, Ok(None));
        assert_eq!(writer.await.unwrap(), Ok(()));
        assert!(jobs.lock().unwrap().is_empty()); // no Job::Close for a channel the device closed
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_channel_wins_over_a_queued_write() {
        // Round-2 ruling R2-3 (b): `biased;` with `ended` first.
        let (to_host, _rx) = tokio::sync::mpsc::channel(4);
        let (tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
        let (mut sink, ended) = LinkSink::new(to_host.clone());
        tx.send(vec![9]).await.unwrap(); // queued before the writer first polls
        sink.close();
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&jobs);
        let result = run_writer(from_host, to_host, ended, move |j| {
            seen.lock().unwrap().push(j);
            Ok(())
        })
        .await;
        assert_eq!(result, Ok(()));
        assert!(jobs.lock().unwrap().is_empty()); // without `biased;` this is sometimes [Write([9])]
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_job_ends_the_writer_and_is_reported() {
        // Round-2 ruling R2-3 (a): a full bridge queue is not a silent dropped write.
        let (to_host, _rx) = tokio::sync::mpsc::channel(4);
        let (tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
        let (_sink, ended) = LinkSink::new(to_host.clone());
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&jobs);
        let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
            seen.lock().unwrap().push(j);
            Err(MacError::Timeout)
        }));
        tx.send(vec![1]).await.unwrap();
        assert_eq!(writer.await.unwrap(), Err(MacError::Timeout));
        assert_eq!(
            *jobs.lock().unwrap(),
            vec![WriterJob::Write(vec![1]), WriterJob::Close]
        );
        assert!(tx.send(vec![2]).await.is_err()); // the host sees the link end
    }

    #[tokio::test(start_paused = true)]
    async fn host_dropping_rx_sends_one_close() {
        let (to_host, rx) = tokio::sync::mpsc::channel(4);
        let (_tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
        let (_sink, ended) = LinkSink::new(to_host.clone());
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&jobs);
        let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
            seen.lock().unwrap().push(j);
            Ok(())
        }));
        drop(rx);
        assert_eq!(writer.await.unwrap(), Ok(()));
        assert_eq!(*jobs.lock().unwrap(), vec![WriterJob::Close]);
    }

    #[tokio::test(start_paused = true)]
    async fn host_dropping_tx_sends_one_close() {
        // The other half (review I13): a silent device, the host drops only `tx`.
        let (to_host, _rx) = tokio::sync::mpsc::channel(4);
        let (tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
        let (_sink, ended) = LinkSink::new(to_host.clone());
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&jobs);
        let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
            seen.lock().unwrap().push(j);
            Ok(())
        }));
        drop(tx);
        assert_eq!(writer.await.unwrap(), Ok(()));
        assert_eq!(*jobs.lock().unwrap(), vec![WriterJob::Close]);
    }

    #[tokio::test(start_paused = true)]
    async fn queued_writes_run_in_order() {
        let (to_host, _rx) = tokio::sync::mpsc::channel(4);
        let (tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
        let (mut sink, ended) = LinkSink::new(to_host.clone());
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&jobs);
        let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
            seen.lock().unwrap().push(j);
            Ok(())
        }));
        tx.send(vec![1]).await.unwrap();
        tx.send(vec![2]).await.unwrap();
        tokio::task::yield_now().await;
        sink.close();
        assert_eq!(writer.await.unwrap(), Ok(()));
        assert_eq!(
            *jobs.lock().unwrap(),
            vec![WriterJob::Write(vec![1]), WriterJob::Write(vec![2])]
        );
    }
}
