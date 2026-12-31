//! Exact hot read path oracle: existing stamped view and independent
//! signed origin/local arithmetic, lifecycle and bounds.
use super::*;
fn k(x:i32,z:i32)->Key{Key{x,z}}
fn lim(r:u8)->Limits{let n=(2*usize::from(r)+1).pow(2)*2+1;Limits{max_owned_payloads:n,max_owned_payload_bytes:(n-1)*HOT_BYTES+codec::MAX_BYTES}}
fn raw(key:Key,seed:u32)->[u16;CELLS]{
    // Mixed valid builtin and high extension states, includes actual 0.
    let a=[0u16,1,2,3,72,256,257,5,9];let mut h=seed^key.x as u32^(key.z as u32).rotate_left(13);
    std::array::from_fn(|i|{h=h.wrapping_mul(1664525).wrapping_add(1013904223);a[((h^i as u32)%9)as usize]})
}
fn cold(reg:&Registry,key:Key,layer:i32,seed:u32)->ColdSection{
    ColdSection::encode(reg,reg.fingerprint(),[key.x*16,layer*16,key.z*16],&raw(key,seed)).unwrap()
}
fn stage<const S:bool>(w:&mut Owner<S>,reg:&Registry,req:Request,layer:i32,seed:u32){
    let keys=w.incoming(req).unwrap().to_vec();
    for key in keys{w.stage(req,key,cold(reg,key,layer,seed).bytes()).unwrap()}
}
fn compare_key<const S:bool>(w:&Owner<S>,key:Key){
    let a=w.view(key);let b=w.view_cells(key);assert_eq!(a.as_ref().map(|x|x.cells),b);
    assert_eq!(w.cell(key,CELLS),Err(Error::Coordinate));
    assert_eq!(w.cell(key,usize::MAX),Err(Error::Coordinate));
    if let Some(v)=a{
        // Check all 4096 independently reconstructed block coordinates,
        // including local boundaries and signed origin edges.
        for i in 0..CELLS{
            let x=v.origin[0]+(i%16)as i32;let y=v.origin[1]+(i/256)as i32;let z=v.origin[2]+((i/16)%16)as i32;
            let q=v.cells[i];assert_eq!(w.cell(key,i),Ok(Some(q)));assert_eq!(w.block_cell(x,y,z),Some(q));
            assert_eq!(w.get(key,i).unwrap().map(|x|x.raw()),Some(q));
        }
        assert_eq!(w.block_cell(v.origin[0],v.origin[1]-1,v.origin[2]),None);
        assert_eq!(w.block_cell(v.origin[0],v.origin[1]+16,v.origin[2]),None);
    }else{assert_eq!(w.cell(key,0),Ok(None));assert_eq!(w.cell(key,CELLS-1),Ok(None));}
}
fn window<const S:bool>(w:&Owner<S>,c:Key,r:u8){
    let d=i32::from(r);
    for x in c.x-d-1..=c.x+d+1{for z in c.z-d-1..=c.z+d+1{compare_key(w,k(x,z));}}
    for key in [k(i32::MIN,i32::MAX),k(i32::MAX,i32::MIN),k(c.x+(2*d+1)*11,c.z),k(c.x,c.z-(2*d+1)*11)]{
        compare_key(w,key);assert!(w.view_cells(key).is_none());
    }
    for (x,y,z) in [(i32::MIN,i32::MIN,i32::MIN),(i32::MAX,i32::MAX,i32::MAX),(i32::MIN,0,i32::MAX),(i32::MAX,0,i32::MIN)]{
        assert_eq!(w.block_cell(x,y,z),None);
    }
}
#[test]fn committed_only_staged_cancel_alias_reload_and_dirty(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    let mut w=Owner::<true>::new(&reg,1,-2,lim(1)).unwrap();
    window(&w,k(0,0),1);
    let initial=w.begin_move(k(-1,-1),Format::Mcc1).unwrap();
    stage(&mut w,&reg,initial,-2,11);window(&w,k(-1,-1),1); // no visible stage
    w.commit(initial).unwrap();window(&w,k(-1,-1),1);
    let key=k(-2,-1);let old=w.entry(key).unwrap().stamp;let before=w.view_cells(key).unwrap()[7];
    let req=w.begin_move(k(0,-1),Format::Mcc1).unwrap();
    let incoming=w.incoming(req).unwrap().to_vec();
    assert_eq!(w.commit(req),Err(Error::Incomplete));
    let b=cold(&reg,incoming[0],-2,33);let mut corrupt=b.bytes().to_vec();corrupt[60]^=1;
    assert!(w.stage(req,incoming[0],&corrupt).is_err());assert_eq!(w.view_cells(incoming[0]),None);
    w.stage(req,incoming[0],b.bytes()).unwrap();assert_eq!(w.view_cells(incoming[0]),None);
    assert_eq!(w.cell(key,7),Ok(Some(before)));
    w.cancel(req).unwrap();window(&w,k(-1,-1),1);
    let line=if before==256{"native_demo:b"}else{"native_demo:a"};
    let changed=w.edit_line(old,7,line).unwrap();
    assert_ne!(old,changed);assert_eq!(w.cell(key,7),Ok(reg.parse_line(line).ok().map(|x|x.raw())));
    assert_eq!(w.edit_line(old,7,"minecraft:air"),Err(Error::Stale));
    assert_eq!(w.begin_move(k(0,-1),Format::Mcc1),Err(Error::Planner(residency::Error::Dirty)));
    let save=w.snapshot(changed).unwrap();w.acknowledge_saved(changed,save.bytes()).unwrap();w.set_pinned(changed,true).unwrap();
    assert_eq!(w.begin_move(k(0,-1),Format::Mcc1),Err(Error::Planner(residency::Error::Pin)));
    window(&w,k(-1,-1),1);w.set_pinned(changed,false).unwrap();
    let req=w.begin_move(k(0,-1),Format::Mcc1).unwrap();stage(&mut w,&reg,req,-2,33);window(&w,k(-1,-1),1);w.commit(req).unwrap();
    assert_eq!(w.cell(key,7),Ok(None));window(&w,k(0,-1),1);
    let reload=w.begin_move(k(-1,-1),Format::Mcc1).unwrap();
    let keys=w.incoming(reload).unwrap().to_vec();
    for key2 in keys{let c=cold(&reg,key2,-2,99);w.stage(reload,key2,if key==key2{save.bytes()}else{c.bytes()}).unwrap();}
    w.commit(reload).unwrap();window(&w,k(-1,-1),1);
    assert_ne!(w.entry(key).unwrap().stamp,changed);
    assert_eq!(w.edit_line(changed,7,"minecraft:air"),Err(Error::Stale));
    assert_eq!(w.cell(key,7),Ok(reg.parse_line(line).ok().map(|x|x.raw())));
}
#[test]fn extreme_layer_origin_and_teleports_both_planner_paths(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    for layer in [-MAX_COORD,0,MAX_COORD]{
        let(mut a,mut b)=(Owner::<false>::new(&reg,1,layer,lim(1)).unwrap(),Owner::<true>::new(&reg,1,layer,lim(1)).unwrap());
        for (t,c) in [k(-MAX_COORD+1,-MAX_COORD+1),k(-1,-1),k(0,0),k(1,0),k(MAX_COORD-1,MAX_COORD-1),k(-1,-1)].into_iter().enumerate(){
            let p=a.begin_move(c,Format::Mcc1).unwrap();let q=b.begin_move(c,Format::Mcc1).unwrap();
            stage(&mut a,&reg,p,layer,t as u32);stage(&mut b,&reg,q,layer,t as u32);
            a.commit(p).unwrap();b.commit(q).unwrap();window(&a,c,1);window(&b,c,1);
            for x in c.x-1..=c.x+1{for z in c.z-1..=c.z+1{let key=k(x,z);assert_eq!(a.view_cells(key),b.view_cells(key));}}
        }
    }
}
#[test]fn varying_mixed_moves_all_coordinates_and_known_air(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();let mut w=Owner::<false>::new(&reg,2,1,lim(2)).unwrap();
    let(mut c,mut h)=(k(-6,-3),0x982171acd1b6u64);
    for t in 0..45{
        h=h.wrapping_mul(6364136223846793005).wrapping_add(1);
        c=if t%7==0{k((h%71)as i32-35,((h>>13)%71)as i32-35)}else{k(c.x+(h%3)as i32-1,c.z+((h>>13)%3)as i32-1)};
        let req=w.begin_move(c,Format::Mcc1).unwrap();stage(&mut w,&reg,req,1,t);w.commit(req).unwrap();
        window(&w,c,2);
        let e=w.entry(c).unwrap();let before=w.memory();
        let n=(h as usize)%CELLS;let stamp=w.edit_line(e.stamp,n,"minecraft:air").unwrap();
        assert_eq!(w.cell(c,n),Ok(Some(0)));
        let v=w.view(c).unwrap();assert_eq!(v.cells[n],0);
        assert_eq!(w.block_cell(v.origin[0]+(n%16)as i32,v.origin[1]+(n/256)as i32,v.origin[2]+((n/16)%16)as i32),Some(0));
        let now=w.memory();assert_eq!(before.resident_payload_bytes,now.resident_payload_bytes);
        let snap=w.snapshot(stamp).unwrap();w.acknowledge_saved(stamp,snap.bytes()).unwrap();
    }
}
