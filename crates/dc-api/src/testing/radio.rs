//! `FakeRadio` and its scripts for scan and pairing tests (cargo feature `fake-radio`, off by
//! default). `dc_transport::FakeRadio` is re-exported by [`super`], so a front end has one module
//! to import.

use std::sync::Arc;

pub use dc_transport::{Expect, FakeRadio, PairScript, PairStep, RadioScript};

/// The payload types of a [`RadioScript`], so a front end's tests can build one without importing
/// `dc-transport` (rule C1).
/// The adapter's state, as a script reports it.
pub use dc_transport::AdapterState;
/// A device seen while scanning: a [`ScanEvent::Found`] holds one.
pub use dc_transport::Nearby;
/// Why a scripted pairing fails (`PairStep::Fail`).
pub use dc_transport::PairError;

/// A scripted scan event.
pub use dc_transport::ScanEvent;

/// A scripted radio for [`start_on`](super::start_on): scanning, pairing, a paired list and forget.
/// The returned handle also reads the radio's counters (`scanning`, `pair_calls`, `cancels`,
/// `forget_calls`) while the manager owns a clone of it as its transport.
#[must_use]
pub fn radio(script: RadioScript) -> Arc<FakeRadio> {
    Arc::new(FakeRadio::new(script))
}
