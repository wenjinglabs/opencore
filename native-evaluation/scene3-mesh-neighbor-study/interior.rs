// SPDX-License-Identifier: Apache-2.0
// Appended only to isolated generated exact mesh3. No retained data, no
// alternate air/unknown authority, no change to vertex order or bounds.
fn emit_interior(p:&Palette,out:&mut Vec<Vertex>,limit:usize,c:&[u16;4096],ns:&[Option<OwnedView<'_>>;6])->R<Stats>{
    emit_interior_impl::<true>(p,out,limit,c,ns)
}
fn emit_interior_impl<const SAME:bool>(p:&Palette,out:&mut Vec<Vertex>,limit:usize,c:&[u16;4096],ns:&[Option<OwnedView<'_>>;6])->R<Stats>{
    let mut st=Stats::default();
    for y in 0..16{for z in 0..16{for x in 0..16{
        let i=y*256+z*16+x;let raw=c[i];let id=p.classify(raw);
        if id==0{continue}if id==UNSUP{st.unsupported_cells+=1;continue}if !(1..=7).contains(&id){return Err(Error::Invariant)}
        // Interior has six validated cells in the same immutable payload.
        // Equal raw to already validated opaque center proves each opaque.
        // No assumption about a global raw ID, outside halo or material.
        let n=if x>0&&x<15&&y>0&&y<15&&z>0&&z<15{
            let raw_n=[c[i+1],c[i-1],c[i+256],c[i-256],c[i+16],c[i-16]];
            if SAME&&raw_n.iter().all(|&v|v==raw){continue}
            raw_n.map(|v|p.classify(v))
        }else{
            // Exact same six checked indexed opposite-border lookups,
            // explicit missing/unsupported retained even when not exposed.
            std::array::from_fn(|f|raw_indexed(c,ns,i,x,y,z,f).map_or(MISSING,|v|p.classify(v)))
        };
        // Original face order, vertex positions, colors, growth sequence,
        // error semantics and deferred counts. No greed/merging/reordering.
        for(f,face)in FACES.iter().enumerate(){
            match n[f]{0=>{},1..=7=>continue,UNSUP|MISSING=>{st.deferred_faces+=1;continue},_=>return Err(Error::Invariant)}
            reserve6(out,limit)?;let color=p.colors[id as usize][f];
            let quad=[0,1,2,0,2,3].map(|j|{let[u,v,w]=face.corners[j];Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color}});
            out.extend_from_slice(&quad);st.known_faces+=1;
        }
    }}}
    debug_assert_eq!(out.len(),st.known_faces as usize*6);Ok(st)
}
