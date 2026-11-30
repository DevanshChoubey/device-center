//! An adapter that is off must not leave a device shown connected (rule A1), and must not
//! overwrite what a supervisor already says about its own device.

use crate::helpers::*;

use std::sync::Arc;

use dc_core::{Freshness, LinkState};
use dc_transport::{Transport, TransportError, TransportEvent};

#[tokio::test(start_paused = true)]
async fn adapter_off_leaves_a_supervised_lost_device_lost() {
    // Same drop as `device_gone_after_drop_stays_lost`, but the OS also loses its adapter: the
    // listing fails from then on. The supervisor sees its link drop and the listing fail, ends,
    // and leaves `Lost` with the values dated at the drop. The manager's own listing must not
    // turn that into `NotConnected`.
    let transport = xm4(INIT);
    let scripted = Arc::new(Scripted::new(transport.clone(), 0));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.first("init", init_done).await;
    h.at(3000).await;
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterOff);
    transport.set_connected(false);
    let s = h
        .first("lost", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    assert_eq!(s.link, LinkState::Lost { at: ms(3000) });
    // Let the manager list again, after the supervisor ended, while the adapter stays off.
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.at(60_000).await;
    let s = h.devices().remove(0);
    assert_eq!(s.link, LinkState::Lost { at: ms(3000) });
    assert_eq!(s.battery, battery_72(Freshness::Stale { since: ms(3000) }));
}
