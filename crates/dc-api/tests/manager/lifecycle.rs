use crate::helpers::*;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, DeviceManager, DeviceSnapshot, ManagerConfig, Setting};
use dc_core::{Clock, ReadError, Reading};
use dc_transport::{Transport, TransportError, TransportEvent};
use tokio::time::timeout;

#[tokio::test(start_paused = true)]
async fn open_not_connected_while_listed_connected_backs_off() {
    // The listing and the open are separate OS reads and can disagree for a moment.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::NotConnected);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(3500))
        .await
        .expect("the manager spun without yielding");
    assert_eq!(scripted.opens(), vec![0, 1000, 3000]);
}

#[tokio::test(start_paused = true)]
async fn shutdown_with_a_full_command_queue_still_ends() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    // Fill the session's command channel without letting the session run.
    let tickets: Vec<_> = (0..8)
        .map(|_| h.manager().set(&s.id, Setting::EqBands([0; 6])))
        .collect();
    let ticket = h.manager.take().unwrap().shutdown();
    let answer = timeout(
        Duration::from_secs(60),
        tokio::task::spawn_blocking(move || ticket.wait()),
    )
    .await
    .expect("shutdown did not finish")
    .unwrap();
    assert_eq!(answer, Ok(()));
    for ticket in &tickets {
        assert!(ticket.poll().is_some(), "every write is answered");
    }
}

#[tokio::test(start_paused = true)]
async fn drop_without_shutdown_closes_links() {
    let transport = xm4(INIT);
    let mut link_events = transport.events();
    let mut h = start(Arc::new(transport.clone()));
    h.first("init", init_done).await;
    assert_eq!(
        link_events.recv().await,
        Some(TransportEvent::Connected(ADDR))
    );
    h.at(500).await;
    // A front end that exits without calling shutdown still releases the control channel
    // (rule D4).
    drop(h.manager.take());
    assert_eq!(
        timeout(Duration::from_millis(100), link_events.recv()).await,
        Ok(Some(TransportEvent::Disconnected(ADDR)))
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn busy_then_device_gone_is_removed() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h
        .first("busy", |s| {
            s.firmware == Reading::Error(ReadError::ControlChannelBusy)
        })
        .await;
    h.at(500).await;
    // The device is unpaired while another app holds its channel.
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    h.at(60_000).await;
    assert!(h.devices().is_empty(), "{:?}", h.devices());
    assert_eq!(scripted.opens(), vec![0]);
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::DeviceUnknown))
    );
}

#[tokio::test(start_paused = true)]
async fn shutdown_cancels_listing_in_flight() {
    // The first listing never answers.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    scripted.listing_hangs.store(true, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    let listed = h.manager().listed();
    let ticket = h.manager.take().unwrap().shutdown();
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&ticket)).await,
        Ok(Ok(()))
    );
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&listed)).await,
        Ok(Err(ApiError::Shutdown))
    );
    assert_eq!(scripted.opens(), Vec::<u128>::new());

    // A supervisor's listing (after the first backoff delay, at 1000) never answers.
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.first("busy", |s| {
        s.firmware == Reading::Error(ReadError::ControlChannelBusy)
    })
    .await;
    scripted.listing_hangs.store(true, Ordering::SeqCst);
    h.at(1500).await;
    let ticket = h.manager.take().unwrap().shutdown();
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&ticket)).await,
        Ok(Ok(()))
    );
    assert_eq!(scripted.opens(), vec![0]);
}

#[tokio::test(start_paused = true)]
async fn relisted_device_gets_one_supervisor() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    // Each open takes 300 ms, so the first supervisor is still opening when the device is
    // removed (at 100) and listed again (at 200).
    scripted.open_delay_ms.store(300, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    h.at(200).await;
    scripted.listed.store(true, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("listed again", |d| d.len() == 1).await;
    h.at(10_000).await;
    // The first supervisor ends when its open answers (at 300). The second opens at 200 and then
    // once per backoff step after each 300 ms open: 500 + 1000, 1800 + 2000, 4100 + 5000.
    assert_eq!(scripted.opens(), vec![0, 200, 1500, 3800, 9100]);
    let s = h.devices().remove(0);
    assert_eq!(s.firmware, Reading::Error(ReadError::ControlChannelBusy));
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::ControlChannelBusy))
    );
}

