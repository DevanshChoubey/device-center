// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsSocket.js
// (writes :325-482), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Pixel Buds writes. Task 8 fills this in; until then every setting is refused.

use tokio::sync::oneshot;

use super::{Session, Stop};
use crate::{ApiError, Setting, WriteOutcome};

impl Session {
    #[allow(
        clippy::unused_async,
        clippy::unused_async_trait_impl,
        reason = "the confirmed write of the next commit sends and waits here"
    )]
    pub(super) async fn set(
        &mut self,
        _setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        let _ = reply.send(Err(ApiError::NotSupported {
            reason: "Pixel Buds settings cannot be changed yet",
        }));
        Ok(())
    }
}
