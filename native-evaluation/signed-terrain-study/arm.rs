// SPDX-License-Identifier: Apache-2.0
//! Compile/link proof only; not run on ARM/Android.
include!("modules.rs");
#[unsafe(no_mangle)]
pub extern "C" fn opencore_original_terrain_compile_probe(seed:u32,x:i32,z:i32)->usize{
 let mut names=section_play::ORIGINAL.to_vec();names.push(section_play::UNSUPPORTED);
 let Ok(r)=owner::Registry::new(&names)else{return 0};
 let Ok(t)=terrain::Terrain::new(&r,seed)else{return 0};
 let k=owner::Key{x,z};let mut raw=[0u16;owner::codec::CELLS];
 if t.fill_tile_columns(&r,k,0,&mut raw).is_err(){return 0}
 let Ok(a)=owner::codec::ColdSection::encode(&r,r.fingerprint(),[x*16,0,z*16],&raw)else{return 0};
 let Ok(b)=t.encode_direct(&r,k,0)else{return 0};
 if a.bytes()!=b.bytes(){return 0}b.backing_bytes()
}
