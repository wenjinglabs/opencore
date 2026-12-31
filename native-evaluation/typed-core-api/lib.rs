// SPDX-License-Identifier: Apache-2.0
//! Same typed storage and original mesh sources, not a new engine.
#[path="../section-world/world.rs"]pub mod world;
#[path="../typed-section-mesh/mesh.rs"]pub mod mesh;
pub mod core;
pub mod ffi;
pub use core::{TypedCore,Status,CoreError,MeshMode,MeshInfo};
#[cfg(test)]mod tests;
