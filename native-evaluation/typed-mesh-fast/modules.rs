// SPDX-License-Identifier: Apache-2.0
// Compile the actual existing 0.12 typed runtime and world code as the baseline.
#[path="../voxel-opt/native/world.rs"]pub mod world;
#[path="../voxel-opt/native/game.rs"]mod game;
#[path="../native-world-slots/slots.rs"]mod slots;
#[path="../native-world-slots/store.rs"]mod store;
#[path="../native-world-slots/android_store.rs"]mod android_store;
#[path="../voxel-opt/native/typed_runtime.rs"]mod typed_runtime;
mod candidate;mod fixtures;
