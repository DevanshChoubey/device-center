//! BlueZ scanning (Galaxy Task 17 owns this module). Until then it answers as a platform with no
//! scan backend does, so nothing claims a scan it cannot do.

use bluer::Session;
use tokio::runtime::Handle;

use crate::BoxFuture;
use crate::radio::{ScanSession, not_on_this_platform_scan};

/// Starts a scan on `session`, its tasks running on `runtime`.
#[allow(
    dead_code,
    reason = "called by BluezTransport::scan; the body is Task 17's"
)]
pub(crate) fn scan<'a>(_session: &'a Session, _runtime: &'a Handle) -> BoxFuture<'a, ScanSession> {
    Box::pin(async { not_on_this_platform_scan() })
}
