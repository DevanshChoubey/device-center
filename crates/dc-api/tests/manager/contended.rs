//! A control channel that something else keeps closing, such as a phone that wants it too.

use crate::helpers::*;

use std::sync::Arc;

use dc_transport::Transport;

#[tokio::test(start_paused = true)]
async fn a_channel_closed_again_and_again_is_reopened_ever_more_slowly() {
    // Behaviour defined here (see src/manager/steady.rs). Every link works and is closed 3 s
    // after its open. The first two closes are each followed by the first delay (1 s), the
    // later ones by the rest of the default schedule: 2, 5, 10, 30 and 30 s.
    let scripted = Arc::new(Scripted::new(xm4(INIT).disconnect_at(3000), 0));
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(110_000).await;
    assert_eq!(
        scripted.opens(),
        vec![0, 4000, 8000, 13_000, 21_000, 34_000, 67_000, 100_000]
    );
}
