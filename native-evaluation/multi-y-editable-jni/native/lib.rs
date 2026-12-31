// SPDX-License-Identifier: Apache-2.0
//! Isolated original editable 3D JNI. No production app or old slots.
#![allow(dead_code)]
extern crate self as streaming_world_delta_store;
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod delta;mod generator;mod durable;mod filesdir;mod store;mod digest;
mod bridge;mod abi;
#[cfg(scene_edit_jni_test)]mod host_oracle;
