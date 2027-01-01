//! Device manager tests over recorded transports, on tokio's paused clock.
//!
//! The manager runs on the test's runtime (`dc_api::testing::start_on`); the clock follows
//! tokio's paused time from the moment the manager starts, so fixture times (milliseconds after
//! each `open`) are reading times for the first link.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "integration-test helpers outside #[test] functions"
)]

mod adapter_off;
mod basic;
mod bose;
mod contended;
mod earbuds;
mod edifier;
mod forget;
mod galaxy;
mod galaxy_find;
mod gfps;
mod helpers;
mod jbl;
mod json;
mod lifecycle;
mod link_change;
mod listed_by_name;
mod nothing;
mod nothing_ear1;
mod nothing_pacing;
mod nothing_replay;
mod nothing_writes;
mod oppo_find;
mod oppo_unnamed;
mod pixel;
mod reasons;
mod soundcore;
mod soundcore_named;
mod soundcore_r50i;
mod unread;
