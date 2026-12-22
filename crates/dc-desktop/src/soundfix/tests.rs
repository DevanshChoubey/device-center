//! Expected values do not come from this code. Response peaks were computed in floating point with
//! the W3C Audio EQ Cookbook formulas (<https://www.w3.org/TR/audio-eq-cookbook/>, read 2026-12-22),
//! shelves with S = 1 as `PipeWire` 1.0.5 `module-filter-chain/biquad.c` runs them.

mod engine;
mod math;
mod parser;
mod service;
