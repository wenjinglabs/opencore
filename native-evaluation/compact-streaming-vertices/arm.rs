// SPDX-License-Identifier: Apache-2.0
//! Cross-link proof only: compiled/linked, not run on an Android device.
include!("modules.rs");
#[unsafe(no_mangle)]
pub extern "C" fn opencore_compact_streaming_compile_probe(seed:u32)->i32{
    let reg=fixtures::registry();
    let Ok(frame)=section_play::Frame::new(owner::Key{x:-1,z:-1},1,0)else{return -1};
    let input=fixtures::inputs(&reg,None,frame,1,owner::Format::Mcc1,|x,y,z|{
        if y==0{1+((x.wrapping_add(z).wrapping_add(seed as i32)).unsigned_abs()%7)as usize}else{0}
    });
    let limits=owner::Limits{max_owned_payloads:19,max_owned_payload_bytes:18*owner::HOT_BYTES+owner::codec::MAX_BYTES};
    let Ok(s)=section_play::Session::<true>::load(&reg,frame,limits,owner::Format::Mcc1,&fixtures::refs(&input),[8.,1.01,8.])else{return -2};
    let Ok(p)=compact_mesh::Palette::new(&reg)else{return -3};
    let limits=renderer::Limits{max_sections:9,max_cache_entries:9,max_cached_bytes:4*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
    let Ok(mut r)=compact_renderer::SectionRenderer::new(limits,&p)else{return -4};
    let drawn=r.draw(&s,&p,160,120).is_ok();
    let cleaned=r.destroy().is_ok();
    i32::from(drawn&&cleaned)
}
