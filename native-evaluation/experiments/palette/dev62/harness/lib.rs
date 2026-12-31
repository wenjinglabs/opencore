//! Minimal crate boundary for the two unchanged, MIT-licensed Starling modules.
//! They use only std and each other. See ../upstream/LICENSE and THIRD_PARTY_NOTICES.md.
#[path = "../upstream/crates/horizon-core/src/paletted.rs"]
pub mod paletted;
#[path = "../upstream/crates/horizon-core/src/storage.rs"]
pub mod storage;
