// SPDX-License-Identifier: Apache-2.0
//! Isolated original bounded 3D CPU/GL JNI bridge. No file or network API.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod service;mod bridge;
#[cfg(service_fault)]mod host_oracle;
