// SPDX-License-Identifier: Apache-2.0
//! Crate root for the exact typed-core Rust sources linked into voxelpreview.
//! No copied implementations, no standalone dynamic library, and no tc_*/FFI
//! module, global handle table or staged transfer machinery.
#[path="../../section-world/world.rs"] pub mod world;
#[path="../../typed-section-mesh/mesh.rs"] pub mod mesh;
#[path="../../typed-core-api/core.rs"] pub mod core;
pub use core::{TypedCore,MeshMode,Status,CoreError,MeshInfo};
