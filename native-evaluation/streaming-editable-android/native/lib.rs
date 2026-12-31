// SPDX-License-Identifier: Apache-2.0
//! Isolated original editable streaming preview JNI crate. No foreign assets,
//! no Java engine, no second gameplay implementation.
include!("modules.rs");
#[path="../../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../../streaming-playable-host/renderer.rs"]mod renderer;
