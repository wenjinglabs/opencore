// SPDX-License-Identifier: Apache-2.0
// Exact standalone QA filesDir and store modules resolve the SAME root
// Delta types via this crate alias; no duplicate codec or adapted syscall.
extern crate self as streaming_world_delta_store;
#[path="../../streaming-world-delta/delta.rs"]pub mod delta;
#[path="../../streaming-world-delta-store/src/store.rs"]pub mod store;
#[path="../../streaming-world-delta-filesdir/src/lib.rs"]mod filesdir;
#[path="../../section-payload-owner/owner.rs"]mod owner;
#[path="../../voxel-opt/native/world.rs"]pub mod world;
#[path="../../streaming-edit-bridge/controller.rs"]mod controller;
#[path="../../streaming-edit-bridge/generator.rs"]mod generator;
#[path="../../state-registry-v2/sha256.rs"]mod digest;
mod section_play;
pub use section_play::durable;
#[cfg(test)]#[path="../../signed-section-game/controller.rs"]mod old_controller;
#[cfg(test)]#[path="../../streaming-world-delta-store/src/store_tests.rs"]mod store_tests;
// The frozen filesDir QA child process names its standalone test
// tests::busy_child_only. This test-only root-name compatibility shim
// preserves that exact synthetic lease check in our nested source harness;
// no changes to frozen adapter or production API.
#[cfg(test)]mod tests{
    #[test]fn busy_child_only(){
        let Some(path)=std::env::var_os("SWD_FILESDIR_SYNTHETIC_BUSY_CHILD")else{return};
        let id=crate::delta::Identity{seed:913,generator:[0x13;32],registry:[0x42;32],world:[0x71;16]};
        let limits=crate::delta::Limits{entries:16,peak_backing:64*1024};
        fn base(id:crate::delta::Identity,k:crate::delta::Key)->u8{(id.seed.wrapping_add(k.x).wrapping_add(k.z).wrapping_add(i32::from(k.cell))&7)as u8}
        assert!(matches!(crate::filesdir::open_app_files_dir(std::fs::File::open(path).unwrap(),id,limits,base as fn(crate::delta::Identity,crate::delta::Key)->u8),Err(crate::filesdir::AdapterError::Store(crate::store::Error::Busy))));
    }
}
