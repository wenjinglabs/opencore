// SPDX-License-Identifier: Apache-2.0
#[path="../section-payload-owner/owner.rs"]mod owner;
#[path="../voxel-opt/native/world.rs"]pub mod world;
mod controller;mod section_play;mod fixtures;
use owner::{Key,Format,Limits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Frame,Session,NoCache,CellCache16,LookupCache};
fn probe<C:LookupCache>(seed:u32)->u64{
    let reg=fixtures::registry();
    let frame=Frame::new(Key{x:-((seed%127)as i32),z:-((seed%113)as i32)},0,-2).unwrap();
    let inputs=fixtures::inputs(&reg,None,frame,0,Format::Mcc1,fixtures::shape_flat);
    let mut s=Session::<false,C>::load(&reg,frame,Limits{max_owned_payloads:3,max_owned_payload_bytes:2*HOT_BYTES+MAX_BYTES},Format::Mcc1,&fixtures::refs(&inputs),[8.5,1.01,8.5]).unwrap();
    for _ in 0..64{s.step(0.0167,0.,0.5,0.,0.,0).unwrap();}
    let p=s.pose();u64::from(p.0[0].to_bits())<<32|u64::from(p.0[2].to_bits())
}
/// Compile-only probe of actual owner + controller instantiation. No NDK
/// JNI or Android runtime test, no external input or game files.
#[unsafe(no_mangle)]
pub extern "C" fn signed_section_compile_probe(seed:u32)->u64{
    probe::<NoCache>(seed)^probe::<CellCache16>(seed)
}
