//! Candidate uses the same unmodified storage module; only prefix.patch changes upstream paletted.rs.
pub mod paletted;
#[path = "../upstream/crates/horizon-core/src/storage.rs"]
pub mod storage;
