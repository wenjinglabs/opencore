// SPDX-License-Identifier: Apache-2.0
//! Compile-time target layout proof only, no runtime/physical memory claim.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;
#[cfg(common_editor)]mod delta;
#[cfg(common_editor)]mod generator;
#[unsafe(no_mangle)]pub static oc_session_inline:[u8;size_of::<original::OriginalSession<'static>>()]=[0;size_of::<original::OriginalSession<'static>>()];
#[unsafe(no_mangle)]pub static oc_window_inline:[u8;size_of::<adapter::WindowSession<'static>>()]=[0;size_of::<adapter::WindowSession<'static>>()];
