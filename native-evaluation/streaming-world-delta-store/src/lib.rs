//! Isolated one-world SWD1 durable store; no existing VXL/VXS/NWP paths.
#![deny(unsafe_op_in_unsafe_fn)]
#[path="../../streaming-world-delta/delta.rs"]pub mod delta;
pub mod store;
#[cfg(test)]mod store_tests;
