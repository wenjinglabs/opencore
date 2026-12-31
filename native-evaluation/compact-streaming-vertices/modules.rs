// SPDX-License-Identifier: Apache-2.0
#[path="../section-payload-owner/owner.rs"]mod owner;
#[path="../voxel-opt/native/world.rs"]pub mod world;
#[path="../signed-section-game/controller.rs"]mod controller;
#[path="../signed-section-game/section_play.rs"]mod section_play;
#[path="../signed-section-game/fixtures.rs"]mod fixtures;
#[path="../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../streaming-playable-host/renderer.rs"]mod renderer;
#[cfg(not(compact_vertex_v1))]mod compact_mesh;
#[cfg(compact_vertex_v1)]#[path="compact_mesh_v1.rs"]mod compact_mesh;
mod compact_renderer;
