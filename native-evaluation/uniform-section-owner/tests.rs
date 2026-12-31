use super::*;
use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell,collections::BTreeMap};
thread_local!{
    static COUNTING:Cell<bool>=const {Cell::new(false)};
    static ALLOCS:Cell<usize>=const {Cell::new(0)};
}
struct Alloc;
fn counted(){if COUNTING.try_with(Cell::get).unwrap_or(false){let _=ALLOCS.try_with(|x|x.set(x.get()+1));}}
unsafe impl GlobalAlloc for Alloc{
    unsafe fn alloc(&self,l:Layout)->*mut u8{counted();unsafe{System.alloc(l)}}
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{counted();unsafe{System.alloc_zeroed(l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{counted();unsafe{System.realloc(p,l,n)}}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static TEST_ALLOC:Alloc=Alloc;
fn no_alloc<T>(f:impl FnOnce()->T)->T{
    ALLOCS.with(|n|n.set(0));COUNTING.with(|c|c.set(true));let out=f();COUNTING.with(|c|c.set(false));
    assert_eq!(ALLOCS.with(Cell::get),0);out
}
fn k(x:i32,z:i32)->Key{Key{x,z}}
fn orig(k:Key,layer:i32)->[i32;3]{[k.x*16,layer*16,k.z*16]}
fn limits(r:u8,bytes:usize)->Limits{Limits{max_owned_payloads:2*(2*usize::from(r)+1).pow(2)+1,max_owned_payload_bytes:bytes}}
fn uniform(reg:&Registry,k:Key,layer:i32,raw:u16)->ColdSection{
    ColdSection::encode(reg,reg.fingerprint(),orig(k,layer),&[raw;CELLS]).unwrap()
}
fn varied(reg:&Registry,k:Key,layer:i32,seed:u64)->ColdSection{
    let mut h=seed^(k.x as u64).rotate_left(21)^(k.z as u64);
    let ids=[0u16,1,3,5,72,256,257];
    let mut data=[0;CELLS];
    if h%5<3{data.fill(ids[(h%7)as usize]);}
    else{for(i,x)in data.iter_mut().enumerate(){h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*x=ids[((h^i as u64)%7)as usize]}}
    ColdSection::encode(reg,reg.fingerprint(),orig(k,layer),&data).unwrap()
}
fn repair_crc(b:&mut[u8]){
    let n=b.len();let c=codec::crc32(&b[..n-4]);b[n-4..].copy_from_slice(&c.to_le_bytes())
}
fn diff_parse(reg:&Registry,b:&[u8]){
    let a=no_alloc(||parse_uniform(reg,b));
    let old=ColdSection::parse(reg,b);
    assert_eq!(a.is_ok(),old.as_ref().is_ok_and(|c|c.width()==0));
    if let (Ok((o,raw)),Ok(c))=(a,old){assert_eq!(o,c.origin());let mut cells=[42;CELLS];c.decode_into(reg,&mut cells,DecodePath::Adaptive).unwrap();assert_eq!(cells,[raw;CELLS]);}
}
#[test]fn width0_exact_no_heap_and_canonical_wire_differential(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    for raw in 0..400u16{
        if reg.from_raw(raw).is_none(){continue}
        for key in [k(-MAX_COORD,MAX_COORD),k(0,0),k(-1,2)]{
            let c=uniform(&reg,key,-MAX_COORD,raw);
            assert_eq!(c.width(),0);assert_eq!(c.bytes().len(),UNIFORM_BYTES);
            assert_eq!(no_alloc(||parse_uniform(&reg,c.bytes())),Ok((orig(key,-MAX_COORD),raw)));
            assert_eq!(encode_uniform(&reg,orig(key,-MAX_COORD),raw).unwrap().bytes(),c.bytes());
        }
    }
    let c=uniform(&reg,k(-1,0),-2,256);let b=c.bytes();
    for i in 0..=b.len(){diff_parse(&reg,&b[..i]);}
    let mut extra=b.to_vec();extra.push(0);diff_parse(&reg,&extra);
    for i in 0..b.len(){
        for v in [1u8,7,128,255]{
            let mut x=b.to_vec();x[i]^=v;diff_parse(&reg,&x);
            if i<b.len()-4{repair_crc(&mut x);diff_parse(&reg,&x);}
        }
    }
    let mut h=0x8c71a39b_u64;
    for _ in 0..1024{
        let mut x=b.to_vec();
        for _ in 0..3{h=h.wrapping_mul(6364136223846793005).wrapping_add(1);let i=(h as usize)%(x.len()-4);x[i]^=(h>>27)as u8;}
        repair_crc(&mut x);diff_parse(&reg,&x);
    }
    let other=Registry::builtin_only();diff_parse(&other,b);
}
#[test]fn zero_payload_cap_no_alloc_stage_distinct_missing_and_underdeclared_abort(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    let mut w=UniformOwner::<false>::new(&reg,1,-1,limits(1,0)).unwrap();
    let c=k(-1,0);let req=w.begin_move(c,0).unwrap();let mut keys=w.incoming(req).unwrap().to_vec();
    let mut expected=BTreeMap::new();
    for(i,&key)in keys.iter().enumerate(){
        let raw=[0,3,256][i%3];expected.insert(key,raw);
        let b=uniform(&reg,key,-1,raw);
        no_alloc(||w.stage(req,key,b.bytes())).unwrap();assert_eq!(w.view_cells(key),None);
    }
    assert_eq!(w.memory().staged_payload_bytes,0);assert_eq!(w.memory().staged_count,9);w.commit(req).unwrap();
    for (&key,&raw) in &expected{
        assert_eq!(w.view_cells(key),Some(CellsView::Uniform(raw)));
        for i in 0..CELLS{assert_eq!(no_alloc(||w.cell(key,i)),Ok(Some(raw)))}
    }
    let m=w.memory();assert_eq!(m.resident_dense_count,0);assert_eq!(m.resident_payload_bytes,0);assert_eq!(m.peak_reserved_payload_bytes,0);
    let e=w.entry(c).unwrap();let line=reg.canonical(reg.from_raw(expected[&c]).unwrap()).unwrap();
    assert_eq!(w.cell(c,CELLS),Err(Error::Coordinate));assert_eq!(w.cell(k(c.x+3,c.z),0),Ok(None));assert_eq!(w.block_cell(i32::MIN,i32::MAX,i32::MAX),None);
    assert_eq!(w.edit_line(e.stamp,9,line),Ok(e.stamp));
    let change=if expected[&c]==0{"minecraft:stone"}else{"minecraft:air"};
    assert_eq!(w.edit_line(e.stamp,9,change),Err(Error::Budget));assert_eq!(w.entry(c),Some(e));assert_eq!(w.memory(),m);
    assert!(matches!(w.snapshot(e.stamp),Err(Error::Budget)));assert_eq!(w.memory(),m);
    let req=w.begin_move(k(0,0),0).unwrap();keys=w.incoming(req).unwrap().to_vec();
    let b=uniform(&reg,keys[0],-1,0);
    no_alloc(||w.stage(req,keys[0],b.bytes())).unwrap();assert_eq!(w.memory().staged_payload_bytes,0);assert_eq!(w.view_cells(keys[0]),None);
    w.cancel(req).unwrap();assert_eq!(w.entry(c),Some(e));assert_eq!(w.memory().resident_payload_bytes,0);
}
#[test]fn pending_underdeclared_and_bad_stage_preserve_committed(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    let mut w=UniformOwner::<true>::new(&reg,1,0,limits(1,2*HOT_BYTES+MAX_BYTES)).unwrap();
    let req=w.begin_move(k(0,0),0).unwrap();
    let keys=w.incoming(req).unwrap().to_vec();for key in keys{let b=uniform(&reg,key,0,0);no_alloc(||w.stage(req,key,b.bytes())).unwrap()}w.commit(req).unwrap();
    let e=w.entry(k(0,0)).unwrap();let req=w.begin_move(k(1,0),0).unwrap();let keys=w.incoming(req).unwrap().to_vec();
    let b=uniform(&reg,keys[0],0,3);let mut bad=b.bytes().to_vec();bad[60]^=1;
    assert!(w.stage(req,keys[0],&bad).is_err());assert_eq!(w.memory().staged_count,0);
    let wrong=uniform(&reg,k(80,80),0,3);assert_eq!(w.stage(req,keys[0],wrong.bytes()),Err(Error::WrongOrigin));
    no_alloc(||w.stage(req,keys[0],b.bytes())).unwrap();
    let mut a=[0;CELLS];a[1]=3;
    let dense=ColdSection::encode(&reg,reg.fingerprint(),orig(keys[1],0),&a).unwrap();
    assert_eq!(w.commit(req),Err(Error::Incomplete));assert_eq!(w.pending_request(),Some(req));
    assert_eq!(w.stage(req,keys[1],dense.bytes()),Err(Error::Budget));assert_eq!(w.pending_request(),None);
    assert_eq!(w.commit(req),Err(Error::Stale));assert_eq!(w.stage(req,keys[0],b.bytes()),Err(Error::Stale));
    assert_eq!(w.entry(k(0,0)),Some(e));assert_eq!(w.view_cells(k(0,0)),Some(CellsView::Uniform(0)));assert_eq!(w.view_cells(keys[0]),None);
    let req=w.begin_move(k(1,0),1).unwrap();
    let old_count=w.memory().staged_count;assert!(w.begin_move(k(100,100),9).is_err());assert_eq!(w.pending_request(),Some(req));assert_eq!(w.memory().staged_count,old_count);
    for key in w.incoming(req).unwrap().to_vec(){
        if key==keys[1]{w.stage(req,key,dense.bytes()).unwrap()}else{let b=uniform(&reg,key,0,0);w.stage(req,key,b.bytes()).unwrap()}
    }w.commit(req).unwrap();assert_eq!(w.memory().resident_dense_count,1);assert_eq!(w.memory().resident_payload_bytes,HOT_BYTES);
}
#[test]fn promotion_preflight_pending_cancel_dirty_and_cold_reload_only_compaction(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    let mut w=UniformOwner::<false>::new(&reg,1,0,limits(1,HOT_BYTES+MAX_BYTES)).unwrap();
    let req=w.begin_move(k(0,0),0).unwrap();for key in w.incoming(req).unwrap().to_vec(){let b=uniform(&reg,key,0,0);w.stage(req,key,b.bytes()).unwrap()}w.commit(req).unwrap();
    let key=k(0,0);let e=w.entry(key).unwrap();
    let req=w.begin_move(k(1,0),0).unwrap();let incoming=w.incoming(req).unwrap()[0];let b=uniform(&reg,incoming,0,0);w.stage(req,incoming,b.bytes()).unwrap();
    assert_eq!(w.edit_line(e.stamp,7,"minecraft:air"),Ok(e.stamp));assert_eq!(w.pending_request(),Some(req));assert_eq!(w.memory().resident_dense_count,0);
    let next=w.edit_line(e.stamp,7,"native_demo:a").unwrap();
    assert_eq!(w.pending_request(),None);assert!(w.entry(key).unwrap().dirty);assert_eq!(w.cell(key,7),Ok(Some(256)));assert_eq!(w.memory().resident_dense_count,1);
    let next2=w.edit_line(next,7,"minecraft:air").unwrap();assert_ne!(next,next2);
    assert!(matches!(w.view_cells(key),Some(CellsView::Dense(_))));assert_eq!(w.memory().resident_dense_count,1);
    let save=w.snapshot(next2).unwrap();assert_eq!(save.width(),0);assert_eq!(save.bytes(),uniform(&reg,key,0,0).bytes());
    assert_eq!(w.acknowledge_saved(next,save.bytes()),Err(Error::Stale));
    let bad=uniform(&reg,key,0,3);assert_eq!(w.acknowledge_saved(next2,bad.bytes()),Err(Error::SaveMismatch));
    assert!(w.entry(key).unwrap().dirty);w.acknowledge_saved(next2,save.bytes()).unwrap();w.set_pinned(next2,true).unwrap();
    assert_eq!(w.begin_move(k(20,20),0),Err(Error::Planner(residency::Error::Pin)));w.set_pinned(next2,false).unwrap();
    let req=w.begin_move(k(20,20),0).unwrap();for key in w.incoming(req).unwrap().to_vec(){let b=uniform(&reg,key,0,0);w.stage(req,key,b.bytes()).unwrap()}w.commit(req).unwrap();
    assert_eq!(w.memory().resident_dense_count,0);assert_eq!(w.view_cells(key),None);
    let req=w.begin_move(k(0,0),0).unwrap();for k2 in w.incoming(req).unwrap().to_vec(){let b=uniform(&reg,k2,0,0);w.stage(req,k2,if k2==key{save.bytes()}else{b.bytes()}).unwrap()}w.commit(req).unwrap();
    assert_eq!(w.view_cells(key),Some(CellsView::Uniform(0)));assert_ne!(w.entry(key).unwrap().stamp,next2);assert_eq!(w.edit_line(next2,7,"minecraft:stone"),Err(Error::Stale));
}
#[test]fn promotion_cap_refusal_includes_staged_and_preserves_pending(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    let mut w=UniformOwner::<false>::new(&reg,1,0,limits(1,HOT_BYTES)).unwrap();
    let req=w.begin_move(k(0,0),0).unwrap();for key in w.incoming(req).unwrap().to_vec(){let b=uniform(&reg,key,0,0);w.stage(req,key,b.bytes()).unwrap()}w.commit(req).unwrap();
    let a=w.entry(k(0,0)).unwrap();let _=w.edit_line(a.stamp,0,"minecraft:stone").unwrap();
    let req=w.begin_move(k(1,0),0).unwrap();let incoming=w.incoming(req).unwrap()[0];let b=uniform(&reg,incoming,0,0);w.stage(req,incoming,b.bytes()).unwrap();
    let other=k(0,1);let e=w.entry(other).unwrap();let m=w.memory();let epoch=w.epoch();
    assert_eq!(w.edit_line(e.stamp,0,"minecraft:stone"),Err(Error::Budget));assert_eq!(w.memory(),m);assert_eq!(w.entry(other),Some(e));assert_eq!(w.epoch(),epoch);assert_eq!(w.pending_request(),Some(req));
    assert_eq!(w.view_cells(other),Some(CellsView::Uniform(0)));assert_eq!(w.view_cells(incoming),None);
}
fn compare<const S:bool>(a:&dense::Owner<S>,b:&UniformOwner<S>,keys:&[Key]){
    for &key in keys{
        let x=a.view(key);let y=b.view(key);
        match(x,y){
            (None,None)=>{assert!(b.view_cells(key).is_none());assert_eq!(b.cell(key,0),Ok(None));}
            (Some(x),Some(y))=>{
                assert_eq!(x.origin,y.origin);assert_eq!(x.fingerprint,y.fingerprint);assert_eq!((x.stamp.key,x.stamp.generation,x.stamp.revision),(y.stamp.key,y.stamp.generation,y.stamp.revision));
                let e=a.entry(key).unwrap();let f=b.entry(key).unwrap();assert_eq!((e.dirty,e.pinned),(f.dirty,f.pinned));
                let mut actual=[u16::MAX;CELLS];y.cells.copy_into(&mut actual);assert_eq!(x.cells,&actual);
                for(i,&raw)in x.cells.iter().enumerate(){
                    assert_eq!(b.cell(key,i),Ok(Some(raw)));assert_eq!(b.block_cell(x.origin[0]+(i%16)as i32,x.origin[1]+(i/256)as i32,x.origin[2]+((i/16)%16)as i32),Some(raw));
                }
            },_=>panic!("owner residency mismatch")
        }
    }
    assert_eq!(a.epoch(),b.epoch());assert_eq!(a.memory().resident_count,b.memory().resident_count);
    let m=b.memory();assert!(m.peak_reserved_payload_bytes<=m.limits.max_owned_payload_bytes&&m.peak_plan_reserved_bytes<=m.limits.max_owned_payload_bytes);
}
fn keys(c:Key,r:i32)->Vec<Key>{(c.x-r..=c.x+r).flat_map(|x|(c.z-r..=c.z+r).map(move|z|k(x,z))).collect()}
fn paired<const S:bool>(reg:&Registry,layer:i32,r:u8){
    let lim=limits(r,2*(2*usize::from(r)+1).pow(2)*HOT_BYTES+MAX_BYTES);
    let mut a=dense::Owner::<S>::new(reg,r,layer,lim).unwrap();let mut b=UniformOwner::<S>::new(reg,r,layer,lim).unwrap();
    let mut store=BTreeMap::new();let(mut c,mut h)=(k(0,0),0x42c864327a9bu64);let n=i32::from(r);
    for t in 0..72{
        h=h.wrapping_mul(6364136223846793005).wrapping_add(1);
        let old=c;
        c=if t%13==0{k((h%101)as i32-50,((h>>9)%101)as i32-50)}else{k(c.x+(h%3)as i32-1,c.z+((h>>9)%3)as i32-1)};
        let x=a.begin_move(c,dense::Format::Mcc1).unwrap();let incoming=a.incoming(x).unwrap().to_vec();
        let mut count=0;
        for &key in &incoming{let v=store.entry(key).or_insert_with(||varied(reg,key,layer,t));count+=usize::from(v.width()!=0);}
        let y=b.begin_move(c,count).unwrap();assert_eq!(b.incoming(y).unwrap(),incoming);
        for &key in &incoming{
            let v=&store[&key];
            a.stage(x,key,v.bytes()).unwrap();b.stage(y,key,v.bytes()).unwrap();
            assert_eq!(a.view_cells(key).is_some(),b.view_cells(key).is_some());
        }
        a.commit(x).unwrap();b.commit(y).unwrap();
        let mut query=keys(c,n+1);query.extend(keys(old,n));
        compare(&a,&b,&query);
        let key=k(c.x+(h%((2*n+1)as u64))as i32-n,c.z+((h>>9)%((2*n+1)as u64))as i32-n);
        let i=(h as usize)%CELLS;
        let line=if h&1==0{"native_demo:a"}else{"minecraft:air"};
        let next=a.edit_line(a.entry(key).unwrap().stamp,i,line).unwrap();let next2=b.edit_line(b.entry(key).unwrap().stamp,i,line).unwrap();
        assert_eq!((next.generation,next.revision),(next2.generation,next2.revision));
        let aa=a.snapshot(next).unwrap();let bb=b.snapshot(next2).unwrap();assert_eq!(aa.bytes(),bb.bytes());
        a.acknowledge_saved(next,aa.bytes()).unwrap();b.acknowledge_saved(next2,bb.bytes()).unwrap();
        store.insert(key,aa);compare(&a,&b,&[key]);
        let resident_dense=keys(c,n).iter().filter(|key|matches!(b.view_cells(**key),Some(CellsView::Dense(_)))).count();
        assert_eq!(resident_dense,b.memory().resident_dense_count);
    }
}
#[test]fn actual_dense_owner_randomized_parity_signed_both_planners(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();
    paired::<false>(&reg,-2,1);paired::<true>(&reg,MAX_COORD,2)
}
#[test]fn promotion_counts_pending_uniform_objects_even_with_free_dense_bytes(){
    let reg=Registry::builtin_only();
    let mut w=UniformOwner::<true>::new(&reg,1,0,Limits{max_owned_payloads:12,max_owned_payload_bytes:HOT_BYTES+MAX_BYTES}).unwrap();
    let req=w.begin_move(k(0,0),0).unwrap();for key in w.incoming(req).unwrap().to_vec(){let b=uniform(&reg,key,0,0);w.stage(req,key,b.bytes()).unwrap()}w.commit(req).unwrap();
    let req=w.begin_move(k(1,0),0).unwrap();for key in w.incoming(req).unwrap().to_vec(){let b=uniform(&reg,key,0,0);w.stage(req,key,b.bytes()).unwrap()}
    assert_eq!(w.memory().staged_count,3);assert_eq!(w.memory().staged_payload_bytes,0);
    let e=w.entry(k(0,0)).unwrap();let before=w.memory();
    assert_eq!(w.edit_line(e.stamp,1,"minecraft:stone"),Err(Error::Budget));assert_eq!(w.memory(),before);assert_eq!(w.pending_request(),Some(req));assert_eq!(w.entry(k(0,0)),Some(e));
    w.cancel(req).unwrap();let s=w.edit_line(e.stamp,1,"minecraft:stone").unwrap();
    assert_ne!(s,e.stamp);assert_eq!(w.memory().resident_dense_count,1);
}