#[tokio::test(start_paused = true)]
async fn old_supervisor_never_overwrites_the_new_ones_control() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    // The first supervisor's open answers (busy) only at 1000.
    scripted.open_delay_ms.store(1000, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    // Listed again with a faster open: the new supervisor is busy by 300 and holds
    // `Control::Busy`; its next open is at 1300.
    scripted.open_delay_ms.store(100, Ordering::SeqCst);
    h.at(200).await;
    scripted.listed.store(true, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    let s = h.until("listed again", |d| d.len() == 1).await.remove(0);
    h.at(500).await;
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::ControlChannelBusy))
    );
    // The old supervisor ends at 1000 (its device is gone) and resets its own control to idle;
    // that must not reach the new entry.
    h.at(1100).await;
    assert_eq!(scripted.opens(), vec![0, 200]);
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::ControlChannelBusy))
    );
}

#[tokio::test(start_paused = true)]
async fn device_removed_while_opening_drops_the_link_it_gets() {
    let transport = xm4(INIT);
    let mut link_events = transport.events();
    let scripted = Arc::new(Scripted::new(transport.clone(), 0));
    // The open succeeds at 300, after the device left the listing (at 100).
    scripted.open_delay_ms.store(300, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    assert_eq!(
        link_events.recv().await,
        Some(TransportEvent::Connected(ADDR))
    );
    // No session may run on a link nobody lists: it is dropped at once, freeing the channel
    // for other apps (rule D4), not at shutdown.
    assert_eq!(
        timeout(Duration::from_millis(100), link_events.recv()).await,
        Ok(Some(TransportEvent::Disconnected(ADDR)))
    );
    assert!(h.devices().is_empty(), "{:?}", h.devices());
}

#[tokio::test(start_paused = true)]
async fn event_stream_ends_after_shutdown_start_on() {
    let mut h = start(Arc::new(xm4(INIT)));
    h.first("init", init_done).await;
    let mut second = h.manager().subscribe();
    let ticket = h.manager.take().unwrap().shutdown();
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&ticket)).await,
        Ok(Ok(()))
    );
    until_ended(&mut h.events).await;
    until_ended(&mut second).await;
}

/// The public entry, on its own runtime and real time.
#[test]
fn event_stream_ends_after_shutdown_start() {
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let manager = DeviceManager::start(
        transport,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([7; 32]),
    )
    .unwrap();
    let mut events = manager.subscribe();
    assert_eq!(manager.listed().wait(), Ok(()));
    assert_eq!(manager.shutdown().wait(), Ok(()));
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while events.blocking_recv().is_some() {}
        let _ = done_tx.send(());
    });
    // A bound only for a failing run; a passing run ends as soon as the stream does.
    assert_eq!(done_rx.recv_timeout(Duration::from_secs(30)), Ok(()));
}

/// Pins the `same_channel` check where a finished supervisor is joined: the old supervisor's end
/// must not mark the new entry as unsupervised, or the next listing starts a second supervisor.
#[tokio::test(start_paused = true)]
async fn old_supervisor_ending_does_not_unmark_the_new_entry() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    // The first supervisor's open answers (busy) only at 1000; the second's at 300 + 100.
    scripted.open_delay_ms.store(1000, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    scripted.open_delay_ms.store(100, Ordering::SeqCst);
    h.at(200).await;
    scripted.listed.store(true, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("listed again", |d| d.len() == 1).await;
    // After the old supervisor ended (1000) another listing must find the new entry supervised.
    h.at(1100).await;
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.at(1200).await;
    // Opens: the first at 0, the second at 200; the second's next open is its backoff retry at
    // 1300, after this check.
    assert_eq!(scripted.opens(), vec![0, 200]);
}
