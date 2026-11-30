//! BlueZ pairing (Galaxy Task 10 owns this module). Until then it answers as a platform with no
//! pairing backend does.

use bluer::Session;
use tokio::runtime::Handle;

use crate::radio::{PairError, PairSession};
use crate::{BoxFuture, BtAddr};

/// Serialises pairings: BlueZ's agent is one per client, so one pairing runs at a time.
#[derive(Default)]
#[allow(dead_code, reason = "Task 10 locks it")]
pub(crate) struct PairSlot(tokio::sync::Mutex<()>);

/// Pairs with `addr` on `session`, its tasks running on `runtime`, holding `slot` meanwhile.
pub(crate) fn pair<'a>(
    _session: &'a Session,
    _runtime: &'a Handle,
    _slot: &'a PairSlot,
    _addr: BtAddr,
) -> BoxFuture<'a, Result<PairSession, PairError>> {
    Box::pin(async { Err(PairError::NotOnThisPlatform) })
}
