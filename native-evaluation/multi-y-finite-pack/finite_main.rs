// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod service;mod delta;mod generator;mod digest;
#[path="native-mod-manifest/manifest.rs"]mod manifest;
#[path="native-mod-crafting/crafting.rs"]mod crafting;
mod pair;mod finite;
#[cfg(test)]mod host_oracle;
#[cfg(test)]mod verify_finite;
#[cfg(not(test))]mod finite_arm;
