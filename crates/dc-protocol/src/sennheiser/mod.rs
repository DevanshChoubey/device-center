//! The Sennheiser wire protocol and model table.
//!
//! Sennheiser headphones are recognised by one vendor service UUID
//! ([`SENNHEISER_UUID`](crate::model::SENNHEISER_UUID)); the model is learned after connecting,
//! from the model-id reply, so [`model`] holds a table and a parser, not a detector.

/// The frame codec.
pub mod frame;
/// Decoding frames into messages.
pub mod message;
/// The model table and model-id parsing.
pub mod model;
/// Requests and writes.
pub mod request;
/// Masking personal data in recordings.
pub mod scrub;
/// Typed values carried by messages.
pub mod values;
