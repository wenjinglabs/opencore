// SPDX-License-Identifier: Apache-2.0
// Exact durable controller/store module closure, same original single Game.
include!("../streaming-edit-durable/modules.rs");
#[path="../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../compact-streaming-vertices/compact_mesh.rs"]mod compact_mesh;
#[path="renderer_float.rs"]mod renderer;
#[path="renderer_packed.rs"]mod compact_renderer;
#[path="../streaming-playable-host/reference.rs"]mod reference;
#[path="../voxel-opt/native/render.rs"]mod render;
