// SPDX-License-Identifier: Apache-2.0
// Appended only to the exact generated mesh3 module. Flat original colors
// and opaque full cubes only; no AO/texture/light or geometry loss.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Rect{pub face:u8,pub plane:u8,pub u:u8,pub v:u8,pub width:u8,pub height:u8,pub material:u8}
fn axes(f:usize)->(usize,usize,usize){match f{0|1=>(0,2,1),2|3=>(1,0,2),4|5=>(2,0,1),_=>unreachable!()}}
fn at(f:usize,plane:usize,u:usize,v:usize)->[usize;3]{
    let (a,b,c)=axes(f);let mut x=[0;3];x[a]=plane;x[b]=u;x[c]=v;x
}
fn reserve_rect(out:&mut Vec<Rect>,limit:usize)->R<()>{
    if out.len()>=limit{return Err(Error::Limit)}
    if out.len()==out.capacity(){
        let cap=out.capacity().max(4).saturating_mul(2).min(limit);
        out.try_reserve_exact(cap-out.len()).map_err(|_|Error::Allocation)?;
        if out.capacity()>limit{*out=Vec::new();return Err(Error::Limit)}
    }Ok(())
}
pub fn greedy(o:&PayloadOwner<'_>,p:&Palette,expected:&Signature,out:&mut Vec<Rect>,limit:usize)->R<Stats>{
    out.clear();if limit>MAX_SECTION_VERTICES/6||out.capacity()>limit{return Err(Error::Limit)}
    if expected.policy!=p.fingerprint(){return Err(Error::Policy)}
    let v=views(o,p,expected.center.key)?;if v.signature!=*expected{return Err(Error::Stale)}
    let c=v.center.cells;let ns=&v.neighbors;
    let result=(||{
        let data:[u8;4096]=std::array::from_fn(|i|p.classify(c[i]));
        let mut st=Stats::default();st.unsupported_cells=data.iter().filter(|&&id|id==UNSUP).count()as u32;
        if !data.iter().any(|id|(1..=7).contains(id)){return Ok(st)}
        let borders=class_borders(ns,p);
        for f in 0..6{for plane in 0..16{
            let mut mask=[0u8;256];
            for vv in 0..16{for u in 0..16{
                let [x,y,z]=at(f,plane,u,vv);let i=y*256+z*16+x;let id=data[i];
                if id==0||id==UNSUP{continue}
                match neighbor_class(&data,&borders,i,x,y,z,f){0=>{mask[vv*16+u]=id;st.known_faces+=1},1..=7=>{},UNSUP|MISSING=>st.deferred_faces+=1,_=>return Err(Error::Invariant)}
            }}
            for vv in 0..16{let mut u=0;while u<16{
                let id=mask[vv*16+u];if id==0{u+=1;continue}
                let mut w=1;while u+w<16&&mask[vv*16+u+w]==id{w+=1}
                let mut h=1;while vv+h<16&&(0..w).all(|du|mask[(vv+h)*16+u+du]==id){h+=1}
                reserve_rect(out,limit)?;
                out.push(Rect{face:f as u8,plane:plane as u8,u:u as u8,v:vv as u8,width:w as u8,height:h as u8,material:id});
                for dv in 0..h{mask[(vv+dv)*16+u..(vv+dv)*16+u+w].fill(0)}
                u+=w;
            }}
        }}
        Ok(st)
    })();if result.is_err(){out.clear()}result
}
pub fn rect_vertices(r:Rect,p:&Palette)->R<[Vertex;6]>{
    let f=usize::from(r.face);if f>=6||r.plane>=16||r.u>=16||r.v>=16||r.width==0||r.height==0||
        u16::from(r.u)+u16::from(r.width)>16||u16::from(r.v)+u16::from(r.height)>16||!(1..=7).contains(&r.material){return Err(Error::Invariant)}
    let [x,y,z]=at(f,r.plane as usize,r.u as usize,r.v as usize);
    let (a,b,c)=axes(f);let base=[x as f32,y as f32,z as f32];
    let color=p.colors[r.material as usize][f];
    Ok([0,1,2,0,2,3].map(|j|{let mut v=FACES[f].corners[j];v[b]*=r.width as f32;v[c]*=r.height as f32;debug_assert!(v[a]==0.||v[a]==1.);Vertex{position:std::array::from_fn(|i|base[i]+v[i]),color}}))
}
