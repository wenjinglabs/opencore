// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
extern crate self as streaming_world_delta_store;
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod service;mod delta;mod generator;mod durable;mod filesdir;mod store;
mod digest;
#[cfg(test)]mod store_tests;
#[cfg(test)]mod verify;
#[cfg(test)]mod host_oracle;
#[cfg(not(test))]mod arm;
